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
use egui_material_icons::icons::{
    ICON_ADD, ICON_CHECK, ICON_CLOSE, ICON_DELETE, ICON_FOLDER, ICON_FOLDER_OPEN, ICON_IMAGE,
    ICON_REFRESH, ICON_SETTINGS,
};
use guainumbit::compression::{CompressionProfile, CompressionResult, compress_file_with_profile};

use crate::{
    i18n::Locale,
    settings::{
        AppSettings, DEFAULT_FONT_SIZE, MAX_FONT_SIZE, MIN_FONT_SIZE, ThemeMode, TypeScale,
    },
};

const SIDEBAR_ICON_PNG: &[u8] = include_bytes!("../assets/app_icon_128.png");

#[derive(Clone, Copy)]
struct ThemePalette {
    bg_main: Color32,
    bg_panel: Color32,
    bg_deep: Color32,
    bg_surface: Color32,
    bg_button: Color32,
    bg_button_hover: Color32,
    bg_row_hover: Color32,
    bg_row_selected: Color32,
    bg_drop_hover: Color32,
    border: Color32,
    accent: Color32,
    accent_text: Color32,
    text_primary: Color32,
    text_on_accent: Color32,
    text_secondary: Color32,
    text_muted: Color32,
    success: Color32,
    error: Color32,
    error_bg: Color32,
    warn_bg: Color32,
    warn_border: Color32,
    warn_text: Color32,
    danger_bg: Color32,
    disabled_icon: Color32,
}

impl ThemePalette {
    fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self {
                bg_main: Color32::from_rgb(4, 6, 11),
                bg_panel: Color32::from_rgb(7, 10, 18),
                bg_deep: Color32::from_rgb(2, 3, 5),
                bg_surface: Color32::from_rgb(10, 14, 24),
                bg_button: Color32::from_rgb(15, 21, 36),
                bg_button_hover: Color32::from_rgb(22, 31, 52),
                bg_row_hover: Color32::from_rgb(12, 17, 30),
                bg_row_selected: Color32::from_rgb(16, 26, 48),
                bg_drop_hover: Color32::from_rgb(11, 20, 38),
                border: Color32::from_rgb(28, 38, 60),
                accent: Color32::from_rgb(14, 116, 194),
                accent_text: Color32::from_rgb(96, 185, 255),
                text_primary: Color32::from_rgb(226, 234, 250),
                text_on_accent: Color32::from_rgb(245, 250, 255),
                text_secondary: Color32::from_rgb(172, 184, 210),
                text_muted: Color32::from_rgb(142, 155, 184),
                success: Color32::from_rgb(78, 222, 163),
                error: Color32::from_rgb(248, 113, 113),
                error_bg: Color32::from_rgb(38, 16, 18),
                warn_bg: Color32::from_rgb(24, 21, 14),
                warn_border: Color32::from_rgb(120, 92, 40),
                warn_text: Color32::from_rgb(234, 179, 80),
                danger_bg: Color32::from_rgb(127, 29, 29),
                disabled_icon: Color32::from_rgb(55, 64, 84),
            },
            ThemeMode::Light => Self {
                bg_main: Color32::from_rgb(245, 247, 251),
                bg_panel: Color32::from_rgb(255, 255, 255),
                bg_deep: Color32::from_rgb(238, 242, 248),
                bg_surface: Color32::from_rgb(241, 245, 250),
                bg_button: Color32::from_rgb(231, 237, 247),
                bg_button_hover: Color32::from_rgb(219, 229, 244),
                bg_row_hover: Color32::from_rgb(237, 242, 250),
                bg_row_selected: Color32::from_rgb(224, 235, 255),
                bg_drop_hover: Color32::from_rgb(229, 238, 255),
                border: Color32::from_rgb(213, 220, 232),
                accent: Color32::from_rgb(29, 78, 216),
                accent_text: Color32::from_rgb(29, 78, 216),
                text_primary: Color32::from_rgb(17, 24, 39),
                text_on_accent: Color32::from_rgb(255, 255, 255),
                text_secondary: Color32::from_rgb(55, 65, 81),
                text_muted: Color32::from_rgb(91, 101, 119),
                success: Color32::from_rgb(4, 120, 87),
                error: Color32::from_rgb(185, 28, 28),
                error_bg: Color32::from_rgb(254, 242, 242),
                warn_bg: Color32::from_rgb(255, 251, 235),
                warn_border: Color32::from_rgb(217, 119, 6),
                warn_text: Color32::from_rgb(146, 64, 14),
                danger_bg: Color32::from_rgb(185, 28, 28),
                disabled_icon: Color32::from_rgb(156, 163, 175),
            },
        }
    }
}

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
    settings: AppSettings,
    applied_theme: Option<ThemeMode>,
    settings_open: bool,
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
    icons_initialized: bool,
}

impl Default for App {
    fn default() -> Self {
        Self::new(AppSettings::default())
    }
}

