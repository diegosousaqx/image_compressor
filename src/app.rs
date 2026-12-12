use std::{
    fs,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
    time::Duration,
};

use eframe::egui::{
    self, Align, Button, Color32, ColorImage, CornerRadius, Frame, Layout, Margin, RichText,
    ScrollArea, Sense, Slider, Stroke, TextureHandle, TextureOptions, Vec2, Visuals,
};
use image_compressor::compression::{
    CompressionProfile, CompressionResult, compress_file_with_profile,
};

const SIDEBAR_ICON_PNG: &[u8] = include_bytes!("../assets/image_compressor.png");

const BG_MAIN: Color32 = Color32::from_rgb(4, 6, 11);
const BG_PANEL: Color32 = Color32::from_rgb(7, 10, 18);
const BG_DEEP: Color32 = Color32::from_rgb(2, 3, 5);
const BG_SURFACE: Color32 = Color32::from_rgb(10, 14, 24);
const BG_BUTTON: Color32 = Color32::from_rgb(15, 21, 36);
const BORDER: Color32 = Color32::from_rgb(22, 30, 48);
const ACCENT: Color32 = Color32::from_rgb(23, 54, 122);
const ACCENT_TEXT: Color32 = Color32::from_rgb(143, 175, 255);
const TEXT_PRIMARY: Color32 = Color32::from_rgb(214, 223, 245);
const TEXT_ON_ACCENT: Color32 = Color32::from_rgb(230, 238, 255);
const TEXT_SECONDARY: Color32 = Color32::from_rgb(148, 160, 189);
const TEXT_MUTED: Color32 = Color32::from_rgb(123, 136, 168);
const SUCCESS: Color32 = Color32::from_rgb(78, 222, 163);
const ERROR: Color32 = Color32::from_rgb(248, 113, 113);

enum FileStatus {
    Pending,
    Processing,
    Done(CompressionResult),
    Cancelled,
    Failed(String),
}

struct QueueItem {
    path: PathBuf,
    input_bytes: Option<u64>,
    status: FileStatus,
}

enum WorkerMessage {
    Item(PathBuf, Result<CompressionResult, String>),
    Cancelled(PathBuf),
    Finished,
}

pub struct App {
    rows: Vec<QueueItem>,
    output_directory: Option<PathBuf>,
    quality: u8,
    profile: CompressionProfile,
    receiver: Option<Receiver<WorkerMessage>>,
    cancel_flag: Option<Arc<AtomicBool>>,
    busy: bool,
    metadata_notice_pending: bool,
    metadata_notice_seen: bool,
    worker_error: Option<String>,
    sidebar_icon: Option<TextureHandle>,
    theme_applied: bool,
}

impl Default for App {
    fn default() -> Self {
        Self {
            rows: Vec::new(),
            output_directory: None,
            quality: 80,
            profile: CompressionProfile::Balanced,
            receiver: None,
            cancel_flag: None,
            busy: false,
            metadata_notice_pending: false,
            metadata_notice_seen: false,
            worker_error: None,
            sidebar_icon: None,
            theme_applied: false,
        }
    }
}

