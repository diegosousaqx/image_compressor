use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
    time::Duration,
};

use image_compressor::compression::{
    CompressionProfile, CompressionResult, compress_file_with_profile,
};

enum FileStatus {
    Pending,
    Processing,
    Done(CompressionResult),
    Cancelled,
    Failed(String),
}

struct QueueItem {
    path: PathBuf,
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
        }
    }
}

impl App {
    fn add_files(&mut self, files: Vec<PathBuf>) {
        for path in files {
            if !self.rows.iter().any(|row| row.path == path) {
                self.rows.push(QueueItem {
                    path,
                    status: FileStatus::Pending,
                });
            }
        }
    }

    fn start_compression(&mut self, context: eframe::egui::Context) {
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

    fn poll_worker(&mut self, context: &eframe::egui::Context) {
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
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut eframe::egui::Ui, _frame: &mut eframe::Frame) {
        self.poll_worker(ui.ctx());

        ui.heading("Compressor de imagens");
        ui.label("PNG · JPG · WebP");
        ui.separator();

        ui.horizontal(|ui| {
            if ui
                .add_enabled(!self.busy, eframe::egui::Button::new("Adicionar imagens"))
                .clicked()
                && let Some(files) = rfd::FileDialog::new()
                    .add_filter("Imagens", &["png", "jpg", "jpeg", "webp"])
                    .pick_files()
            {
                self.add_files(files);
            }

            if ui
                .add_enabled(!self.busy, eframe::egui::Button::new("Pasta de saída"))
                .clicked()
                && let Some(directory) = rfd::FileDialog::new().pick_folder()
            {
                self.output_directory = Some(directory);
            }
        });

        if let Some(directory) = &self.output_directory {
            ui.label(format!("Destino: {}", directory.display()));
        } else {
            ui.label("Escolha uma pasta de destino.");
        }

        ui.add_enabled(
            !self.busy,
            eframe::egui::Slider::new(&mut self.quality, 1..=100).text("Qualidade"),
        );

        ui.horizontal(|ui| {
            ui.label("Perfil:");
            ui.add_enabled_ui(!self.busy, |ui| {
                ui.selectable_value(&mut self.profile, CompressionProfile::Fast, "Rápido");
                ui.selectable_value(
                    &mut self.profile,
                    CompressionProfile::Balanced,
                    "Equilibrado",
                );
                ui.selectable_value(&mut self.profile, CompressionProfile::Max, "Máximo");
            });
        });

        let can_start = !self.busy
            && self.output_directory.is_some()
            && self
                .rows
                .iter()
                .any(|row| matches!(row.status, FileStatus::Pending));
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    can_start && !self.metadata_notice_pending,
                    eframe::egui::Button::new("Comprimir"),
                )
                .clicked()
            {
                if self.metadata_notice_seen {
                    self.start_compression(ui.ctx().clone());
                } else {
                    self.metadata_notice_pending = true;
                }
            }

            if self.busy
                && ui.button("Cancelar").clicked()
                && let Some(flag) = &self.cancel_flag
            {
                flag.store(true, Ordering::Relaxed);
            }
        });

        if self.metadata_notice_pending {
            let mut continue_compression = false;
            let mut cancel = false;
            ui.group(|ui| {
                ui.label("Metadados como EXIF podem não ser preservados nos arquivos comprimidos.");
                ui.horizontal(|ui| {
                    if ui.button("Cancelar").clicked() {
                        cancel = true;
                    }
                    if ui.button("Entendi, continuar").clicked() {
                        continue_compression = true;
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

        if self.busy {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Comprimindo imagens…");
            });
        }
        if let Some(error) = &self.worker_error {
            ui.colored_label(eframe::egui::Color32::DARK_RED, error);
        }

        ui.separator();
        if self.rows.is_empty() {
            ui.label("Nenhuma imagem selecionada.");
        } else {
            eframe::egui::ScrollArea::vertical().show(ui, |ui| {
                for row in &self.rows {
                    ui.group(|ui| {
                        let name = row
                            .path
                            .file_name()
                            .unwrap_or(row.path.as_os_str())
                            .to_string_lossy();
                        ui.label(name);
                        match &row.status {
                            FileStatus::Pending => {
                                ui.label("Na fila");
                            }
                            FileStatus::Processing => {
                                ui.label("Processando");
                            }
                            FileStatus::Done(result) => {
                                ui.label(format!(
                                    "{} → {}",
                                    format_bytes(result.input_bytes),
                                    format_bytes(result.output_bytes)
                                ));
                                if let Ok(saved) = u64::try_from(result.saved_bytes())
                                    && saved > 0
                                {
                                    ui.label(format!("Economia: {}", format_bytes(saved)));
                                } else {
                                    ui.label("Sem redução; original copiado.");
                                }
                                ui.small(format!("Saída: {}", result.output_path.display()));
                            }
                            FileStatus::Cancelled => {
                                ui.label("Cancelado");
                            }
                            FileStatus::Failed(error) => {
                                ui.colored_label(
                                    eframe::egui::Color32::DARK_RED,
                                    format!("Erro: {error}"),
                                );
                            }
                        }
                    });
                }
            });
        }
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
                    status: FileStatus::Processing,
                },
                QueueItem {
                    path: failure_path.clone(),
                    status: FileStatus::Processing,
                },
                QueueItem {
                    path: cancelled_path.clone(),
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