impl App {
    pub fn new(settings: AppSettings) -> Self {
        Self {
            rows: Vec::new(),
            selected_row: None,
            output_directory: None,
            quality: 80,
            profile: CompressionProfile::Balanced,
            settings,
            applied_theme: None,
            settings_open: false,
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
            icons_initialized: false,
        }
    }

    fn ensure_icons(&mut self, ctx: &egui::Context) {
        if !self.icons_initialized {
            egui_material_icons::initialize(ctx);
            self.icons_initialized = true;
        }
    }

    fn palette(&self) -> ThemePalette {
        ThemePalette::for_mode(self.settings.theme)
    }

    fn ensure_theme(&mut self, ctx: &egui::Context) {
        if self.applied_theme == Some(self.settings.theme) {
            return;
        }
        let p = self.palette();
        let mut visuals = match self.settings.theme {
            ThemeMode::Dark => Visuals::dark(),
            ThemeMode::Light => Visuals::light(),
        };
        visuals.panel_fill = p.bg_main;
        visuals.window_fill = p.bg_panel;
        visuals.extreme_bg_color = p.bg_deep;
        visuals.faint_bg_color = p.bg_surface;
        visuals.override_text_color = Some(p.text_primary);
        visuals.widgets.noninteractive.bg_fill = p.bg_panel;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
        visuals.widgets.inactive.bg_fill = p.bg_button;
        visuals.widgets.inactive.weak_bg_fill = p.bg_button;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(6);
        visuals.widgets.hovered.bg_fill = p.bg_button_hover;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, p.accent_text);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(6);
        visuals.widgets.active.bg_fill = p.accent;
        visuals.widgets.active.bg_stroke = Stroke::new(1.5, p.accent_text);
        visuals.widgets.active.corner_radius = CornerRadius::same(6);
        visuals.selection.bg_fill = p.accent;
        visuals.selection.stroke = Stroke::new(1.5, p.accent_text);
        visuals.interact_cursor = Some(egui::CursorIcon::PointingHand);
        ctx.set_visuals(visuals);
        self.applied_theme = Some(self.settings.theme);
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