impl App {
    fn ensure_theme(&mut self, ctx: &egui::Context) {
        if self.theme_applied {
            return;
        }
        let mut visuals = Visuals::dark();
        visuals.panel_fill = BG_MAIN;
        visuals.window_fill = BG_PANEL;
        visuals.extreme_bg_color = BG_DEEP;
        visuals.faint_bg_color = BG_SURFACE;
        visuals.override_text_color = Some(TEXT_PRIMARY);
        visuals.widgets.noninteractive.bg_fill = BG_PANEL;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
        visuals.widgets.inactive.bg_fill = BG_BUTTON;
        visuals.widgets.inactive.weak_bg_fill = BG_BUTTON;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(6);
        visuals.widgets.hovered.bg_fill = Color32::from_rgb(22, 31, 52);
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT_TEXT);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(6);
        visuals.widgets.active.bg_fill = ACCENT;
        visuals.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT_TEXT);
        visuals.widgets.active.corner_radius = CornerRadius::same(6);
        visuals.selection.bg_fill = ACCENT;
        visuals.selection.stroke = Stroke::new(1.0, TEXT_ON_ACCENT);
        visuals.interact_cursor = Some(egui::CursorIcon::PointingHand);
        ctx.set_visuals(visuals);
        self.theme_applied = true;
    }

    fn ensure_sidebar_icon(&mut self, ctx: &egui::Context) {
        if self.sidebar_icon.is_some() {
            return;
        }
        if let Ok(image) = image::load_from_memory(SIDEBAR_ICON_PNG) {
            let rgba = image
                .resize_exact(128, 128, image::imageops::FilterType::Lanczos3)
                .to_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            let color_image = ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
            self.sidebar_icon =
                Some(ctx.load_texture("sidebar-icon", color_image, TextureOptions::LINEAR));
        }
    }

    fn add_files(&mut self, files: Vec<PathBuf>) {
        for path in files {
            if !self.rows.iter().any(|row| row.path == path) {
                let input_bytes = fs::metadata(&path).ok().map(|meta| meta.len());
                self.rows.push(QueueItem {
                    path,
                    input_bytes,
                    status: FileStatus::Pending,
                });
            }
        }
    }

    fn clear_completed(&mut self) {
        self.rows
            .retain(|row| matches!(row.status, FileStatus::Pending | FileStatus::Processing));
    }

    fn queued_count(&self) -> usize {
        self.rows
            .iter()
            .filter(|row| matches!(row.status, FileStatus::Pending))
            .count()
    }

    fn start_compression(&mut self, context: egui::Context) {
        let files: Vec<PathBuf> = self
            .rows
            .iter()
            .filter(|row| matches!(row.status, FileStatus::Pending))
            .map(|row| row.path.clone())
            .collect();
        let Some(output_directory) = self.output_directory.clone() else {
            return;
        };
        if files.is_empty() {
            return;
        }

        let quality = self.quality;
        let profile = self.profile;
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = Arc::clone(&cancel);
        let (sender, receiver) = mpsc::channel();
        let worker = thread::Builder::new()
            .name("image-compression".to_owned())
            .spawn(move || {
                for path in files {
                    if worker_cancel.load(Ordering::Relaxed) {
                        let _ = sender.send(WorkerMessage::Cancelled(path));
                        context.request_repaint();
                        continue;
                    }
                    let result =
                        compress_file_with_profile(&path, &output_directory, quality, profile)
                            .map_err(|error| error.to_string());
                    let _ = sender.send(WorkerMessage::Item(path, result));
                    context.request_repaint();
                }
                let _ = sender.send(WorkerMessage::Finished);
                context.request_repaint();
            });

        match worker {
            Ok(_) => {
                for row in &mut self.rows {
                    if matches!(row.status, FileStatus::Pending) {
                        row.status = FileStatus::Processing;
                    }
                }
                self.receiver = Some(receiver);
                self.cancel_flag = Some(cancel);
                self.busy = true;
                self.worker_error = None;
            }
            Err(error) => {
                for row in &mut self.rows {
                    if matches!(row.status, FileStatus::Pending) {
                        row.status = FileStatus::Failed(format!(
                            "Não foi possível iniciar o worker: {error}"
                        ));
                    }
                }
            }
        }
    }

    fn poll_worker(&mut self, context: &egui::Context) {
        let Some(receiver) = self.receiver.take() else {
            return;
        };
        loop {
            match receiver.try_recv() {
                Ok(WorkerMessage::Finished) => {
                    self.busy = false;
                    self.cancel_flag = None;
                    return;
                }
                Ok(message) => self.apply_message(message),
                Err(TryRecvError::Empty) => {
                    self.receiver = Some(receiver);
                    context.request_repaint_after(Duration::from_millis(100));
                    return;
                }
                Err(TryRecvError::Disconnected) => {
                    self.mark_processing_failed();
                    self.worker_error =
                        Some("O worker terminou sem devolver os resultados.".to_owned());
                    self.busy = false;
                    self.cancel_flag = None;
                    return;
                }
            }
        }
    }

    fn apply_message(&mut self, message: WorkerMessage) {
        match message {
            WorkerMessage::Item(path, result) => {
                if let Some(row) = self.rows.iter_mut().find(|row| row.path == path) {
                    row.status = match result {
                        Ok(result) => FileStatus::Done(result),
                        Err(error) => FileStatus::Failed(error),
                    };
                }
            }
            WorkerMessage::Cancelled(path) => {
                if let Some(row) = self.rows.iter_mut().find(|row| row.path == path) {
                    row.status = FileStatus::Cancelled;
                }
            }
            WorkerMessage::Finished => {}
        }
    }

    fn mark_processing_failed(&mut self) {
        for row in &mut self.rows {
            if matches!(row.status, FileStatus::Processing) {
                row.status = FileStatus::Failed("Processamento interrompido.".to_owned());
            }
        }
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        if self.busy {
            return;
        }
        let dropped: Vec<PathBuf> = ctx.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .map(|file| file.path().to_path_buf())
                .collect()
        });
        if !dropped.is_empty() {
            self.add_files(dropped);
        }
    }

    fn render_sidebar(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 12.0);

        // Top brand header with large sidebar icon
        ui.add_space(4.0);
        ui.vertical_centered(|ui| {
            if let Some(icon) = &self.sidebar_icon {
                ui.add(
                    egui::Image::new((icon.id(), Vec2::splat(64.0)))
                        .corner_radius(CornerRadius::same(12)),
                );
                ui.add_space(8.0);
            }
            ui.label(
                RichText::new("Compressor de Imagens")
                    .size(15.0)
                    .strong()
                    .color(TEXT_PRIMARY),
            );
            Frame::NONE
                .fill(BG_SURFACE)
                .stroke(Stroke::new(1.0, BORDER))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(8, 3))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("PNG · JPG · WebP")
                            .monospace()
                            .size(11.0)
                            .color(TEXT_SECONDARY),
                    );
                });
        });

        ui.add_space(4.0);
        ui.separator();

        // FILES section
        ui.label(
            RichText::new("ARQUIVOS")
                .size(11.0)
                .strong()
                .color(TEXT_MUTED),
        );

        ui.columns(2, |columns| {
            let add_btn = Button::new(RichText::new("+ Imagens").color(TEXT_PRIMARY))
                .fill(BG_BUTTON)
                .stroke(Stroke::new(1.0, BORDER))
                .min_size(Vec2::new(columns[0].available_width(), 34.0));
            if columns[0].add_enabled(!self.busy, add_btn).clicked()
                && let Some(files) = rfd::FileDialog::new()
                    .add_filter("Imagens", &["png", "jpg", "jpeg", "webp"])
                    .pick_files()
            {
                self.add_files(files);
            }

            let out_btn = Button::new(RichText::new("Saída").color(TEXT_PRIMARY))
                .fill(BG_BUTTON)
                .stroke(Stroke::new(1.0, BORDER))
                .min_size(Vec2::new(columns[1].available_width(), 34.0));
            if columns[1].add_enabled(!self.busy, out_btn).clicked()
                && let Some(directory) = rfd::FileDialog::new().pick_folder()
            {
                self.output_directory = Some(directory);
            }
        });

        Frame::NONE
            .fill(BG_DEEP)
            .stroke(Stroke::new(1.0, BORDER))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::symmetric(12, 9))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Destino")
                        .size(11.5)
                        .strong()
                        .color(TEXT_MUTED),
                );
                let dest_text = self
                    .output_directory
                    .as_ref()
                    .map(|dir| dir.display().to_string())
                    .unwrap_or_else(|| "Escolha uma pasta de destino.".to_owned());
                ui.label(
                    RichText::new(dest_text)
                        .monospace()
                        .size(11.5)
                        .color(TEXT_SECONDARY),
                );
            });

        ui.separator();

        // SETTINGS section
        ui.label(
            RichText::new("CONFIGURAÇÕES")
                .size(11.0)
                .strong()
                .color(TEXT_MUTED),
        );

        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Qualidade")
                    .size(13.5)
                    .strong()
                    .color(TEXT_PRIMARY),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                Frame::NONE
                    .fill(BG_DEEP)
                    .stroke(Stroke::new(1.0, BORDER))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(9, 4))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(self.quality.to_string())
                                .monospace()
                                .size(12.5)
                                .color(ACCENT_TEXT),
                        );
                    });
            });
        });

        ui.scope(|ui| {
            ui.spacing_mut().slider_width = ui.available_width();
            ui.add_enabled(
                !self.busy,
                Slider::new(&mut self.quality, 1..=100).show_value(false),
            );
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new("1").monospace().size(11.0).color(TEXT_MUTED));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new("100")
                        .monospace()
                        .size(11.0)
                        .color(TEXT_MUTED),
                );
            });
        });

        ui.label(
            RichText::new("Perfil")
                .size(13.5)
                .strong()
                .color(TEXT_PRIMARY),
        );
        Frame::NONE
            .fill(BG_DEEP)
            .stroke(Stroke::new(1.0, BORDER))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::same(4))
            .show(ui, |ui| {
                ui.add_enabled_ui(!self.busy, |ui| {
                    ui.columns(3, |cols| {
                        for (idx, (profile, label)) in [
                            (CompressionProfile::Fast, "Rápido"),
                            (CompressionProfile::Balanced, "Equilibrado"),
                            (CompressionProfile::Max, "Máximo"),
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            let selected = self.profile == profile;
                            let btn =
                                Button::new(RichText::new(label).size(12.0).color(if selected {
                                    TEXT_ON_ACCENT
                                } else {
                                    TEXT_SECONDARY
                                }))
                                .fill(if selected {
                                    ACCENT
                                } else {
                                    Color32::TRANSPARENT
                                })
                                .stroke(Stroke::NONE)
                                .min_size(Vec2::new(cols[idx].available_width(), 28.0));
                            if cols[idx].add(btn).clicked() {
                                self.profile = profile;
                            }
                        }
                    });
                });
            });

        // Bottom notice + primary action pinned to bottom
        ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
            let queued = self.queued_count();
            let can_start = !self.busy && self.output_directory.is_some() && queued > 0;

            if self.busy {
                let cancel_btn = Button::new(
                    RichText::new("Cancelar")
                        .size(13.5)
                        .strong()
                        .color(TEXT_ON_ACCENT),
                )
                .fill(Color32::from_rgb(127, 29, 29))
                .stroke(Stroke::NONE)
                .min_size(Vec2::new(ui.available_width(), 36.0));
                if ui.add(cancel_btn).clicked()
                    && let Some(flag) = &self.cancel_flag
                {
                    flag.store(true, Ordering::Relaxed);
                }
            } else {
                let cta_text = if queued == 0 {
                    "Comprimir".to_owned()
                } else {
                    format!("Comprimir {queued} na fila")
                };
                let cta_btn = Button::new(
                    RichText::new(cta_text)
                        .size(13.5)
                        .strong()
                        .color(TEXT_ON_ACCENT),
                )
                .fill(ACCENT)
                .stroke(Stroke::NONE)
                .min_size(Vec2::new(ui.available_width(), 36.0));
                if ui
                    .add_enabled(can_start && !self.metadata_notice_pending, cta_btn)
                    .clicked()
                {
                    if self.metadata_notice_seen {
                        self.start_compression(ui.ctx().clone());
                    } else {
                        self.metadata_notice_pending = true;
                    }
                }
            }

            if self.metadata_notice_pending {
                let mut continue_compression = false;
                let mut cancel = false;
                Frame::NONE
                    .fill(Color32::from_rgb(24, 21, 14))
                    .stroke(Stroke::new(1.0, Color32::from_rgb(120, 92, 40)))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new("Aviso de metadados")
                                .size(12.0)
                                .strong()
                                .color(Color32::from_rgb(234, 179, 80)),
                        );
                        ui.label(
                            RichText::new(
                                "Metadados como EXIF podem não ser preservados nos arquivos comprimidos.",
                            )
                            .size(11.5)
                            .color(TEXT_PRIMARY),
                        );
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            let ok_btn = Button::new(
                                RichText::new("Entendi, continuar")
                                    .size(11.5)
                                    .strong()
                                    .color(TEXT_PRIMARY),
                            )
                            .fill(BG_BUTTON)
                            .stroke(Stroke::new(1.0, BORDER));
                            if ui.add(ok_btn).clicked() {
                                continue_compression = true;
                            }
                            let cancel_btn = Button::new(
                                RichText::new("Cancelar").size(11.5).color(TEXT_SECONDARY),
                            )
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::NONE);
                            if ui.add(cancel_btn).clicked() {
                                cancel = true;
                            }
                        });
                    });
                if cancel {
                    self.metadata_notice_pending = false;
                }
                if continue_compression {
                    self.metadata_notice_pending = false;
                    self.metadata_notice_seen = true;
                    self.start_compression(ui.ctx().clone());
                }
            }

            if let Some(error) = &self.worker_error {
                ui.colored_label(ERROR, error);
            }
        });
    }

    fn render_queue(&mut self, ui: &mut egui::Ui) {
        let total = self.rows.len();
        let queued = self.queued_count();
        let has_completed = self
            .rows
            .iter()
            .any(|row| !matches!(row.status, FileStatus::Pending | FileStatus::Processing));

        // Compact Queue Header
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Fila")
                    .size(15.0)
                    .strong()
                    .color(TEXT_PRIMARY),
            );
            ui.add_space(6.0);
            let files_label = if total == 1 { "arquivo" } else { "arquivos" };
            ui.label(
                RichText::new(format!("{total} {files_label} · {queued} na fila"))
                    .monospace()
                    .size(12.0)
                    .color(TEXT_SECONDARY),
            );
            if self.busy {
                ui.add_space(8.0);
                ui.spinner();
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let clear_btn = Button::new(
                    RichText::new("Limpar concluídos")
                        .size(12.0)
                        .color(TEXT_SECONDARY),
                )
                .fill(BG_SURFACE)
                .stroke(Stroke::new(1.0, BORDER));
                if ui.add_enabled(has_completed, clear_btn).clicked() {
                    self.clear_completed();
                }
            });
        });

        ui.add_space(10.0);

        // Footer reserved height
        let table_height = (ui.available_height() - 36.0).max(160.0);
        let mut remove_index: Option<usize> = None;

        Frame::NONE
            .fill(BG_PANEL)
            .stroke(Stroke::new(1.0, BORDER))
            .corner_radius(CornerRadius::same(6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(table_height);

                // Table Header
                Frame::NONE
                    .fill(BG_DEEP)
                    .inner_margin(Margin::symmetric(16, 8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let spacing = ui.spacing().item_spacing.x;
                            let file_w = (ui.available_width()
                                - 160.0
                                - 220.0
                                - 28.0
                                - 16.0
                                - 4.0 * spacing)
                                .max(140.0);
                            ui.allocate_ui_with_layout(
                                Vec2::new(file_w, 16.0),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new("Arquivo")
                                            .size(11.5)
                                            .strong()
                                            .color(TEXT_MUTED),
                                    );
                                },
                            );
                            ui.allocate_ui_with_layout(
                                Vec2::new(160.0, 16.0),
                                Layout::right_to_left(Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new("Tamanho")
                                            .size(11.5)
                                            .strong()
                                            .color(TEXT_MUTED),
                                    );
                                },
                            );
                            ui.add_space(16.0);
                            ui.allocate_ui_with_layout(
                                Vec2::new(220.0, 16.0),
                                Layout::right_to_left(Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new("Resultado")
                                            .size(11.5)
                                            .strong()
                                            .color(TEXT_MUTED),
                                    );
                                },
                            );
                            ui.add_space(28.0);
                        });
                    });

                ui.separator();

                if self.rows.is_empty() {
                    ui.allocate_ui_with_layout(
                        Vec2::new(ui.available_width(), (table_height - 36.0).max(120.0)),
                        Layout::centered_and_justified(egui::Direction::TopDown),
                        |ui| {
                            ui.label(
                                RichText::new(
                                    "Nenhuma imagem selecionada. Adicione arquivos ou arraste-os para cá.",
                                )
                                .size(13.0)
                                .color(TEXT_MUTED),
                            );
                        },
                    );
                } else {
                    ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .max_height((table_height - 36.0).max(120.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let profile_name = profile_label(self.profile);
                            let quality = self.quality;
                            let busy = self.busy;

                            for (idx, row) in self.rows.iter().enumerate() {
                                if idx > 0 {
                                    ui.separator();
                                }
                                Frame::NONE
                                    .inner_margin(Margin::symmetric(16, 10))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            let spacing = ui.spacing().item_spacing.x;
                                            let file_w = (ui.available_width()
                                                - 160.0
                                                - 220.0
                                                - 28.0
                                                - 16.0
                                                - 4.0 * spacing)
                                                .max(140.0);
                                            let name = row
                                                .path
                                                .file_name()
                                                .unwrap_or(row.path.as_os_str())
                                                .to_string_lossy();

                                            // Column 1: File + subtitle
                                            ui.allocate_ui_with_layout(
                                                Vec2::new(file_w, 38.0),
                                                Layout::top_down(Align::LEFT),
                                                |ui| {
                                                    ui.label(
                                                        RichText::new(name)
                                                            .size(14.0)
                                                            .strong()
                                                            .color(TEXT_PRIMARY),
                                                    );
                                                    let subtitle = match &row.status {
                                                        FileStatus::Done(res) => {
                                                            res.output_path.display().to_string()
                                                        }
                                                        FileStatus::Pending => format!(
                                                            "Pronto · {profile_name} · Qualidade {quality}"
                                                        ),
                                                        FileStatus::Processing => {
                                                            "Comprimindo…".to_owned()
                                                        }
                                                        FileStatus::Cancelled => {
                                                            row.path.display().to_string()
                                                        }
                                                        FileStatus::Failed(err) => err.clone(),
                                                    };
                                                    let sub_color =
                                                        if matches!(row.status, FileStatus::Failed(_))
                                                        {
                                                            ERROR
                                                        } else {
                                                            TEXT_MUTED
                                                        };
                                                    ui.label(
                                                        RichText::new(subtitle)
                                                            .monospace()
                                                            .size(11.5)
                                                            .color(sub_color),
                                                    );
                                                },
                                            );

                                            // Column 2: Size
                                            ui.allocate_ui_with_layout(
                                                Vec2::new(160.0, 38.0),
                                                Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    let size_text = match &row.status {
                                                        FileStatus::Done(res) => format!(
                                                            "{} → {}",
                                                            format_bytes(res.input_bytes),
                                                            format_bytes(res.output_bytes)
                                                        ),
                                                        _ => row
                                                            .input_bytes
                                                            .map(format_bytes)
                                                            .unwrap_or_else(|| "—".to_owned()),
                                                    };
                                                    ui.label(
                                                        RichText::new(size_text)
                                                            .monospace()
                                                            .size(12.5)
                                                            .color(TEXT_PRIMARY),
                                                    );
                                                },
                                            );

                                            // Column 3: Result
                                            ui.add_space(16.0);
                                            ui.allocate_ui_with_layout(
                                                Vec2::new(220.0, 38.0),
                                                Layout::right_to_left(Align::Center),
                                                |ui| match &row.status {
                                                    FileStatus::Done(res) => {
                                                        if let Ok(saved) =
                                                            u64::try_from(res.saved_bytes())
                                                            && saved > 0
                                                        {
                                                            let pct = if res.input_bytes > 0 {
                                                                (saved as f64
                                                                    / res.input_bytes as f64)
                                                                    * 100.0
                                                            } else {
                                                                0.0
                                                            };
                                                            let pct_str = format!("-{pct:.1}%")
                                                                .replace('.', ",");
                                                            ui.label(
                                                                RichText::new(format!(
                                                                    "Economia: {} ({pct_str})",
                                                                    format_bytes(saved)
                                                                ))
                                                                .monospace()
                                                                .size(11.5)
                                                                .color(SUCCESS),
                                                            );
                                                        } else {
                                                            ui.label(
                                                                RichText::new(
                                                                    "Sem redução; copiado",
                                                                )
                                                                .size(11.5)
                                                                .color(TEXT_SECONDARY),
                                                            );
                                                        }
                                                    }
                                                    FileStatus::Pending => {
                                                        ui.label(
                                                            RichText::new("Na fila")
                                                                .size(11.5)
                                                                .color(ACCENT_TEXT),
                                                        );
                                                    }
                                                    FileStatus::Processing => {
                                                        ui.label(
                                                            RichText::new("Processando")
                                                                .size(11.5)
                                                                .color(ACCENT_TEXT),
                                                        );
                                                    }
                                                    FileStatus::Cancelled => {
                                                        ui.label(
                                                            RichText::new("Cancelado")
                                                                .size(11.5)
                                                                .color(TEXT_SECONDARY),
                                                        );
                                                    }
                                                    FileStatus::Failed(_) => {
                                                        ui.label(
                                                            RichText::new("Falha")
                                                                .size(11.5)
                                                                .color(ERROR),
                                                        );
                                                    }
                                                },
                                            );

                                            // Column 4: Remove button
                                            let can_remove = !busy
                                                || !matches!(row.status, FileStatus::Processing);
                                            let rm_btn = Button::new(
                                                RichText::new("×")
                                                    .size(14.0)
                                                    .color(TEXT_MUTED),
                                            )
                                            .fill(Color32::TRANSPARENT)
                                            .stroke(Stroke::NONE)
                                            .sense(if can_remove {
                                                Sense::click()
                                            } else {
                                                Sense::hover()
                                            })
                                            .min_size(Vec2::splat(24.0));
                                            if ui.add(rm_btn).clicked() && can_remove {
                                                remove_index = Some(idx);
                                            }
                                        });
                                    });
                            }
                        });
                }
            });

        if let Some(idx) = remove_index {
            self.rows.remove(idx);
        }

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Arraste arquivos PNG, JPG ou WebP para a fila para adicioná-los.")
                    .size(11.5)
                    .color(TEXT_MUTED),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(format!(
                        "{} · Q{}",
                        profile_label(self.profile),
                        self.quality
                    ))
                    .monospace()
                    .size(11.5)
                    .color(TEXT_MUTED),
                );
            });
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.ensure_theme(&ctx);
        self.ensure_sidebar_icon(&ctx);
        self.poll_worker(&ctx);
        self.handle_dropped_files(&ctx);

        egui::Panel::left("control-rail")
            .exact_size(300.0)
            .resizable(false)
            .frame(
                Frame::NONE
                    .fill(BG_PANEL)
                    .stroke(Stroke::new(1.0, BORDER))
                    .inner_margin(Margin::same(20)),
            )
            .show(ui, |ui| {
                self.render_sidebar(ui);
            });

        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(BG_MAIN).inner_margin(Margin::same(24)))
            .show(ui, |ui| {
                self.render_queue(ui);
            });
    }
}

