use std::{
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
    time::Duration,
};

use eframe::egui::{
    self, Align, Button, Color32, ColorImage, CornerRadius, Frame, Layout, Margin, RichText, Role,
    ScrollArea, Sense, Slider, Stroke, TextureHandle, TextureOptions, Vec2, Visuals, WidgetInfo,
};
use image_compressor::compression::{
    CompressionProfile, CompressionResult, compress_file_with_profile,
};

use crate::i18n::Locale;

const SIDEBAR_ICON_PNG: &[u8] = include_bytes!("../assets/app_icon_128.png");

const BG_MAIN: Color32 = Color32::from_rgb(4, 6, 11);
const BG_PANEL: Color32 = Color32::from_rgb(7, 10, 18);
const BG_DEEP: Color32 = Color32::from_rgb(2, 3, 5);
const BG_SURFACE: Color32 = Color32::from_rgb(10, 14, 24);
const BG_BUTTON: Color32 = Color32::from_rgb(15, 21, 36);
const BG_ROW_HOVER: Color32 = Color32::from_rgb(12, 17, 30);
const BG_ROW_SELECTED: Color32 = Color32::from_rgb(16, 26, 48);
const BG_DROP_HOVER: Color32 = Color32::from_rgb(11, 20, 38);
const BORDER: Color32 = Color32::from_rgb(22, 30, 48);
const ACCENT: Color32 = Color32::from_rgb(23, 54, 122);
const ACCENT_TEXT: Color32 = Color32::from_rgb(143, 175, 255);
const TEXT_PRIMARY: Color32 = Color32::from_rgb(214, 223, 245);
const TEXT_ON_ACCENT: Color32 = Color32::from_rgb(230, 238, 255);
const TEXT_SECONDARY: Color32 = Color32::from_rgb(148, 160, 189);
const TEXT_MUTED: Color32 = Color32::from_rgb(123, 136, 168);
const SUCCESS: Color32 = Color32::from_rgb(78, 222, 163);
const ERROR: Color32 = Color32::from_rgb(248, 113, 113);
const WARN_BG: Color32 = Color32::from_rgb(24, 21, 14);
const WARN_BORDER: Color32 = Color32::from_rgb(120, 92, 40);
const WARN_TEXT: Color32 = Color32::from_rgb(234, 179, 80);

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
    Started(PathBuf),
    Item(PathBuf, Result<CompressionResult, String>),
    Cancelled(PathBuf),
    Finished,
}

pub struct App {
    rows: Vec<QueueItem>,
    selected_row: Option<usize>,
    output_directory: Option<PathBuf>,
    quality: u8,
    profile: CompressionProfile,
    locale: Locale,
    receiver: Option<Receiver<WorkerMessage>>,
    cancel_flag: Option<Arc<AtomicBool>>,
    busy: bool,
    cancelling: bool,
    batch_total: usize,
    batch_completed: usize,
    metadata_notice_pending: bool,
    metadata_notice_seen: bool,
    worker_error: Option<String>,
    drop_notice: Option<String>,
    sidebar_icon: Option<TextureHandle>,
    theme_applied: bool,
}

impl Default for App {
    fn default() -> Self {
        Self {
            rows: Vec::new(),
            selected_row: None,
            output_directory: None,
            quality: 80,
            profile: CompressionProfile::Balanced,
            locale: Locale::PtBr,
            receiver: None,
            cancel_flag: None,
            busy: false,
            cancelling: false,
            batch_total: 0,
            batch_completed: 0,
            metadata_notice_pending: false,
            metadata_notice_seen: false,
            worker_error: None,
            drop_notice: None,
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
        visuals.widgets.active.bg_stroke = Stroke::new(1.5, ACCENT_TEXT);
        visuals.widgets.active.corner_radius = CornerRadius::same(6);
        visuals.selection.bg_fill = ACCENT;
        visuals.selection.stroke = Stroke::new(1.5, ACCENT_TEXT);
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
            .retain(|row| !matches!(row.status, FileStatus::Done(_)));
        self.clamp_selection();
    }

    fn clear_all(&mut self) {
        if self.busy {
            return;
        }
        self.rows.clear();
        self.selected_row = None;
    }

    fn retry_failed_and_cancelled(&mut self) {
        if self.busy {
            return;
        }
        for row in &mut self.rows {
            if matches!(row.status, FileStatus::Failed(_) | FileStatus::Cancelled) {
                row.status = FileStatus::Pending;
            }
        }
    }

    fn clamp_selection(&mut self) {
        self.selected_row = self.selected_row.and_then(|idx| {
            if self.rows.is_empty() {
                None
            } else {
                Some(idx.min(self.rows.len() - 1))
            }
        });
    }

    fn queued_count(&self) -> usize {
        self.rows
            .iter()
            .filter(|row| matches!(row.status, FileStatus::Pending))
            .count()
    }

    fn total_saved_bytes(&self) -> u64 {
        self.rows
            .iter()
            .filter_map(|row| match &row.status {
                FileStatus::Done(res) => u64::try_from(res.saved_bytes()).ok(),
                _ => None,
            })
            .sum()
    }

    fn last_output_directory(&self) -> Option<PathBuf> {
        if let Some(dir) = &self.output_directory {
            return Some(dir.clone());
        }
        self.rows.iter().rev().find_map(|row| match &row.status {
            FileStatus::Done(res) => res.output_path.parent().map(Path::to_path_buf),
            _ => None,
        })
    }

    fn pick_images(&mut self) {
        if let Some(files) = rfd::FileDialog::new()
            .add_filter("Imagens / Images", &["png", "jpg", "jpeg", "webp"])
            .pick_files()
        {
            self.drop_notice = None;
            self.add_files(files);
        }
    }

    fn pick_output_folder(&mut self) {
        if let Some(directory) = rfd::FileDialog::new().pick_folder() {
            self.output_directory = Some(directory);
        }
    }

    fn trigger_cancel(&mut self) {
        if self.busy
            && !self.cancelling
            && let Some(flag) = &self.cancel_flag
        {
            flag.store(true, Ordering::Relaxed);
            self.cancelling = true;
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let (open_files, pick_out, start_run, enter, escape, up, down, delete) =
            ctx.input(|input| {
                (
                    input.modifiers.command
                        && !input.modifiers.shift
                        && input.key_pressed(egui::Key::O),
                    input.modifiers.command
                        && input.modifiers.shift
                        && input.key_pressed(egui::Key::O),
                    input.modifiers.command && input.key_pressed(egui::Key::Enter),
                    !input.modifiers.command && input.key_pressed(egui::Key::Enter),
                    input.key_pressed(egui::Key::Escape),
                    input.key_pressed(egui::Key::ArrowUp),
                    input.key_pressed(egui::Key::ArrowDown),
                    input.key_pressed(egui::Key::Delete),
                )
            });

        if self.metadata_notice_pending {
            if enter {
                self.metadata_notice_pending = false;
                self.metadata_notice_seen = true;
                self.start_compression(ctx.clone());
            } else if escape {
                self.metadata_notice_pending = false;
            }
            return;
        }

        if open_files && !self.busy {
            self.pick_images();
        }
        if pick_out && !self.busy {
            self.pick_output_folder();
        }
        if start_run && !self.busy && self.queued_count() > 0 {
            if self.metadata_notice_seen {
                self.start_compression(ctx.clone());
            } else {
                self.metadata_notice_pending = true;
            }
        }
        if escape && self.busy {
            self.trigger_cancel();
        }
        if !self.rows.is_empty() {
            if down {
                self.selected_row = Some(match self.selected_row {
                    Some(idx) => (idx + 1).min(self.rows.len() - 1),
                    None => 0,
                });
            }
            if up {
                self.selected_row = Some(match self.selected_row {
                    Some(idx) => idx.saturating_sub(1),
                    None => self.rows.len() - 1,
                });
            }
            if delete
                && let Some(idx) = self.selected_row
                && idx < self.rows.len()
                && (!self.busy || !matches!(self.rows[idx].status, FileStatus::Processing))
            {
                self.rows.remove(idx);
                self.clamp_selection();
            }
        }
    }

    fn start_compression(&mut self, context: egui::Context) {
        let files: Vec<PathBuf> = self
            .rows
            .iter()
            .filter(|row| matches!(row.status, FileStatus::Pending))
            .map(|row| row.path.clone())
            .collect();
        if files.is_empty() {
            return;
        }

        let batch_len = files.len();
        let custom_output_dir = self.output_directory.clone();
        let quality = self.quality;
        let profile = self.profile;
        let locale = self.locale;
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
                    let _ = sender.send(WorkerMessage::Started(path.clone()));
                    context.request_repaint();

                    let dir = resolve_output_dir(&path, custom_output_dir.as_deref());
                    let result = fs::create_dir_all(&dir)
                        .map_err(|_| locale.create_dir_error(&dir))
                        .and_then(|()| {
                            compress_file_with_profile(&path, &dir, quality, profile)
                                .map_err(|error| locale.friendly_compression_error(&error))
                        });
                    let _ = sender.send(WorkerMessage::Item(path, result));
                    context.request_repaint();
                }
                let _ = sender.send(WorkerMessage::Finished);
                context.request_repaint();
            });