    fn completed_totals(&self) -> Option<(usize, u64, u64)> {
        let mut count = 0usize;
        let mut before = 0u64;
        let mut after = 0u64;
        for row in &self.rows {
            if let FileStatus::Done(res) = &row.status {
                count += 1;
                before = before.saturating_add(res.input_bytes);
                after = after.saturating_add(res.output_bytes);
            }
        }
        (count > 0).then_some((count, before, after))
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
        let (open_settings, open_files, pick_out, start_run, enter, escape, up, down, delete) = ctx
            .input(|input| {
                (
                    input.modifiers.command && input.key_pressed(egui::Key::Comma),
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

        if open_settings && !self.metadata_notice_pending {
            self.settings_open = !self.settings_open;
            return;
        }

        if self.settings_open {
            if escape {
                self.settings_open = false;
            }
            return;
        }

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
        let locale = self.settings.locale;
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
                let message = self.settings.locale.worker_spawn_error(&error.to_string());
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
                    self.worker_error =
                        Some(self.settings.locale.worker_disconnected_error().to_owned());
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
        let msg = self.settings.locale.worker_disconnected_error().to_owned();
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
            self.drop_notice = Some(self.settings.locale.drop_while_busy_notice().to_owned());
            return;
        }
        let (supported, skipped) = partition_supported_paths(dropped);
        if !supported.is_empty() {
            self.add_files(supported);
        }
        if skipped > 0 {
            self.drop_notice = Some(self.settings.locale.skipped_files_notice(skipped));
        } else {
            self.drop_notice = None;
        }
    }

    fn render_sidebar(&mut self, ui: &mut egui::Ui, compact: bool) {
        let locale = self.settings.locale;
        let p = self.palette();
        let ts = self.settings.type_scale();
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);

        let bottom_reserve = if self.worker_error.is_some() {
            104.0
        } else {
            58.0
        };
        let scroll_height = (ui.available_height() - bottom_reserve).max(120.0);

        ScrollArea::vertical()
            .id_salt("sidebar-scroll")
            .auto_shrink([false, false])
            .max_height(scroll_height)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());

                // Top Settings icon button
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let settings_btn = Button::new(
                            ICON_SETTINGS
                                .rich_text()
                                .size(ts.title)
                                .color(p.text_secondary),
                        )
                        .fill(p.bg_surface)
                        .stroke(Stroke::new(1.0, p.border))
                        .min_size(Vec2::splat(28.0));
                        let resp = ui.add(settings_btn).on_hover_text(locale.settings_tip());
                        let label = locale.settings_btn();
                        resp.widget_info(move || WidgetInfo::labeled(Role::Button, true, label));
                        if resp.clicked() {
                            self.settings_open = true;
                        }
                    });
                });

                // Top brand header (compacts when queue has items)
                if !self.rows.is_empty() {
                    ui.horizontal(|ui| {
                        if let Some(icon) = &self.sidebar_icon {
                            ui.add(
                                egui::Image::new((icon.id(), Vec2::splat(28.0)))
                                    .corner_radius(CornerRadius::same(7)),
                            );
                        }
                        ui.label(
                            RichText::new(locale.app_title())
                                .size(ts.title)
                                .strong()
                                .color(p.text_primary),
                        );
                    });
                } else {
                    let icon_size = if compact { 44.0 } else { 52.0 };
                    ui.vertical_centered(|ui| {
                        if let Some(icon) = &self.sidebar_icon {
                            ui.add(
                                egui::Image::new((icon.id(), Vec2::splat(icon_size)))
                                    .corner_radius(CornerRadius::same(12)),
                            );
                            ui.add_space(4.0);
                        }
                        ui.label(
                            RichText::new(locale.app_title())
                                .size(ts.title)
                                .strong()
                                .color(p.text_primary),
                        );
                        ui.label(
                            RichText::new(locale.offline_reassurance())
                                .size(ts.caption)
                                .color(p.text_secondary),
                        );
                    });
                }

                ui.add_space(2.0);
                ui.separator();

                // FILES section
                ui.label(
                    RichText::new(locale.section_files())
                        .size(ts.caption)
                        .strong()
                        .color(p.text_muted),
                );

                ui.columns(2, |columns| {
                    let add_label = locale.add_images_short().trim_start_matches("+ ");
                    let add_btn = Button::new((
                        ICON_ADD.rich_text().size(ts.label).color(p.text_primary),
                        RichText::new(add_label)
                            .size(ts.label)
                            .color(p.text_primary),
                    ))
                    .fill(p.bg_button)
                    .stroke(Stroke::new(1.0, p.border))
                    .min_size(Vec2::new(columns[0].available_width(), 34.0));
                    if columns[0]
                        .add_enabled(!self.busy, add_btn)
                        .on_hover_text(locale.add_images_tip())
                        .clicked()
                    {
                        self.pick_images();
                    }

                    let out_btn = Button::new((
                        ICON_FOLDER.rich_text().size(ts.label).color(p.text_primary),
                        RichText::new(locale.output_btn())
                            .size(ts.label)
                            .color(p.text_primary),
                    ))
                    .fill(p.bg_button)
                    .stroke(Stroke::new(1.0, p.border))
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
                    .fill(p.bg_deep)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(12, 9))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let mut reset_dest = false;
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(locale.destination_label())
                                    .size(ts.caption)
                                    .strong()
                                    .color(p.text_muted),
                            );
                            if self.output_directory.is_some() {
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let reset_btn = Button::new(
                                        RichText::new(locale.use_default_btn())
                                            .size(ts.caption)
                                            .color(p.accent_text),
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
                                let full = dir.display().to_string();
                                let short = dir
                                    .file_name()
                                    .map(|name| format!("…/{}", name.to_string_lossy()))
                                    .unwrap_or_else(|| full.clone());
                                (
                                    short,
                                    format!("{full}\n{}", locale.click_change_destination()),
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
                                    .size(ts.caption)
                                    .color(p.text_secondary),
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
                        .size(ts.caption)
                        .strong()
                        .color(p.text_muted),
                );

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(locale.quality_label())
                            .size(ts.body)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        Frame::NONE
                            .fill(p.bg_deep)
                            .stroke(Stroke::new(1.0, p.border))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::symmetric(9, 4))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(self.quality.to_string())
                                        .monospace()
                                        .size(ts.label)
                                        .color(p.accent_text),
                                );
                            });
                    });
                });

                ui.scope(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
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
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(locale.quality_low_label())
                                .size(ts.caption)
                                .color(p.text_muted),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(locale.quality_high_label())
                                    .size(ts.caption)
                                    .color(p.text_muted),
                            );
                        });
                    });
                });
                ui.label(
                    RichText::new(locale.quality_hint(self.quality))
                        .size(ts.caption)
                        .color(p.text_muted),
                );

                ui.label(
                    RichText::new(locale.profile_heading())
                        .size(ts.body)
                        .strong()
                        .color(p.text_primary),
                );
                Frame::NONE
                    .fill(p.bg_deep)
                    .stroke(Stroke::new(1.0, p.border))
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
                                    let btn = Button::new(
                                        RichText::new(label).size(ts.caption).color(if selected {
                                            p.text_on_accent
                                        } else {
                                            p.text_secondary
                                        }),
                                    )
                                    .wrap_mode(egui::TextWrapMode::Extend)
                                    .fill(if selected {
                                        p.accent
                                    } else {
                                        Color32::TRANSPARENT
                                    })
                                    .stroke(if selected {
                                        Stroke::new(1.0, p.accent_text)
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
                        .size(ts.caption)
                        .color(p.text_muted),
                );
            });

        // Bottom CTA pinned cleanly below scroll area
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
                let cancel_btn = Button::new(RichText::new(label).size(ts.body).strong().color(
                    if self.cancelling {
                        p.text_muted
                    } else {
                        p.text_on_accent
                    },
                ))
                .fill(if self.cancelling {
                    p.bg_button
                } else {
                    p.danger_bg
                })
                .stroke(if self.cancelling {
                    Stroke::new(1.0, p.border)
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
                        .size(ts.body)
                        .strong()
                        .color(if enabled {
                            p.text_on_accent
                        } else {
                            p.text_secondary
                        }),
                )
                .fill(if enabled { p.accent } else { p.bg_button })
                .stroke(if enabled {
                    Stroke::NONE
                } else {
                    Stroke::new(1.0, p.border)
                })
                .min_size(Vec2::new(ui.available_width(), 42.0));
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
                    .fill(p.error_bg)
                    .stroke(Stroke::new(1.0, p.error))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&error).size(ts.caption).color(p.error));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let dismiss_btn = Button::new(
                                    ICON_CLOSE.rich_text().size(ts.label).color(p.error),
                                )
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

    fn render_settings_modal(&mut self, ctx: &egui::Context) {
        if !self.settings_open {
            return;
        }
        let locale = self.settings.locale;
        let p = self.palette();
        let ts = self.settings.type_scale();

        let screen = ctx.content_rect();
        egui::Area::new(egui::Id::unique("settings-modal-backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter()
                    .rect_filled(rect, CornerRadius::ZERO, Color32::from_black_alpha(140));
                if resp.clicked() {
                    self.settings_open = false;
                }
            });

        let mut close_requested = false;
        let mut changed = false;

        egui::Window::new(locale.settings_btn())
            .id(egui::Id::unique("settings-modal"))
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(380.0, 0.0))
            .frame(
                Frame::NONE
                    .fill(p.bg_panel)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(20)),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 12.0);
                ui.label(
                    RichText::new(locale.settings_btn())
                        .size(ts.title)
                        .strong()
                        .color(p.text_primary),
                );
                ui.separator();

                // Language
                ui.label(
                    RichText::new(locale.language_label())
                        .size(ts.body)
                        .strong()
                        .color(p.text_primary),
                );
                Frame::NONE
                    .fill(p.bg_deep)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::same(4))
                    .show(ui, |ui| {
                        ui.columns(2, |cols| {
                            for (idx, (target_locale, label)) in
                                [(Locale::PtBr, "Português (BR)"), (Locale::En, "English")]
                                    .into_iter()
                                    .enumerate()
                            {
                                let selected = self.settings.locale == target_locale;
                                let btn = Button::new(RichText::new(label).size(ts.label).color(
                                    if selected {
                                        p.text_on_accent
                                    } else {
                                        p.text_secondary
                                    },
                                ))
                                .fill(if selected {
                                    p.accent
                                } else {
                                    Color32::TRANSPARENT
                                })
                                .stroke(if selected {
                                    Stroke::new(1.0, p.accent_text)
                                } else {
                                    Stroke::NONE
                                })
                                .min_size(Vec2::new(cols[idx].available_width(), 30.0));
                                if cols[idx].add(btn).clicked() && !selected {
                                    self.settings.locale = target_locale;
                                    ctx.send_viewport_cmd(egui::ViewportCommand::Title(
                                        target_locale.app_title().to_owned(),
                                    ));
                                    changed = true;
                                }
                            }
                        });
                    });

                // Theme
                ui.label(
                    RichText::new(locale.theme_label())
                        .size(ts.body)
                        .strong()
                        .color(p.text_primary),
                );
                Frame::NONE
                    .fill(p.bg_deep)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::same(4))
                    .show(ui, |ui| {
                        ui.columns(2, |cols| {
                            for (idx, (mode, label)) in [
                                (ThemeMode::Dark, locale.theme_dark()),
                                (ThemeMode::Light, locale.theme_light()),
                            ]
                            .into_iter()
                            .enumerate()
                            {
                                let selected = self.settings.theme == mode;
                                let btn = Button::new(RichText::new(label).size(ts.label).color(
                                    if selected {
                                        p.text_on_accent
                                    } else {
                                        p.text_secondary
                                    },
                                ))
                                .fill(if selected {
                                    p.accent
                                } else {
                                    Color32::TRANSPARENT
                                })
                                .stroke(if selected {
                                    Stroke::new(1.0, p.accent_text)
                                } else {
                                    Stroke::NONE
                                })
                                .min_size(Vec2::new(cols[idx].available_width(), 30.0));
                                if cols[idx].add(btn).clicked() && !selected {
                                    self.settings.theme = mode;
                                    changed = true;
                                }
                            }
                        });
                    });

                // Font size (px)
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(locale.font_size_label())
                            .size(ts.body)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        Frame::NONE
                            .fill(p.bg_deep)
                            .stroke(Stroke::new(1.0, p.border))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::symmetric(9, 4))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(format!("{} px", self.settings.font_size))
                                        .monospace()
                                        .size(ts.label)
                                        .color(p.accent_text),
                                );
                            });
                    });
                });

                let prev_font = self.settings.font_size;
                ui.scope(|ui| {
                    ui.spacing_mut().slider_width = ui.available_width();
                    let resp = ui.add(
                        Slider::new(&mut self.settings.font_size, MIN_FONT_SIZE..=MAX_FONT_SIZE)
                            .show_value(false),
                    );
                    let f_val = self.settings.font_size;
                    let f_label = locale.font_size_label();
                    resp.widget_info(move || {
                        WidgetInfo::labeled(Role::Slider, true, format!("{f_label}: {f_val} px"))
                    });
                });
                if self.settings.font_size != prev_font {
                    changed = true;
                }

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{MIN_FONT_SIZE} px"))
                            .monospace()
                            .size(ts.caption)
                            .color(p.text_muted),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{MAX_FONT_SIZE} px"))
                                .monospace()
                                .size(ts.caption)
                                .color(p.text_muted),
                        );
                    });
                });

                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if self.settings.font_size != DEFAULT_FONT_SIZE {
                        let reset_btn = Button::new(
                            RichText::new(locale.reset_font_btn())
                                .size(ts.caption)
                                .color(p.accent_text),
                        )
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::NONE);
                        if ui.add(reset_btn).clicked() {
                            self.settings.font_size = DEFAULT_FONT_SIZE;
                            changed = true;
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let close_btn = Button::new(
                            RichText::new(locale.close_btn())
                                .size(ts.label)
                                .strong()
                                .color(p.text_on_accent),
                        )
                        .fill(p.accent)
                        .stroke(Stroke::NONE)
                        .min_size(Vec2::new(96.0, 32.0));
                        if ui.add(close_btn).clicked() {
                            close_requested = true;
                        }
                    });
                });
            });

        if changed {
            self.settings.save();
        }
        if close_requested {
            self.settings_open = false;
        }
    }

    fn render_metadata_modal(&mut self, ctx: &egui::Context) {
        if !self.metadata_notice_pending {
            return;
        }
        let locale = self.settings.locale;
        let p = self.palette();
        let ts = self.settings.type_scale();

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
                    .fill(p.warn_bg)
                    .stroke(Stroke::new(1.0, p.warn_border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(20)),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                ui.label(
                    RichText::new(locale.metadata_title())
                        .size(ts.title)
                        .strong()
                        .color(p.warn_text),
                );
                ui.label(
                    RichText::new(locale.metadata_body())
                        .size(ts.body)
                        .color(p.text_primary),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let ok_btn = Button::new(
                            RichText::new(locale.metadata_confirm())
                                .size(ts.label)
                                .strong()
                                .color(p.text_on_accent),
                        )
                        .fill(p.accent)
                        .stroke(Stroke::NONE)
                        .min_size(Vec2::new(140.0, 32.0));
                        if ui.add(ok_btn).clicked() {
                            continue_compression = true;
                        }
                        let cancel_btn = Button::new(
                            RichText::new(locale.cancel_btn())
                                .size(ts.label)
                                .color(p.text_secondary),
                        )
                        .fill(p.bg_button)
                        .stroke(Stroke::new(1.0, p.border))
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
        let locale = self.settings.locale;
        let p = self.palette();
        let ts = self.settings.type_scale();
        let row_h = (ts.body + ts.caption + 14.0).max(38.0);
        let header_h = (ts.caption + 6.0).max(18.0);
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
                    .size(ts.title)
                    .strong()
                    .color(p.text_primary),
            );
            if !self.rows.is_empty() {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(locale.queue_summary(total, queued))
                        .monospace()
                        .size(ts.label)
                        .color(p.text_secondary),
                );
                if total_saved > 0 {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(locale.total_saved_summary(total_saved))
                            .monospace()
                            .size(ts.label)
                            .color(p.success),
                    );
                }
            }
            if self.busy {
                ui.add_space(6.0);
                ui.spinner();
            }
            if !self.rows.is_empty() {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let enabled = !self.busy;
                    let clear_all_btn =
                        Button::new(ICON_DELETE.rich_text().size(ts.body).color(if enabled {
                            p.text_secondary
                        } else {
                            p.text_muted
                        }))
                        .fill(p.bg_surface)
                        .stroke(Stroke::new(1.0, p.border))
                        .min_size(Vec2::splat(28.0));
                    let resp = ui
                        .add_enabled(enabled, clear_all_btn)
                        .on_hover_text(locale.clear_all_btn());
                    let label = locale.clear_all_btn();
                    resp.widget_info(move || WidgetInfo::labeled(Role::Button, enabled, label));
                    if resp.clicked() {
                        self.clear_all();
                    }

                    let clear_color = if has_completed {
                        p.text_primary
                    } else {
                        p.text_secondary
                    };
                    let clear_btn = Button::new((
                        ICON_CHECK.rich_text().size(ts.caption).color(clear_color),
                        RichText::new(locale.clear_completed_btn())
                            .size(ts.caption)
                            .color(clear_color),
                    ))
                    .fill(p.bg_surface)
                    .stroke(Stroke::new(1.0, p.border));
                    if ui.add_enabled(has_completed, clear_btn).clicked() {
                        self.clear_completed();
                    }

                    if has_retryable {
                        let enabled = !self.busy;
                        let retry_btn =
                            Button::new(ICON_REFRESH.rich_text().size(ts.body).color(if enabled {
                                p.accent_text
                            } else {
                                p.text_muted
                            }))
                            .fill(p.bg_surface)
                            .stroke(Stroke::new(1.0, p.border))
                            .min_size(Vec2::splat(28.0));
                        let resp = ui
                            .add_enabled(enabled, retry_btn)
                            .on_hover_text(locale.retry_all_tip());
                        let label = locale.retry_all_btn();
                        resp.widget_info(move || WidgetInfo::labeled(Role::Button, enabled, label));
                        if resp.clicked() {
                            self.retry_failed_and_cancelled();
                        }
                    }

                    if let Some(dir) = &open_dir {
                        let open_btn = Button::new(
                            ICON_FOLDER_OPEN
                                .rich_text()
                                .size(ts.body)
                                .color(p.text_on_accent),
                        )
                        .fill(p.accent)
                        .stroke(Stroke::NONE)
                        .min_size(Vec2::splat(28.0));
                        let tip = format!("{} ({})", locale.open_folder_btn(), dir.display());
                        let resp = ui.add(open_btn).on_hover_text(tip);
                        let label = locale.open_folder_btn();
                        resp.widget_info(move || WidgetInfo::labeled(Role::Button, true, label));
                        if resp.clicked() {
                            open_folder_in_os(dir);
                        }
                    }
                });
            }
        });

        if let Some(notice) = self.drop_notice.clone() {
            ui.add_space(6.0);
            let mut dismiss = false;
            Frame::NONE
                .fill(p.warn_bg)
                .stroke(Stroke::new(1.0, p.warn_border))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(12, 6))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&notice).size(ts.caption).color(p.warn_text));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let dismiss_btn = Button::new(
                                ICON_CLOSE.rich_text().size(ts.label).color(p.warn_text),
                            )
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

        let footer_reserve = (ts.caption + 24.0).max(36.0);
        let table_height = (ui.available_height() - footer_reserve).max(160.0);
        let mut remove_index: Option<usize> = None;
        let mut retry_index: Option<usize> = None;
        let mut select_index: Option<usize> = None;
        let mut trigger_pick_images = false;

        let queue_frame = Frame::NONE
            .fill(if is_hovering_files {
                p.bg_drop_hover
            } else {
                p.bg_panel
            })
            .stroke(if is_hovering_files {
                Stroke::new(1.5, p.accent_text)
            } else {
                Stroke::new(1.0, p.border)
            })
            .corner_radius(CornerRadius::same(6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(table_height);

                if !self.rows.is_empty() {
                    if is_hovering_files {
                        Frame::NONE
                            .fill(p.bg_drop_hover)
                            .inner_margin(Margin::symmetric(16, 8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.centered_and_justified(|ui| {
                                    ui.label(
                                        RichText::new(locale.drop_banner())
                                            .size(ts.label)
                                            .strong()
                                            .color(p.accent_text),
                                    );
                                });
                            });
                        ui.separator();
                    }

                    Frame::NONE
                        .fill(p.bg_deep)
                        .inner_margin(Margin::symmetric(16, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let layout =
                                queue_columns(ui.available_width(), ui.spacing().item_spacing.x);
                            ui.horizontal(|ui| {
                                ui.allocate_ui_with_layout(
                                    Vec2::new(layout.file_w, header_h),
                                    Layout::left_to_right(Align::Center),
                                    |ui| {
                                        ui.label(
                                            RichText::new(locale.col_file())
                                                .size(ts.caption)
                                                .strong()
                                                .color(p.text_muted),
                                        );
                                    },
                                );
                                if layout.stacked {
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(layout.result_w, header_h),
                                        Layout::right_to_left(Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new(locale.col_size_result())
                                                    .size(ts.caption)
                                                    .strong()
                                                    .color(p.text_muted),
                                            );
                                        },
                                    );
                                } else {
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(layout.size_w, header_h),
                                        Layout::right_to_left(Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new(locale.col_size())
                                                    .size(ts.caption)
                                                    .strong()
                                                    .color(p.text_muted),
                                            );
                                        },
                                    );
                                    ui.add_space(12.0);
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(layout.result_w, header_h),
                                        Layout::right_to_left(Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new(locale.col_result())
                                                    .size(ts.caption)
                                                    .strong()
                                                    .color(p.text_muted),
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
                            .fill(p.accent_text)
                            .corner_radius(CornerRadius::ZERO),
                    );
                }

                if self.rows.is_empty() {
                    let content_h = 196.0;
                    let top_pad = ((table_height - content_h) * 0.5).max(24.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(ui.available_width(), table_height.max(content_h + 48.0)),
                        Layout::top_down(Align::Center),
                        |ui| {
                            ui.add_space(top_pad);
                            ui.label(ICON_IMAGE.rich_text().size(44.0).color(
                                if is_hovering_files {
                                    p.accent_text
                                } else {
                                    p.text_muted
                                },
                            ));
                            ui.add_space(8.0);
                            let title = if is_hovering_files {
                                locale.drop_banner()
                            } else {
                                locale.empty_title()
                            };
                            ui.label(RichText::new(title).size(ts.title).strong().color(
                                if is_hovering_files {
                                    p.accent_text
                                } else {
                                    p.text_primary
                                },
                            ));
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(locale.empty_subtitle())
                                    .size(ts.label)
                                    .color(p.text_secondary),
                            );
                            ui.add_space(16.0);
                            let empty_label = locale.add_images_long().trim_start_matches("+ ");
                            let empty_btn = Button::new((
                                ICON_ADD.rich_text().size(ts.label).color(p.text_on_accent),
                                RichText::new(empty_label)
                                    .size(ts.label)
                                    .strong()
                                    .color(p.text_on_accent),
                            ))
                            .fill(p.accent)
                            .stroke(Stroke::NONE)
                            .min_size(Vec2::new(180.0, 38.0));
                            if ui.add_enabled(!self.busy, empty_btn).clicked() {
                                trigger_pick_images = true;
                            }
                            ui.add_space(20.0);
                            ui.label(
                                RichText::new(locale.empty_hints().join("  ·  "))
                                    .size(ts.caption)
                                    .color(p.text_muted),
                            );
                        },
                    );
                } else {
                    let header_offset = if is_hovering_files {
                        header_h + 56.0
                    } else {
                        header_h + 22.0
                    };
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
                                    p.bg_row_selected
                                } else if was_hovered {
                                    p.bg_row_hover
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

                                            // Column 1: File + subtitle (clickable to select row)
                                            let file_col = ui.allocate_ui_with_layout(
                                                Vec2::new(layout.file_w, row_h),
                                                Layout::top_down(Align::LEFT),
                                                |ui| {
                                                    ui.add(
                                                        egui::Label::new(
                                                            RichText::new(&name)
                                                                .size(ts.body)
                                                                .strong()
                                                                .color(p.text_primary),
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
                                                        p.error
                                                    } else {
                                                        p.text_muted
                                                    };
                                                    ui.add(
                                                        egui::Label::new(
                                                            RichText::new(&subtitle)
                                                                .monospace()
                                                                .size(ts.caption)
                                                                .color(sub_color),
                                                        )
                                                        .truncate(),
                                                    )
                                                    .on_hover_text(subtitle);
                                                },
                                            );
                                            if file_col.response.interact(Sense::click()).clicked()
                                            {
                                                select_index = Some(idx);
                                            }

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
                                                    Vec2::new(layout.result_w, row_h),
                                                    Layout::top_down(Align::RIGHT),
                                                    |ui| {
                                                        ui.add(
                                                            egui::Label::new(
                                                                RichText::new(&size_text)
                                                                    .monospace()
                                                                    .size(ts.label)
                                                                    .color(p.text_primary),
                                                            )
                                                            .truncate(),
                                                        );
                                                        render_row_result(
                                                            ui,
                                                            &row.status,
                                                            locale,
                                                            p,
                                                            ts,
                                                        );
                                                    },
                                                );
                                            } else {
                                                ui.allocate_ui_with_layout(
                                                    Vec2::new(layout.size_w, row_h),
                                                    Layout::right_to_left(Align::Center),
                                                    |ui| {
                                                        ui.add(
                                                            egui::Label::new(
                                                                RichText::new(&size_text)
                                                                    .monospace()
                                                                    .size(ts.label)
                                                                    .color(p.text_primary),
                                                            )
                                                            .truncate(),
                                                        );
                                                    },
                                                );

                                                ui.add_space(12.0);
                                                ui.allocate_ui_with_layout(
                                                    Vec2::new(layout.result_w, row_h),
                                                    Layout::right_to_left(Align::Center),
                                                    |ui| {
                                                        render_row_result(
                                                            ui,
                                                            &row.status,
                                                            locale,
                                                            p,
                                                            ts,
                                                        );
                                                    },
                                                );
                                            }

                                            // Column 4: Row actions (Retry + Remove)
                                            ui.allocate_ui_with_layout(
                                                Vec2::new(layout.actions_w, row_h),
                                                Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    let can_remove = !busy
                                                        || !matches!(
                                                            row.status,
                                                            FileStatus::Processing
                                                        );
                                                    let rm_color = if can_remove {
                                                        p.text_primary
                                                    } else {
                                                        p.disabled_icon
                                                    };
                                                    let rm_btn = Button::new(
                                                        ICON_CLOSE
                                                            .rich_text()
                                                            .size(ts.body)
                                                            .color(rm_color),
                                                    )
                                                    .fill(if can_remove {
                                                        p.bg_button
                                                    } else {
                                                        Color32::TRANSPARENT
                                                    })
                                                    .stroke(if can_remove {
                                                        Stroke::new(1.0, p.border)
                                                    } else {
                                                        Stroke::NONE
                                                    })
                                                    .min_size(Vec2::splat(28.0));
                                                    let rm_label = locale.remove_item_label(&name);
                                                    let rm_tip = if can_remove {
                                                        rm_label.clone()
                                                    } else {
                                                        locale.wait_completion_tip().to_owned()
                                                    };
                                                    let rm_resp = ui
                                                        .add_enabled(can_remove, rm_btn)
                                                        .on_hover_text(&rm_tip)
                                                        .on_disabled_hover_text(rm_tip);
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
                                                            ICON_REFRESH
                                                                .rich_text()
                                                                .size(ts.body)
                                                                .color(p.accent_text),
                                                        )
                                                        .fill(p.bg_button)
                                                        .stroke(Stroke::new(1.0, p.border))
                                                        .min_size(Vec2::splat(28.0));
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
                                ui.data_mut(|data| {
                                    data.insert_temp(hover_id, row_resp.response.hovered());
                                });
                            }
                        });
                }
            });

        if self.rows.is_empty() {
            let dash_rect = queue_frame.response.rect.shrink(14.0);
            let dash_stroke = Stroke::new(
                1.2,
                if is_hovering_files {
                    p.accent_text
                } else {
                    p.border
                },
            );
            let painter = ui.painter();
            let corners = [
                dash_rect.left_top(),
                dash_rect.right_top(),
                dash_rect.right_bottom(),
                dash_rect.left_bottom(),
            ];
            for i in 0..4 {
                painter.add(egui::Shape::dashed_line(
                    &[corners[i], corners[(i + 1) % 4]],
                    dash_stroke,
                    8.0,
                    6.0,
                ));
            }
        }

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
                        .size(ts.caption)
                        .color(p.text_muted),
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.busy && self.batch_total > 0 {
                    ui.label(
                        RichText::new(
                            locale.processing_status(self.batch_completed, self.batch_total),
                        )
                        .monospace()
                        .size(ts.caption)
                        .color(p.accent_text),
                    );
                } else if let Some((count, before, after)) = self.completed_totals() {
                    ui.label(
                        RichText::new(locale.batch_summary(count, before, after))
                            .monospace()
                            .size(ts.caption)
                            .strong()
                            .color(p.success),
                    );
                }
            });
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.ensure_icons(&ctx);
        self.ensure_theme(&ctx);
        self.ensure_sidebar_icon(&ctx);
        self.poll_worker(&ctx);
        self.handle_dropped_files(&ctx);
        self.handle_shortcuts(&ctx);

        let p = self.palette();
        let window_w = ctx.content_rect().width();
        let compact = window_w < 920.0;
        let sidebar_w = if compact { 272.0 } else { 316.0 };
        let sidebar_pad = if compact { 16 } else { 20 };
        let central_pad = if compact { 16 } else { 24 };

        egui::Panel::left("control-rail")
            .exact_size(sidebar_w)
            .resizable(false)
            .frame(
                Frame::NONE
                    .fill(p.bg_panel)
                    .stroke(Stroke::new(1.0, p.border))
                    .inner_margin(Margin::same(sidebar_pad)),
            )
            .show(ui, |ui| {
                self.render_sidebar(ui, compact);
            });

        egui::CentralPanel::default()
            .frame(
                Frame::NONE
                    .fill(p.bg_main)
                    .inner_margin(Margin::same(central_pad)),
            )
            .show(ui, |ui| {
                self.render_queue(ui);
            });

        self.render_settings_modal(&ctx);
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
    let actions_w = 64.0;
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