fn profile_label(profile: CompressionProfile) -> &'static str {
    match profile {
        CompressionProfile::Fast => "Rápido",
        CompressionProfile::Balanced => "Equilibrado",
        CompressionProfile::Max => "Máximo",
    }
}

fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    if bytes < 1_000 {
        return format!("{bytes} B");
    }

    let mut value = bytes as f64;
    let mut unit = 0;
    while unit < UNITS.len() - 1 && value >= 1_000.0 {
        value /= 1_000.0;
        unit += 1;
    }

    let mut rounded = (value * 10.0).round() / 10.0;
    if rounded >= 1_000.0 && unit < UNITS.len() - 1 {
        rounded /= 1_000.0;
        unit += 1;
    }

    if rounded.fract() == 0.0 {
        format!("{rounded:.0} {}", UNITS[unit])
    } else {
        format!("{rounded:.1} {}", UNITS[unit]).replace('.', ",")
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use image_compressor::compression::CompressionResult;

    use super::*;

    #[test]
    fn worker_messages_update_success_failure_and_cancelled_rows() {
        let success_path = PathBuf::from("success.png");
        let failure_path = PathBuf::from("failure.png");
        let cancelled_path = PathBuf::from("cancelled.png");
        let mut app = App {
            rows: vec![
                QueueItem {
                    path: success_path.clone(),
                    input_bytes: Some(10),
                    status: FileStatus::Processing,
                },
                QueueItem {
                    path: failure_path.clone(),
                    input_bytes: Some(10),
                    status: FileStatus::Processing,
                },
                QueueItem {
                    path: cancelled_path.clone(),
                    input_bytes: Some(10),
                    status: FileStatus::Processing,
                },
            ],
            ..App::default()
        };

        app.apply_message(WorkerMessage::Item(
            success_path,
            Ok(CompressionResult {
                output_path: PathBuf::from("success_compressed.png"),
                input_bytes: 10,
                output_bytes: 7,
            }),
        ));
        app.apply_message(WorkerMessage::Item(
            failure_path,
            Err("arquivo inválido".to_owned()),
        ));
        app.apply_message(WorkerMessage::Cancelled(cancelled_path));

        assert!(matches!(&app.rows[0].status, FileStatus::Done(_)));
        assert!(matches!(
            &app.rows[1].status,
            FileStatus::Failed(message) if message == "arquivo inválido"
        ));
        assert!(matches!(&app.rows[2].status, FileStatus::Cancelled));
    }

    #[test]
    fn format_bytes_uses_decimal_units_and_pt_br_comma() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(999), "999 B");
        assert_eq!(format_bytes(1_000), "1 KB");
        assert_eq!(format_bytes(1_049), "1 KB");
        assert_eq!(format_bytes(1_050), "1,1 KB");
        assert_eq!(format_bytes(1_500), "1,5 KB");
        assert_eq!(format_bytes(999_950), "1 MB");
        assert_eq!(format_bytes(1_500_000), "1,5 MB");
        assert_eq!(format_bytes(2_000_000_000), "2 GB");
    }
}