        match worker {
            Ok(_) => {
                self.receiver = Some(receiver);
                self.cancel_flag = Some(cancel);
                self.busy = true;
                self.cancelling = false;
                self.batch_total = batch_len;
                self.batch_completed = 0;
                self.worker_error = None;
                self.drop_notice = None;
            }
            Err(error) => {
                let message = self.locale.worker_spawn_error(&error.to_string());
                self.worker_error = Some(message);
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
                    self.cancelling = false;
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
                    self.worker_error = Some(self.locale.worker_disconnected_error().to_owned());
                    self.busy = false;
                    self.cancelling = false;
                    self.cancel_flag = None;
                    return;
                }
            }
        }
    }

    fn apply_message(&mut self, message: WorkerMessage) {
        match message {
            WorkerMessage::Started(path) => {
                if let Some(row) = self.rows.iter_mut().find(|row| row.path == path) {
                    row.status = FileStatus::Processing;
                }
            }
            WorkerMessage::Item(path, result) => {
                self.batch_completed = self.batch_completed.saturating_add(1);
                if let Some(row) = self.rows.iter_mut().find(|row| row.path == path) {
                    row.status = match result {
                        Ok(result) => FileStatus::Done(result),
                        Err(error) => FileStatus::Failed(error),
                    };
                }
            }
            WorkerMessage::Cancelled(path) => {
                self.batch_completed = self.batch_completed.saturating_add(1);
                if let Some(row) = self.rows.iter_mut().find(|row| row.path == path) {
                    row.status = FileStatus::Cancelled;
                }
            }
            WorkerMessage::Finished => {}
        }
    }

    fn mark_processing_failed(&mut self) {
        let msg = self.locale.worker_disconnected_error().to_owned();
        for row in &mut self.rows {
            if matches!(row.status, FileStatus::Processing) {
                row.status = FileStatus::Failed(msg.clone());
            }
        }
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .map(|file| file.path().to_path_buf())
                .collect()
        });
        if dropped.is_empty() {
            return;
        }
        if self.busy {
            self.drop_notice = Some(self.locale.drop_while_busy_notice().to_owned());
            return;
        }
        let (supported, skipped) = partition_supported_paths(dropped);
        if !supported.is_empty() {
            self.add_files(supported);
        }
        if skipped > 0 {
            self.drop_notice = Some(self.locale.skipped_files_notice(skipped));
        } else {
            self.drop_notice = None;
        }
    }

    fn render_sidebar(&mut self, ui: &mut egui::Ui, compact: bool) {
        let locale = self.locale;
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 10.0);

        let bottom_reserve = if self.worker_error.is_some() {
            100.0
        } else {
            54.0
        };
        let scroll_height = (ui.available_height() - bottom_reserve).max(120.0);

        ScrollArea::vertical()
            .id_salt("sidebar-scroll")
            .auto_shrink([false, false])
            .max_height(scroll_height)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());

                // Top language switcher (PT | EN)
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        Frame::NONE
                            .fill(BG_DEEP)
                            .stroke(Stroke::new(1.0, BORDER))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::same(2))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 2.0;
                                    for (target_locale, tag) in
                                        [(Locale::En, "EN"), (Locale::PtBr, "PT")]
                                    {
                                        let active = self.locale == target_locale;
                                        let btn = Button::new(
                                            RichText::new(tag).size(10.5).strong().color(
                                                if active { TEXT_ON_ACCENT } else { TEXT_MUTED },
                                            ),
                                        )
                                        .fill(if active { ACCENT } else { Color32::TRANSPARENT })
                                        .stroke(Stroke::NONE)
                                        .min_size(Vec2::new(28.0, 20.0));
                                        if ui.add(btn).clicked() && !active {
                                            self.locale = target_locale;
                                            ui.ctx().send_viewport_cmd(
                                                egui::ViewportCommand::Title(
                                                    target_locale.app_title().to_owned(),
                                                ),
                                            );
                                        }
                                    }
                                });
                            });
                    });
                });

                // Top brand header with sidebar icon
                let icon_size = if compact { 44.0 } else { 56.0 };
                ui.vertical_centered(|ui| {
                    if let Some(icon) = &self.sidebar_icon {
                        ui.add(
                            egui::Image::new((icon.id(), Vec2::splat(icon_size)))
                                .corner_radius(CornerRadius::same(12)),
                        );
                        ui.add_space(6.0);
                    }
                    ui.label(
                        RichText::new(locale.app_title())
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
                    ui.label(
                        RichText::new(locale.offline_reassurance())
                            .size(11.0)
                            .color(TEXT_MUTED),
                    );
                });

                ui.add_space(2.0);
                ui.separator();

                // FILES section
                ui.label(
                    RichText::new(locale.section_files())
                        .size(11.0)
                        .strong()
                        .color(TEXT_MUTED),
                );

                ui.columns(2, |columns| {
                    let add_btn =
                        Button::new(RichText::new(locale.add_images_short()).color(TEXT_PRIMARY))
                            .fill(BG_BUTTON)
                            .stroke(Stroke::new(1.0, BORDER))
                            .min_size(Vec2::new(columns[0].available_width(), 34.0));
                    if columns[0]
                        .add_enabled(!self.busy, add_btn)
                        .on_hover_text(locale.add_images_tip())
                        .clicked()
                    {
                        self.pick_images();
                    }

                    let out_btn =
                        Button::new(RichText::new(locale.output_btn()).color(TEXT_PRIMARY))
                            .fill(BG_BUTTON)
                            .stroke(Stroke::new(1.0, BORDER))
                            .min_size(Vec2::new(columns[1].available_width(), 34.0));
                    if columns[1]
                        .add_enabled(!self.busy, out_btn)
                        .on_hover_text(locale.output_tip())
                        .clicked()
                    {
                        self.pick_output_folder();
                    }
                });

                let dest_frame = Frame::NONE
                    .fill(BG_DEEP)
                    .stroke(Stroke::new(1.0, BORDER))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(12, 9))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let mut reset_dest = false;
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(locale.destination_label())
                                    .size(11.5)
                                    .strong()
                                    .color(TEXT_MUTED),
                            );
                            if self.output_directory.is_some() {
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let reset_btn = Button::new(
                                        RichText::new(locale.use_default_btn())
                                            .size(10.5)
                                            .color(ACCENT_TEXT),
                                    )
                                    .fill(Color32::TRANSPARENT)
                                    .stroke(Stroke::NONE);
                                    if ui
                                        .add_enabled(!self.busy, reset_btn)
                                        .on_hover_text(locale.use_default_tip())
                                        .clicked()
                                    {
                                        reset_dest = true;
                                    }
                                });
                            }
                        });
                        if reset_dest {
                            self.output_directory = None;
                        }
                        let (dest_text, dest_tip) = match &self.output_directory {
                            Some(dir) => {
                                let s = dir.display().to_string();
                                (
                                    s.clone(),
                                    format!("{s}\n{}", locale.click_change_destination()),
                                )
                            }
                            None => (
                                locale.auto_destination().to_owned(),
                                locale.auto_destination_tip().to_owned(),
                            ),
                        };
                        ui.add(
                            egui::Label::new(
                                RichText::new(&dest_text)
                                    .monospace()
                                    .size(11.5)
                                    .color(TEXT_SECONDARY),
                            )
                            .truncate(),
                        )
                        .on_hover_text(dest_tip);
                    });
                if !self.busy
                    && dest_frame
                        .response
                        .interact(Sense::click())
                        .on_hover_text(locale.click_change_destination())
                        .clicked()
                {
                    self.pick_output_folder();
                }

                ui.separator();

                // SETTINGS section
                ui.label(
                    RichText::new(locale.section_settings())
                        .size(11.0)
                        .strong()
                        .color(TEXT_MUTED),
                );

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(locale.quality_label())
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
                    let slider_resp = ui.add_enabled(
                        !self.busy,
                        Slider::new(&mut self.quality, 1..=100).show_value(false),
                    );
                    let q_val = self.quality;
                    let q_label = locale.quality_label();
                    let enabled = !self.busy;
                    slider_resp.widget_info(move || {
                        WidgetInfo::labeled(Role::Slider, enabled, format!("{q_label}: {q_val}"))
                    });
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
                    RichText::new(locale.quality_hint(self.quality))
                        .size(11.0)
                        .color(TEXT_MUTED),
                );

                ui.label(
                    RichText::new(locale.profile_heading())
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
                                for (idx, profile) in [
                                    CompressionProfile::Fast,
                                    CompressionProfile::Balanced,
                                    CompressionProfile::Max,
                                ]
                                .into_iter()
                                .enumerate()
                                {
                                    let selected = self.profile == profile;
                                    let label = locale.profile_label(profile);
                                    let btn = Button::new(RichText::new(label).size(11.5).color(
                                        if selected {
                                            TEXT_ON_ACCENT
                                        } else {
                                            TEXT_SECONDARY
                                        },
                                    ))
                                    .fill(if selected {
                                        ACCENT
                                    } else {
                                        Color32::TRANSPARENT
                                    })
                                    .stroke(if selected {
                                        Stroke::new(1.0, ACCENT_TEXT)
                                    } else {
                                        Stroke::NONE
                                    })
                                    .min_size(Vec2::new(cols[idx].available_width(), 28.0));
                                    if cols[idx].add(btn).clicked() {
                                        self.profile = profile;
                                    }
                                }
                            });
                        });
                    });
                ui.label(
                    RichText::new(locale.profile_hint(self.profile))
                        .size(11.0)
                        .color(TEXT_MUTED),
                );
            });

        // Bottom CTA pinned cleanly below scroll area (no collision at 520px height)
        ui.separator();
        ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
            let queued = self.queued_count();
            let can_start = !self.busy && queued > 0;

            if self.busy {
                let label = if self.cancelling {
                    locale.cancelling_btn()
                } else {
                    locale.cancel_btn()
                };
                let cancel_btn = Button::new(RichText::new(label).size(13.5).strong().color(
                    if self.cancelling {
                        TEXT_MUTED
                    } else {
                        TEXT_ON_ACCENT
                    },
                ))
                .fill(if self.cancelling {
                    BG_BUTTON
                } else {
                    Color32::from_rgb(127, 29, 29)
                })
                .stroke(if self.cancelling {
                    Stroke::new(1.0, BORDER)
                } else {
                    Stroke::NONE
                })
                .min_size(Vec2::new(ui.available_width(), 36.0));
                if ui
                    .add_enabled(!self.cancelling, cancel_btn)
                    .on_hover_text(locale.cancel_tip())
                    .clicked()
                {
                    self.trigger_cancel();
                }
            } else {
                let enabled = can_start && !self.metadata_notice_pending;
                let cta_btn = Button::new(
                    RichText::new(locale.compress_cta(queued))
                        .size(13.5)
                        .strong()
                        .color(if enabled { TEXT_ON_ACCENT } else { TEXT_MUTED }),
                )
                .fill(if enabled { ACCENT } else { BG_BUTTON })
                .stroke(if enabled {
                    Stroke::NONE
                } else {
                    Stroke::new(1.0, BORDER)
                })
                .min_size(Vec2::new(ui.available_width(), 36.0));
                let cta_tip = locale.compress_tip(queued, self.metadata_notice_pending);
                if ui
                    .add_enabled(enabled, cta_btn)
                    .on_hover_text(cta_tip)
                    .on_disabled_hover_text(cta_tip)
                    .clicked()
                {
                    if self.metadata_notice_seen {
                        self.start_compression(ui.ctx().clone());
                    } else {
                        self.metadata_notice_pending = true;
                    }
                }
            }

            if let Some(error) = self.worker_error.clone() {
                let mut dismiss = false;
                Frame::NONE
                    .fill(Color32::from_rgb(38, 16, 18))
                    .stroke(Stroke::new(1.0, ERROR))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&error).size(11.5).color(ERROR));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let dismiss_btn =
                                    Button::new(RichText::new("×").size(13.0).color(ERROR))
                                        .fill(Color32::TRANSPARENT)
                                        .stroke(Stroke::NONE);
                                let resp = ui.add(dismiss_btn).on_hover_text(locale.dismiss_tip());
                                let dismiss_label = locale.dismiss_tip();
                                resp.widget_info(move || {
                                    WidgetInfo::labeled(Role::Button, true, dismiss_label)
                                });
                                if resp.clicked() {
                                    dismiss = true;
                                }
                            });
                        });
                    });
                if dismiss {
                    self.worker_error = None;
                }
            }
        });
    }

    fn render_metadata_modal(&mut self, ctx: &egui::Context) {
        if !self.metadata_notice_pending {
            return;
        }
        let locale = self.locale;

        let screen = ctx.content_rect();
        egui::Area::new(egui::Id::unique("metadata-modal-backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter()
                    .rect_filled(rect, CornerRadius::ZERO, Color32::from_black_alpha(150));
                if resp.clicked() {
                    self.metadata_notice_pending = false;
                }
            });

        let mut continue_compression = false;
        let mut cancel = false;

        egui::Window::new(locale.metadata_title())
            .id(egui::Id::unique("metadata-modal"))
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(360.0, 0.0))
            .frame(
                Frame::NONE
                    .fill(WARN_BG)
                    .stroke(Stroke::new(1.0, WARN_BORDER))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(20)),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 10.0);
                ui.label(
                    RichText::new(locale.metadata_title())
                        .size(15.0)
                        .strong()
                        .color(WARN_TEXT),
                );
                ui.label(
                    RichText::new(locale.metadata_body())
                        .size(13.0)
                        .color(TEXT_PRIMARY),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let ok_btn = Button::new(
                            RichText::new(locale.metadata_confirm())
                                .size(12.5)
                                .strong()
                                .color(TEXT_ON_ACCENT),
                        )
                        .fill(ACCENT)
                        .stroke(Stroke::NONE)
                        .min_size(Vec2::new(140.0, 32.0));
                        if ui.add(ok_btn).clicked() {
                            continue_compression = true;
                        }
                        let cancel_btn = Button::new(
                            RichText::new(locale.cancel_btn())
                                .size(12.5)
                                .color(TEXT_SECONDARY),
                        )
                        .fill(BG_BUTTON)
                        .stroke(Stroke::new(1.0, BORDER))
                        .min_size(Vec2::new(88.0, 32.0));
                        if ui.add(cancel_btn).clicked() {
                            cancel = true;
                        }
                    });
                });
            });

        if cancel {
            self.metadata_notice_pending = false;
        }
        if continue_compression {
            self.metadata_notice_pending = false;
            self.metadata_notice_seen = true;
            self.start_compression(ctx.clone());
        }
    }

    fn render_queue(&mut self, ui: &mut egui::Ui) {
        let locale = self.locale;
        let total = self.rows.len();
        let queued = self.queued_count();
        let total_saved = self.total_saved_bytes();
        let has_completed = self
            .rows
            .iter()
            .any(|row| matches!(row.status, FileStatus::Done(_)));
        let has_retryable = self
            .rows
            .iter()
            .any(|row| matches!(row.status, FileStatus::Failed(_) | FileStatus::Cancelled));
        let open_dir = if has_completed {
            self.last_output_directory()
        } else {
            None
        };
        let is_hovering_files =
            !self.busy && ui.ctx().input(|input| !input.raw.hovered_files.is_empty());

        // Compact Queue Header
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(locale.queue_heading())
                    .size(15.0)
                    .strong()
                    .color(TEXT_PRIMARY),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(locale.queue_summary(total, queued))
                    .monospace()
                    .size(12.0)
                    .color(TEXT_SECONDARY),
            );
            if total_saved > 0 {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(locale.total_saved_summary(total_saved))
                        .monospace()
                        .size(12.0)
                        .color(SUCCESS),
                );
            }
            if self.busy {
                ui.add_space(6.0);
                ui.spinner();
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !self.rows.is_empty() {
                    let clear_all_btn =
                        Button::new(RichText::new(locale.clear_all_btn()).size(11.5).color(
                            if !self.busy {
                                TEXT_SECONDARY
                            } else {
                                TEXT_MUTED
                            },
                        ))
                        .fill(BG_SURFACE)
                        .stroke(Stroke::new(1.0, BORDER));
                    if ui.add_enabled(!self.busy, clear_all_btn).clicked() {
                        self.clear_all();
                    }
                }

                let clear_btn = Button::new(
                    RichText::new(locale.clear_completed_btn())
                        .size(11.5)
                        .color(if has_completed {
                            TEXT_PRIMARY
                        } else {
                            TEXT_MUTED
                        }),
                )
                .fill(BG_SURFACE)
                .stroke(Stroke::new(1.0, BORDER));
                if ui.add_enabled(has_completed, clear_btn).clicked() {
                    self.clear_completed();
                }

                if has_retryable {
                    let retry_btn = Button::new(
                        RichText::new(locale.retry_all_btn())
                            .size(11.5)
                            .color(if !self.busy { ACCENT_TEXT } else { TEXT_MUTED }),
                    )
                    .fill(BG_SURFACE)
                    .stroke(Stroke::new(1.0, BORDER));
                    if ui
                        .add_enabled(!self.busy, retry_btn)
                        .on_hover_text(locale.retry_all_tip())
                        .clicked()
                    {
                        self.retry_failed_and_cancelled();
                    }
                }

                if let Some(dir) = &open_dir {
                    let open_btn = Button::new(
                        RichText::new(locale.open_folder_btn())
                            .size(11.5)
                            .strong()
                            .color(TEXT_ON_ACCENT),
                    )
                    .fill(ACCENT)
                    .stroke(Stroke::NONE);
                    if ui
                        .add(open_btn)
                        .on_hover_text(dir.display().to_string())
                        .clicked()
                    {
                        open_folder_in_os(dir);
                    }
                }
            });
        });

        if let Some(notice) = self.drop_notice.clone() {
            ui.add_space(6.0);
            let mut dismiss = false;
            Frame::NONE
                .fill(WARN_BG)
                .stroke(Stroke::new(1.0, WARN_BORDER))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(12, 6))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&notice).size(11.5).color(WARN_TEXT));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let dismiss_btn =
                                Button::new(RichText::new("×").size(13.0).color(WARN_TEXT))
                                    .fill(Color32::TRANSPARENT)
                                    .stroke(Stroke::NONE);
                            let resp = ui.add(dismiss_btn).on_hover_text(locale.dismiss_tip());
                            let dismiss_label = locale.dismiss_tip();
                            resp.widget_info(move || {
                                WidgetInfo::labeled(Role::Button, true, dismiss_label)
                            });
                            if resp.clicked() {
                                dismiss = true;
                            }
                        });
                    });
                });
            if dismiss {
                self.drop_notice = None;
            }
        }

        ui.add_space(10.0);

        // Footer reserved height
        let table_height = (ui.available_height() - 36.0).max(160.0);
        let mut remove_index: Option<usize> = None;
        let mut retry_index: Option<usize> = None;
        let mut select_index: Option<usize> = None;
        let mut trigger_pick_images = false;

        Frame::NONE
            .fill(if is_hovering_files {
                BG_DROP_HOVER
            } else {
                BG_PANEL
            })
            .stroke(if is_hovering_files {
                Stroke::new(1.5, ACCENT_TEXT)
            } else {
                Stroke::new(1.0, BORDER)
            })
            .corner_radius(CornerRadius::same(6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(table_height);

                if !self.rows.is_empty() {
                    if is_hovering_files {
                        Frame::NONE
                            .fill(BG_DROP_HOVER)
                            .inner_margin(Margin::symmetric(16, 8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.centered_and_justified(|ui| {
                                    ui.label(
                                        RichText::new(locale.drop_banner())
                                            .size(12.0)
                                            .strong()
                                            .color(ACCENT_TEXT),
                                    );
                                });
                            });
                        ui.separator();
                    }

                    Frame::NONE
                        .fill(BG_DEEP)
                        .inner_margin(Margin::symmetric(16, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let layout =
                                queue_columns(ui.available_width(), ui.spacing().item_spacing.x);
                            ui.horizontal(|ui| {
                                ui.allocate_ui_with_layout(
                                    Vec2::new(layout.file_w, 16.0),
                                    Layout::left_to_right(Align::Center),
                                    |ui| {
                                        ui.label(
                                            RichText::new(locale.col_file())
                                                .size(11.5)
                                                .strong()
                                                .color(TEXT_MUTED),
                                        );
                                    },
                                );
                                if layout.stacked {
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(layout.result_w, 16.0),
                                        Layout::right_to_left(Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new(locale.col_size_result())
                                                    .size(11.5)
                                                    .strong()
                                                    .color(TEXT_MUTED),
                                            );
                                        },
                                    );
                                } else {
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(layout.size_w, 16.0),
                                        Layout::right_to_left(Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new(locale.col_size())
                                                    .size(11.5)
                                                    .strong()
                                                    .color(TEXT_MUTED),
                                            );
                                        },
                                    );
                                    ui.add_space(12.0);
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(layout.result_w, 16.0),
                                        Layout::right_to_left(Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new(locale.col_result())
                                                    .size(11.5)
                                                    .strong()
                                                    .color(TEXT_MUTED),
                                            );
                                        },
                                    );
                                }
                                ui.add_space(layout.actions_w);
                            });
                        });

                    ui.separator();
                }

                if self.busy && self.batch_total > 0 {
                    let progress =
                        (self.batch_completed as f32 / self.batch_total as f32).clamp(0.0, 1.0);
                    ui.add(
                        egui::ProgressBar::new(progress)
                            .desired_height(4.0)
                            .fill(ACCENT_TEXT)
                            .corner_radius(CornerRadius::ZERO),
                    );
                }

                if self.rows.is_empty() {
                    ui.allocate_ui_with_layout(
                        Vec2::new(ui.available_width(), table_height.max(120.0)),
                        Layout::centered_and_justified(egui::Direction::TopDown),
                        |ui| {
                            ui.vertical_centered(|ui| {
                                ui.add_space(((table_height - 110.0) * 0.45).max(20.0));
                                let title = if is_hovering_files {
                                    locale.drop_banner()
                                } else {
                                    locale.empty_title()
                                };
                                ui.label(RichText::new(title).size(14.5).strong().color(
                                    if is_hovering_files {
                                        ACCENT_TEXT
                                    } else {
                                        TEXT_PRIMARY
                                    },
                                ));
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(locale.empty_subtitle())
                                        .size(12.5)
                                        .color(TEXT_MUTED),
                                );
                                ui.add_space(14.0);
                                let empty_btn = Button::new(
                                    RichText::new(locale.add_images_long())
                                        .size(12.5)
                                        .strong()
                                        .color(TEXT_PRIMARY),
                                )
                                .fill(BG_BUTTON)
                                .stroke(Stroke::new(1.0, BORDER))
                                .min_size(Vec2::new(168.0, 34.0));
                                if ui.add_enabled(!self.busy, empty_btn).clicked() {
                                    trigger_pick_images = true;
                                }
                            });
                        },
                    );
                } else {
                    let header_offset = if is_hovering_files { 74.0 } else { 40.0 };
                    ScrollArea::vertical()
                        .id_salt("queue-scroll")
                        .auto_shrink([false, false])
                        .max_height((table_height - header_offset).max(120.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let profile = self.profile;
                            let quality = self.quality;
                            let busy = self.busy;
                            let selected_row = self.selected_row;

                            for (idx, row) in self.rows.iter().enumerate() {
                                if idx > 0 {
                                    ui.separator();
                                }
                                let hover_id = ui.scope_id().with(("row-hover", idx));
                                let was_hovered = ui
                                    .data(|data| data.get_temp::<bool>(hover_id).unwrap_or(false));
                                let is_selected = selected_row == Some(idx);

                                let row_fill = if is_selected {
                                    BG_ROW_SELECTED
                                } else if was_hovered {
                                    BG_ROW_HOVER
                                } else {
                                    Color32::TRANSPARENT
                                };

                                let row_resp = Frame::NONE
                                    .fill(row_fill)
                                    .inner_margin(Margin::symmetric(16, 10))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        let layout = queue_columns(
                                            ui.available_width(),
                                            ui.spacing().item_spacing.x,
                                        );
                                        ui.horizontal(|ui| {
                                            let name = row
                                                .path
                                                .file_name()
                                                .unwrap_or(row.path.as_os_str())
                                                .to_string_lossy()
                                                .into_owned();

                                            // Column 1: File + subtitle
                                            ui.allocate_ui_with_layout(
                                                Vec2::new(layout.file_w, 38.0),
                                                Layout::top_down(Align::LEFT),
                                                |ui| {
                                                    ui.add(
                                                        egui::Label::new(
                                                            RichText::new(&name)
                                                                .size(14.0)
                                                                .strong()
                                                                .color(TEXT_PRIMARY),
                                                        )
                                                        .truncate(),
                                                    )
                                                    .on_hover_text(&name);
                                                    let subtitle = match &row.status {
                                                        FileStatus::Done(res) => {
                                                            res.output_path.display().to_string()
                                                        }
                                                        FileStatus::Pending => locale
                                                            .row_ready_subtitle(profile, quality),
                                                        FileStatus::Processing => {
                                                            locale.row_compressing().to_owned()
                                                        }
                                                        FileStatus::Cancelled => {
                                                            row.path.display().to_string()
                                                        }
                                                        FileStatus::Failed(err) => err.clone(),
                                                    };
                                                    let sub_color = if matches!(
                                                        row.status,
                                                        FileStatus::Failed(_)
                                                    ) {
                                                        ERROR
                                                    } else {
                                                        TEXT_MUTED
                                                    };
                                                    ui.add(
                                                        egui::Label::new(
                                                            RichText::new(&subtitle)
                                                                .monospace()
                                                                .size(11.5)
                                                                .color(sub_color),
                                                        )
                                                        .truncate(),
                                                    )
                                                    .on_hover_text(subtitle);
                                                },
                                            );

                                            let size_text = match &row.status {
                                                FileStatus::Done(res) => format!(
                                                    "{} → {}",
                                                    locale.format_bytes(res.input_bytes),
                                                    locale.format_bytes(res.output_bytes)
                                                ),
                                                _ => row
                                                    .input_bytes
                                                    .map(|b| locale.format_bytes(b))
                                                    .unwrap_or_else(|| "—".to_owned()),
                                            };

                                            if layout.stacked {
                                                ui.allocate_ui_with_layout(
                                                    Vec2::new(layout.result_w, 38.0),
                                                    Layout::top_down(Align::RIGHT),
                                                    |ui| {
                                                        ui.add(
                                                            egui::Label::new(
                                                                RichText::new(&size_text)
                                                                    .monospace()
                                                                    .size(12.0)
                                                                    .color(TEXT_PRIMARY),
                                                            )
                                                            .truncate(),
                                                        );
                                                        render_row_result(ui, &row.status, locale);
                                                    },
                                                );
                                            } else {
                                                ui.allocate_ui_with_layout(
                                                    Vec2::new(layout.size_w, 38.0),
                                                    Layout::right_to_left(Align::Center),
                                                    |ui| {
                                                        ui.add(
                                                            egui::Label::new(
                                                                RichText::new(&size_text)
                                                                    .monospace()
                                                                    .size(12.5)
                                                                    .color(TEXT_PRIMARY),
                                                            )
                                                            .truncate(),
                                                        );
                                                    },
                                                );

                                                ui.add_space(12.0);
                                                ui.allocate_ui_with_layout(
                                                    Vec2::new(layout.result_w, 38.0),
                                                    Layout::right_to_left(Align::Center),
                                                    |ui| {
                                                        render_row_result(ui, &row.status, locale);
                                                    },
                                                );
                                            }

                                            // Column 4: Row actions (Retry + Remove)
                                            ui.allocate_ui_with_layout(
                                                Vec2::new(layout.actions_w, 38.0),
                                                Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    let can_remove = !busy
                                                        || !matches!(
                                                            row.status,
                                                            FileStatus::Processing
                                                        );
                                                    let rm_color = if can_remove {
                                                        TEXT_MUTED
                                                    } else {
                                                        Color32::from_rgb(55, 64, 84)
                                                    };
                                                    let rm_btn = Button::new(
                                                        RichText::new("×")
                                                            .size(14.0)
                                                            .color(rm_color),
                                                    )
                                                    .fill(Color32::TRANSPARENT)
                                                    .stroke(Stroke::NONE)
                                                    .sense(if can_remove {
                                                        Sense::click()
                                                    } else {
                                                        Sense::hover()
                                                    })
                                                    .min_size(Vec2::splat(24.0));
                                                    let rm_label = locale.remove_item_label(&name);
                                                    let rm_tip = if can_remove {
                                                        rm_label.clone()
                                                    } else {
                                                        locale.wait_completion_tip().to_owned()
                                                    };
                                                    let rm_resp =
                                                        ui.add(rm_btn).on_hover_text(rm_tip);
                                                    let rm_a11y = rm_label;
                                                    rm_resp.widget_info(move || {
                                                        WidgetInfo::labeled(
                                                            Role::Button,
                                                            can_remove,
                                                            rm_a11y.clone(),
                                                        )
                                                    });
                                                    if rm_resp.clicked() && can_remove {
                                                        remove_index = Some(idx);
                                                    }

                                                    if !busy
                                                        && matches!(
                                                            row.status,
                                                            FileStatus::Failed(_)
                                                                | FileStatus::Cancelled
                                                        )
                                                    {
                                                        let retry_label =
                                                            locale.retry_item_label(&name);
                                                        let retry_btn = Button::new(
                                                            RichText::new("↻")
                                                                .size(13.5)
                                                                .color(ACCENT_TEXT),
                                                        )
                                                        .fill(Color32::TRANSPARENT)
                                                        .stroke(Stroke::NONE)
                                                        .min_size(Vec2::splat(24.0));
                                                        let retry_resp = ui
                                                            .add(retry_btn)
                                                            .on_hover_text(&retry_label);
                                                        let retry_a11y = retry_label;
                                                        retry_resp.widget_info(move || {
                                                            WidgetInfo::labeled(
                                                                Role::Button,
                                                                true,
                                                                retry_a11y.clone(),
                                                            )
                                                        });
                                                        if retry_resp.clicked() {
                                                            retry_index = Some(idx);
                                                        }
                                                    }
                                                },
                                            );
                                        });
                                    });
                                if row_resp.response.interact(Sense::click()).clicked() {
                                    select_index = Some(idx);
                                }
                                ui.data_mut(|data| {
                                    data.insert_temp(hover_id, row_resp.response.hovered());
                                });
                            }
                        });
                }
            });

        if trigger_pick_images {
            self.pick_images();
        }
        if let Some(idx) = select_index {
            self.selected_row = Some(idx);
        }
        if let Some(idx) = retry_index
            && idx < self.rows.len()
        {
            self.rows[idx].status = FileStatus::Pending;
        }
        if let Some(idx) = remove_index {
            self.rows.remove(idx);
            self.clamp_selection();
        }

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if !self.rows.is_empty() {
                ui.label(
                    RichText::new(locale.footer_drop_hint())
                        .size(11.5)
                        .color(TEXT_MUTED),
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(format!(
                        "{} · Q{}",
                        locale.profile_label(self.profile),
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
        self.handle_shortcuts(&ctx);

        let window_w = ctx.content_rect().width();
        let compact = window_w < 920.0;
        let sidebar_w = if compact { 256.0 } else { 300.0 };
        let sidebar_pad = if compact { 16 } else { 20 };
        let central_pad = if compact { 16 } else { 24 };

        egui::Panel::left("control-rail")
            .exact_size(sidebar_w)
            .resizable(false)
            .frame(
                Frame::NONE
                    .fill(BG_PANEL)
                    .stroke(Stroke::new(1.0, BORDER))
                    .inner_margin(Margin::same(sidebar_pad)),
            )
            .show(ui, |ui| {
                self.render_sidebar(ui, compact);
            });

        egui::CentralPanel::default()
            .frame(
                Frame::NONE
                    .fill(BG_MAIN)
                    .inner_margin(Margin::same(central_pad)),
            )
            .show(ui, |ui| {
                self.render_queue(ui);
            });

        self.render_metadata_modal(&ctx);
    }
}

struct QueueColumnLayout {
    stacked: bool,
    file_w: f32,
    size_w: f32,
    result_w: f32,
    actions_w: f32,
}

fn queue_columns(available_width: f32, spacing: f32) -> QueueColumnLayout {
    let actions_w = 54.0;
    if available_width < 580.0 {
        let result_w = (available_width * 0.42).clamp(140.0, 200.0);
        let file_w = (available_width - result_w - actions_w - 2.0 * spacing).max(100.0);
        QueueColumnLayout {
            stacked: true,
            file_w,
            size_w: 0.0,
            result_w,
            actions_w,
        }
    } else {
        let size_w = 150.0;
        let result_w = 205.0;
        let gap = 12.0;
        let file_w =
            (available_width - size_w - gap - result_w - actions_w - 4.0 * spacing).max(140.0);
        QueueColumnLayout {
            stacked: false,
            file_w,
            size_w,
            result_w,
            actions_w,
        }
    }
}

fn render_row_result(ui: &mut egui::Ui, status: &FileStatus, locale: Locale) {
    match status {
        FileStatus::Done(res) => {
            if let Ok(saved) = u64::try_from(res.saved_bytes())
                && saved > 0
            {
                let pct = if res.input_bytes > 0 {
                    (saved as f64 / res.input_bytes as f64) * 100.0
                } else {
                    0.0
                };
                ui.add(
                    egui::Label::new(
                        RichText::new(locale.status_saved(saved, pct))
                            .monospace()
                            .size(11.5)
                            .color(SUCCESS),
                    )
                    .truncate(),
                );
            } else {
                ui.label(
                    RichText::new(locale.status_no_reduction())
                        .size(11.5)
                        .color(TEXT_SECONDARY),
                );
            }
        }
        FileStatus::Pending => {
            ui.label(
                RichText::new(locale.status_queued())
                    .size(11.5)
                    .color(ACCENT_TEXT),
            );
        }
        FileStatus::Processing => {
            ui.label(
                RichText::new(locale.status_processing())
                    .size(11.5)
                    .color(ACCENT_TEXT),
            );
        }
        FileStatus::Cancelled => {
            ui.label(
                RichText::new(locale.status_cancelled())
                    .size(11.5)
                    .color(TEXT_SECONDARY),
            );
        }
        FileStatus::Failed(_) => {
            ui.label(
                RichText::new(locale.status_failed())
                    .size(11.5)
                    .color(ERROR),
            );
        }
    }
}

fn resolve_output_dir(input: &Path, custom: Option<&Path>) -> PathBuf {
    if let Some(dir) = custom {
        return dir.to_path_buf();
    }
    let parent = input
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    parent.join("compressed")
}

fn is_supported_extension(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(OsStr::to_str)
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("png" | "jpg" | "jpeg" | "webp")
    )
}

fn partition_supported_paths(paths: Vec<PathBuf>) -> (Vec<PathBuf>, usize) {
    let mut supported = Vec::new();
    let mut skipped = 0usize;
    for path in paths {
        if path.is_file() && is_supported_extension(&path) {
            supported.push(path);
        } else {
            skipped += 1;
        }
    }
    (supported, skipped)
}

fn open_folder_in_os(dir: &Path) {
    #[cfg(target_os = "windows")]
    let _ = Command::new("explorer").arg(dir).spawn();
    #[cfg(target_os = "macos")]
    let _ = Command::new("open").arg(dir).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = Command::new("xdg-open").arg(dir).spawn();
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use image_compressor::compression::CompressionResult;

    use super::*;

    #[test]
    fn worker_messages_track_active_row_and_batch_progress() {
        let success_path = PathBuf::from("success.png");
        let failure_path = PathBuf::from("failure.png");
        let cancelled_path = PathBuf::from("cancelled.png");
        let mut app = App {
            rows: vec![
                QueueItem {
                    path: success_path.clone(),
                    input_bytes: Some(10),
                    status: FileStatus::Pending,
                },
                QueueItem {
                    path: failure_path.clone(),
                    input_bytes: Some(10),
                    status: FileStatus::Pending,
                },
                QueueItem {
                    path: cancelled_path.clone(),
                    input_bytes: Some(10),
                    status: FileStatus::Pending,
                },
            ],
            batch_total: 3,
            batch_completed: 0,
            ..App::default()
        };

        app.apply_message(WorkerMessage::Started(success_path.clone()));
        assert!(matches!(&app.rows[0].status, FileStatus::Processing));
        assert!(matches!(&app.rows[1].status, FileStatus::Pending));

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

        assert_eq!(app.batch_completed, 3);
        assert!(matches!(&app.rows[0].status, FileStatus::Done(_)));
        assert!(matches!(
            &app.rows[1].status,
            FileStatus::Failed(message) if message == "arquivo inválido"
        ));
        assert!(matches!(&app.rows[2].status, FileStatus::Cancelled));
    }

    #[test]
    fn clear_completed_preserves_failed_and_cancelled_and_retry_requeues_them() {
        let mut app = App {
            rows: vec![
                QueueItem {
                    path: PathBuf::from("ok.png"),
                    input_bytes: Some(100),
                    status: FileStatus::Done(CompressionResult {
                        output_path: PathBuf::from("compressed/ok_compressed.png"),
                        input_bytes: 100,
                        output_bytes: 50,
                    }),
                },
                QueueItem {
                    path: PathBuf::from("bad.png"),
                    input_bytes: Some(100),
                    status: FileStatus::Failed("erro".to_owned()),
                },
                QueueItem {
                    path: PathBuf::from("stop.png"),
                    input_bytes: Some(100),
                    status: FileStatus::Cancelled,
                },
            ],
            ..App::default()
        };

        app.clear_completed();
        assert_eq!(app.rows.len(), 2);
        assert!(matches!(&app.rows[0].status, FileStatus::Failed(_)));
        assert!(matches!(&app.rows[1].status, FileStatus::Cancelled));

        app.retry_failed_and_cancelled();
        assert!(matches!(&app.rows[0].status, FileStatus::Pending));
        assert!(matches!(&app.rows[1].status, FileStatus::Pending));
    }

    #[test]
    fn resolve_output_dir_uses_safe_compressed_subfolder_by_default() {
        let input = PathBuf::from("C:/photos/holiday.png");
        assert_eq!(
            resolve_output_dir(&input, None),
            PathBuf::from("C:/photos/compressed")
        );
        let custom = PathBuf::from("D:/exports");
        assert_eq!(resolve_output_dir(&input, Some(&custom)), custom);
    }

    #[test]
    fn supported_extension_check_is_case_insensitive() {
        assert!(is_supported_extension(Path::new("a.PNG")));
        assert!(is_supported_extension(Path::new("b.jpeg")));
        assert!(is_supported_extension(Path::new("c.WebP")));
        assert!(!is_supported_extension(Path::new("doc.pdf")));
        assert!(!is_supported_extension(Path::new("folder")));
    }

    #[test]
    fn format_bytes_respects_locale_separator() {
        assert_eq!(Locale::PtBr.format_bytes(0), "0 B");
        assert_eq!(Locale::PtBr.format_bytes(999), "999 B");
        assert_eq!(Locale::PtBr.format_bytes(1_000), "1 KB");
        assert_eq!(Locale::PtBr.format_bytes(1_049), "1 KB");
        assert_eq!(Locale::PtBr.format_bytes(1_050), "1,1 KB");
        assert_eq!(Locale::PtBr.format_bytes(1_500_000), "1,5 MB");
        assert_eq!(Locale::PtBr.format_bytes(2_000_000_000), "2 GB");

        assert_eq!(Locale::En.format_bytes(1_050), "1.1 KB");
        assert_eq!(Locale::En.format_bytes(1_500_000), "1.5 MB");
    }

    #[test]
    fn queue_columns_fit_within_min_and_default_widths() {
        let spacing = 8.0;
        let narrow = queue_columns(438.0, spacing);
        assert!(narrow.stacked);
        assert!(narrow.file_w + narrow.result_w + narrow.actions_w + 2.0 * spacing <= 438.5);

        let wide = queue_columns(738.0, spacing);
        assert!(!wide.stacked);
        assert!(
            wide.file_w + wide.size_w + 12.0 + wide.result_w + wide.actions_w + 4.0 * spacing
                <= 738.5
        );
    }
}