fn render_row_result(
    ui: &mut egui::Ui,
    status: &FileStatus,
    locale: Locale,
    p: ThemePalette,
    ts: TypeScale,
) {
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
                            .size(ts.caption)
                            .color(p.success),
                    )
                    .truncate(),
                );
            } else {
                ui.label(
                    RichText::new(locale.status_no_reduction())
                        .size(ts.caption)
                        .color(p.text_secondary),
                );
            }
        }
        FileStatus::Pending => {
            ui.label(
                RichText::new(locale.status_queued())
                    .size(ts.caption)
                    .color(p.accent_text),
            );
        }
        FileStatus::Processing => {
            ui.label(
                RichText::new(locale.status_processing())
                    .size(ts.caption)
                    .color(p.accent_text),
            );
        }
        FileStatus::Cancelled => {
            ui.label(
                RichText::new(locale.status_cancelled())
                    .size(ts.caption)
                    .color(p.text_secondary),
            );
        }
        FileStatus::Failed(_) => {
            ui.label(
                RichText::new(locale.status_failed())
                    .size(ts.caption)
                    .color(p.error),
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
    let Ok(canonical) = fs::canonicalize(dir) else {
        return;
    };
    if !canonical.is_dir() {
        return;
    }
    #[cfg(target_os = "windows")]
    let _ = Command::new("explorer").arg(&canonical).spawn();
    #[cfg(target_os = "macos")]
    let _ = Command::new("open").arg(&canonical).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = Command::new("xdg-open").arg(&canonical).spawn();
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use guainumbit::compression::CompressionResult;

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
