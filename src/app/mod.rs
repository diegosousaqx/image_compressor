mod modals;
mod queue;
mod sidebar;
mod theme;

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
    time::{Duration, Instant},
};

use eframe::egui::{
    self, ColorImage, CornerRadius, Frame, Margin, Stroke, TextureHandle, TextureOptions, Visuals,
};
use guainumbit::compression::{CompressionProfile, CompressionResult, compress_file_with_profile};

use crate::settings::{AppSettings, ThemeMode};

use self::theme::ThemePalette;

const SIDEBAR_ICON_PNG: &[u8] = include_bytes!("../../assets/app_icon_128.png");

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
        let batch_id = crate::diagnostics::new_batch_id();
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
                let batch_start = Instant::now();
                crate::diagnostics::log_event(
                    "batch_started",
                    &[
                        ("batch_id", batch_id.clone()),
                        ("count", batch_len.to_string()),
                        (
                            "profile",
                            crate::diagnostics::profile_name(profile).to_owned(),
                        ),
                        ("quality", quality.to_string()),
                    ],
                );
                let mut succeeded = 0usize;
                let mut failed = 0usize;
                let mut cancelled = 0usize;

                for path in files {
                    if worker_cancel.load(Ordering::Relaxed) {
                        cancelled += 1;
                        let _ = sender.send(WorkerMessage::Cancelled(path));
                        context.request_repaint();
                        continue;
                    }
                    let _ = sender.send(WorkerMessage::Started(path.clone()));
                    context.request_repaint();

                    let item_start = Instant::now();
                    let fmt_label = crate::diagnostics::format_name(&path);
                    let dir = resolve_output_dir(&path, custom_output_dir.as_deref());
                    let result = match fs::create_dir_all(&dir) {
                        Ok(()) => match compress_file_with_profile(&path, &dir, quality, profile) {
                            Ok(res) => {
                                succeeded += 1;
                                crate::diagnostics::log_event(
                                    "file_compressed",
                                    &[
                                        ("batch_id", batch_id.clone()),
                                        ("format", fmt_label.to_owned()),
                                        (
                                            "duration_ms",
                                            item_start.elapsed().as_millis().to_string(),
                                        ),
                                        ("input_bytes", res.input_bytes.to_string()),
                                        ("output_bytes", res.output_bytes.to_string()),
                                    ],
                                );
                                Ok(res)
                            }
                            Err(error) => {
                                failed += 1;
                                crate::diagnostics::log_event(
                                    "file_failed",
                                    &[
                                        ("batch_id", batch_id.clone()),
                                        ("format", fmt_label.to_owned()),
                                        (
                                            "duration_ms",
                                            item_start.elapsed().as_millis().to_string(),
                                        ),
                                        (
                                            "error_kind",
                                            crate::diagnostics::error_kind(&error).to_owned(),
                                        ),
                                    ],
                                );
                                Err(locale.friendly_compression_error(&error))
                            }
                        },
                        Err(err) => {
                            failed += 1;
                            crate::diagnostics::log_event(
                                "file_failed",
                                &[
                                    ("batch_id", batch_id.clone()),
                                    ("format", fmt_label.to_owned()),
                                    ("error_kind", format!("create_dir_{:?}", err.kind())),
                                ],
                            );
                            Err(locale.create_dir_error(&dir))
                        }
                    };
                    let _ = sender.send(WorkerMessage::Item(path, result));
                    context.request_repaint();
                }

                crate::diagnostics::log_event(
                    "batch_finished",
                    &[
                        ("batch_id", batch_id),
                        ("succeeded", succeeded.to_string()),
                        ("failed", failed.to_string()),
                        ("cancelled", cancelled.to_string()),
                        ("duration_ms", batch_start.elapsed().as_millis().to_string()),
                    ],
                );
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

    use crate::i18n::Locale;

    use super::{queue::queue_columns, *};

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
