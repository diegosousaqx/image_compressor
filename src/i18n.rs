use guainumbit::compression::{CompressionError, CompressionProfile};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Locale {
    #[default]
    PtBr,
    En,
}

impl Locale {
    pub fn app_title(self) -> &'static str {
        match self {
            Self::PtBr => "Guainumbit",
            Self::En => "Guainumbit",
        }
    }

    pub fn offline_reassurance(self) -> &'static str {
        match self {
            Self::PtBr => "100% offline · originais preservados",
            Self::En => "100% offline · originals untouched",
        }
    }

    pub fn section_files(self) -> &'static str {
        match self {
            Self::PtBr => "ARQUIVOS",
            Self::En => "FILES",
        }
    }

    pub fn add_images_short(self) -> &'static str {
        match self {
            Self::PtBr => "+ Imagens",
            Self::En => "+ Images",
        }
    }

    pub fn add_images_long(self) -> &'static str {
        match self {
            Self::PtBr => "+ Adicionar imagens",
            Self::En => "+ Add images",
        }
    }

    pub fn add_images_tip(self) -> &'static str {
        match self {
            Self::PtBr => "Adicionar imagens (Ctrl+O)",
            Self::En => "Add images (Ctrl+O)",
        }
    }

    pub fn output_btn(self) -> &'static str {
        match self {
            Self::PtBr => "Saída",
            Self::En => "Output",
        }
    }

    pub fn output_tip(self) -> &'static str {
        match self {
            Self::PtBr => "Escolher pasta de saída (Ctrl+Shift+O)",
            Self::En => "Choose output folder (Ctrl+Shift+O)",
        }
    }

    pub fn destination_label(self) -> &'static str {
        match self {
            Self::PtBr => "Destino",
            Self::En => "Destination",
        }
    }

    pub fn use_default_btn(self) -> &'static str {
        match self {
            Self::PtBr => "Usar padrão",
            Self::En => "Use default",
        }
    }

    pub fn use_default_tip(self) -> &'static str {
        match self {
            Self::PtBr => "Voltar ao destino automático (subpasta /compressed)",
            Self::En => "Reset to automatic destination (/compressed subfolder)",
        }
    }

    pub fn auto_destination(self) -> &'static str {
        match self {
            Self::PtBr => "Automático (/compressed)",
            Self::En => "Automatic (/compressed)",
        }
    }

    pub fn auto_destination_tip(self) -> &'static str {
        match self {
            Self::PtBr => {
                "Salva em uma subpasta 'compressed' ao lado de cada imagem original.\nClique para escolher uma pasta fixa (Ctrl+Shift+O)."
            }
            Self::En => {
                "Saves into a 'compressed' subfolder next to each original image.\nClick to pick a fixed folder (Ctrl+Shift+O)."
            }
        }
    }

    pub fn click_change_destination(self) -> &'static str {
        match self {
            Self::PtBr => "Clique para alterar a pasta de destino (Ctrl+Shift+O).",
            Self::En => "Click to change the destination folder (Ctrl+Shift+O).",
        }
    }

    pub fn section_settings(self) -> &'static str {
        match self {
            Self::PtBr => "CONFIGURAÇÕES",
            Self::En => "SETTINGS",
        }
    }

    pub fn quality_label(self) -> &'static str {
        match self {
            Self::PtBr => "Qualidade",
            Self::En => "Quality",
        }
    }

    pub fn quality_hint(self, quality: u8) -> &'static str {
        match (self, quality) {
            (Self::PtBr, 100) => "PNG sem perdas · máxima fidelidade em JPEG/WebP",
            (Self::PtBr, 85..=99) => "Alta fidelidade visual · redução moderada",
            (Self::PtBr, 70..=84) => "Equilíbrio recomendado entre tamanho e qualidade",
            (Self::PtBr, _) => "Maior redução de tamanho · pode haver perda visível",
            (Self::En, 100) => "Lossless for PNG · highest fidelity for JPEG/WebP",
            (Self::En, 85..=99) => "High visual fidelity · moderate reduction",
            (Self::En, 70..=84) => "Recommended balance of size and quality",
            (Self::En, _) => "Smallest files · visible compression artifacts likely",
        }
    }

    pub fn profile_heading(self) -> &'static str {
        match self {
            Self::PtBr => "Perfil",
            Self::En => "Profile",
        }
    }

    pub fn profile_label(self, profile: CompressionProfile) -> &'static str {
        match (self, profile) {
            (Self::PtBr, CompressionProfile::Fast) => "Rápido",
            (Self::PtBr, CompressionProfile::Balanced) => "Equilibrado",
            (Self::PtBr, CompressionProfile::Max) => "Máximo",
            (Self::En, CompressionProfile::Fast) => "Fast",
            (Self::En, CompressionProfile::Balanced) => "Balanced",
            (Self::En, CompressionProfile::Max) => "Maximum",
        }
    }

    pub fn profile_hint(self, profile: CompressionProfile) -> &'static str {
        match (self, profile) {
            (Self::PtBr, CompressionProfile::Fast) => "Mais rápido · ideal para lotes grandes",
            (Self::PtBr, CompressionProfile::Balanced) => "Equilíbrio entre velocidade e redução",
            (Self::PtBr, CompressionProfile::Max) => {
                "Busca perceptual (DSSIM) · menor arquivo, mais lento"
            }
            (Self::En, CompressionProfile::Fast) => "Fastest · ideal for large batches",
            (Self::En, CompressionProfile::Balanced) => "Balanced speed and file size",
            (Self::En, CompressionProfile::Max) => {
                "Perceptual search (DSSIM) · smallest file, slower"
            }
        }
    }

    pub fn compress_cta(self, queued: usize) -> String {
        match (self, queued) {
            (Self::PtBr, 0) => "Comprimir".to_owned(),
            (Self::PtBr, n) => format!("Comprimir {n} na fila"),
            (Self::En, 0) => "Compress".to_owned(),
            (Self::En, n) => format!("Compress {n} queued"),
        }
    }

    pub fn compress_tip(self, queued: usize, notice_pending: bool) -> &'static str {
        match self {
            Self::PtBr => {
                if queued == 0 {
                    "Adicione imagens para começar (Ctrl+O)"
                } else if notice_pending {
                    "Confirme o aviso de metadados para continuar"
                } else {
                    "Iniciar compressão (Ctrl+Enter)"
                }
            }
            Self::En => {
                if queued == 0 {
                    "Add images to get started (Ctrl+O)"
                } else if notice_pending {
                    "Confirm the metadata notice to continue"
                } else {
                    "Start compression (Ctrl+Enter)"
                }
            }
        }
    }

    pub fn cancel_btn(self) -> &'static str {
        match self {
            Self::PtBr => "Cancelar",
            Self::En => "Cancel",
        }
    }

    pub fn cancelling_btn(self) -> &'static str {
        match self {
            Self::PtBr => "Cancelando…",
            Self::En => "Cancelling…",
        }
    }

    pub fn cancel_tip(self) -> &'static str {
        match self {
            Self::PtBr => "Cancelar compressão (Esc)",
            Self::En => "Cancel compression (Esc)",
        }
    }

    pub fn metadata_title(self) -> &'static str {
        match self {
            Self::PtBr => "Aviso de metadados",
            Self::En => "Metadata notice",
        }
    }

    pub fn metadata_body(self) -> &'static str {
        match self {
            Self::PtBr => {
                "Metadados como EXIF podem não ser preservados nos arquivos comprimidos. Os arquivos originais nunca são alterados."
            }
            Self::En => {
                "Metadata such as EXIF may not be preserved in compressed files. Your original files are never modified."
            }
        }
    }

    pub fn metadata_confirm(self) -> &'static str {
        match self {
            Self::PtBr => "Entendi, continuar",
            Self::En => "Got it, continue",
        }
    }

    pub fn queue_heading(self) -> &'static str {
        match self {
            Self::PtBr => "Fila",
            Self::En => "Queue",
        }
    }

    pub fn queue_summary(self, total: usize, queued: usize) -> String {
        match self {
            Self::PtBr => {
                let word = if total == 1 { "arquivo" } else { "arquivos" };
                format!("{total} {word} · {queued} na fila")
            }
            Self::En => {
                let word = if total == 1 { "file" } else { "files" };
                format!("{total} {word} · {queued} queued")
            }
        }
    }

    pub fn total_saved_summary(self, bytes: u64) -> String {
        let formatted = self.format_bytes(bytes);
        match self {
            Self::PtBr => format!("· Economia total: {formatted}"),
            Self::En => format!("· Total saved: {formatted}"),
        }
    }

    pub fn open_folder_btn(self) -> &'static str {
        match self {
            Self::PtBr => "Abrir pasta",
            Self::En => "Open folder",
        }
    }

    pub fn retry_all_btn(self) -> &'static str {
        match self {
            Self::PtBr => "Reenfileirar",
            Self::En => "Retry failed",
        }
    }

    pub fn retry_all_tip(self) -> &'static str {
        match self {
            Self::PtBr => "Recolocar itens com falha ou cancelados na fila",
            Self::En => "Requeue failed or cancelled items",
        }
    }

    pub fn clear_completed_btn(self) -> &'static str {
        match self {
            Self::PtBr => "Limpar concluídos",
            Self::En => "Clear completed",
        }
    }

    pub fn clear_all_btn(self) -> &'static str {
        match self {
            Self::PtBr => "Limpar fila",
            Self::En => "Clear all",
        }
    }

    pub fn col_file(self) -> &'static str {
        match self {
            Self::PtBr => "Arquivo",
            Self::En => "File",
        }
    }

    pub fn col_size(self) -> &'static str {
        match self {
            Self::PtBr => "Tamanho",
            Self::En => "Size",
        }
    }

    pub fn col_result(self) -> &'static str {
        match self {
            Self::PtBr => "Resultado",
            Self::En => "Result",
        }
    }

    pub fn col_size_result(self) -> &'static str {
        match self {
            Self::PtBr => "Tamanho / Resultado",
            Self::En => "Size / Result",
        }
    }

    pub fn drop_banner(self) -> &'static str {
        match self {
            Self::PtBr => "Solte os arquivos para adicionar à fila",
            Self::En => "Drop files to add them to the queue",
        }
    }

    pub fn empty_title(self) -> &'static str {
        match self {
            Self::PtBr => "Nenhuma imagem na fila",
            Self::En => "No images in queue",
        }
    }

    pub fn empty_subtitle(self) -> &'static str {
        match self {
            Self::PtBr => "Arraste arquivos PNG, JPG ou WebP para cá ou selecione do computador.",
            Self::En => "Drop PNG, JPG, or WebP files here or select them from your computer.",
        }
    }

    pub fn row_ready_subtitle(self, profile: CompressionProfile, quality: u8) -> String {
        let p = self.profile_label(profile);
        match self {
            Self::PtBr => format!("Pronto · {p} · Qualidade {quality}"),
            Self::En => format!("Ready · {p} · Quality {quality}"),
        }
    }

    pub fn row_compressing(self) -> &'static str {
        match self {
            Self::PtBr => "Comprimindo…",
            Self::En => "Compressing…",
        }
    }

    pub fn status_saved(self, saved: u64, pct: f64) -> String {
        let size = self.format_bytes(saved);
        let pct_str = match self {
            Self::PtBr => format!("-{pct:.1}%").replace('.', ","),
            Self::En => format!("-{pct:.1}%"),
        };
        match self {
            Self::PtBr => format!("Economia: {size} ({pct_str})"),
            Self::En => format!("Saved {size} ({pct_str})"),
        }
    }

    pub fn status_no_reduction(self) -> &'static str {
        match self {
            Self::PtBr => "Sem redução; copiado",
            Self::En => "No reduction; copied",
        }
    }

    pub fn status_queued(self) -> &'static str {
        match self {
            Self::PtBr => "Na fila",
            Self::En => "In queue",
        }
    }

    pub fn status_processing(self) -> &'static str {
        match self {
            Self::PtBr => "Processando",
            Self::En => "Processing",
        }
    }

    pub fn status_cancelled(self) -> &'static str {
        match self {
            Self::PtBr => "Cancelado",
            Self::En => "Cancelled",
        }
    }

    pub fn status_failed(self) -> &'static str {
        match self {
            Self::PtBr => "Falha",
            Self::En => "Failed",
        }
    }

    pub fn remove_item_label(self, name: &str) -> String {
        match self {
            Self::PtBr => format!("Remover {name} da fila"),
            Self::En => format!("Remove {name} from queue"),
        }
    }

    pub fn retry_item_label(self, name: &str) -> String {
        match self {
            Self::PtBr => format!("Tentar novamente {name}"),
            Self::En => format!("Retry {name}"),
        }
    }

    pub fn wait_completion_tip(self) -> &'static str {
        match self {
            Self::PtBr => "Aguarde a conclusão",
            Self::En => "Wait for completion",
        }
    }

    pub fn footer_drop_hint(self) -> &'static str {
        match self {
            Self::PtBr => "Arraste arquivos PNG, JPG ou WebP para a fila para adicioná-los.",
            Self::En => "Drop PNG, JPG, or WebP files into the queue to add them.",
        }
    }

    pub fn skipped_files_notice(self, count: usize) -> String {
        match self {
            Self::PtBr => {
                if count == 1 {
                    "1 item ignorado (apenas arquivos PNG, JPG e WebP são suportados).".to_owned()
                } else {
                    format!(
                        "{count} itens ignorados (apenas arquivos PNG, JPG e WebP são suportados)."
                    )
                }
            }
            Self::En => {
                if count == 1 {
                    "1 item skipped (only PNG, JPG, and WebP files are supported).".to_owned()
                } else {
                    format!("{count} items skipped (only PNG, JPG, and WebP files are supported).")
                }
            }
        }
    }

    pub fn drop_while_busy_notice(self) -> &'static str {
        match self {
            Self::PtBr => "Aguarde o lote atual terminar para adicionar novos arquivos.",
            Self::En => "Wait for the current batch to finish before adding more files.",
        }
    }

    pub fn dismiss_tip(self) -> &'static str {
        match self {
            Self::PtBr => "Fechar aviso",
            Self::En => "Dismiss notice",
        }
    }

    pub fn settings_btn(self) -> &'static str {
        match self {
            Self::PtBr => "Configurações",
            Self::En => "Settings",
        }
    }

    pub fn settings_tip(self) -> &'static str {
        match self {
            Self::PtBr => "Abrir configurações (Ctrl+,)",
            Self::En => "Open settings (Ctrl+,)",
        }
    }

    pub fn language_label(self) -> &'static str {
        match self {
            Self::PtBr => "Idioma",
            Self::En => "Language",
        }
    }

    pub fn theme_label(self) -> &'static str {
        match self {
            Self::PtBr => "Tema",
            Self::En => "Theme",
        }
    }

    pub fn theme_dark(self) -> &'static str {
        match self {
            Self::PtBr => "Escuro",
            Self::En => "Dark",
        }
    }

    pub fn theme_light(self) -> &'static str {
        match self {
            Self::PtBr => "Claro",
            Self::En => "Light",
        }
    }

    pub fn font_size_label(self) -> &'static str {
        match self {
            Self::PtBr => "Tamanho da fonte",
            Self::En => "Font size",
        }
    }

    pub fn reset_font_btn(self) -> &'static str {
        match self {
            Self::PtBr => "Padrão (14 px)",
            Self::En => "Default (14 px)",
        }
    }

    pub fn close_btn(self) -> &'static str {
        match self {
            Self::PtBr => "Fechar",
            Self::En => "Close",
        }
    }

    pub fn worker_disconnected_error(self) -> &'static str {
        match self {
            Self::PtBr => "O processamento foi interrompido inesperadamente. Tente novamente.",
            Self::En => "Processing stopped unexpectedly. Please try again.",
        }
    }

    pub fn worker_spawn_error(self, detail: &str) -> String {
        match self {
            Self::PtBr => format!("Não foi possível iniciar o processamento: {detail}"),
            Self::En => format!("Could not start compression worker: {detail}"),
        }
    }

    pub fn create_dir_error(self, dir: &std::path::Path) -> String {
        match self {
            Self::PtBr => format!(
                "Não foi possível criar a pasta de saída {}. Escolha outra pasta.",
                dir.display()
            ),
            Self::En => format!(
                "Could not create output folder {}. Choose another folder.",
                dir.display()
            ),
        }
    }

    pub fn friendly_compression_error(self, error: &CompressionError) -> String {
        match (self, error) {
            (Self::PtBr, CompressionError::UnsupportedFormat(_)) => {
                "Formato não suportado. Use PNG, JPG ou WebP.".to_owned()
            }
            (Self::En, CompressionError::UnsupportedFormat(_)) => {
                "Unsupported format. Use PNG, JPG, or WebP.".to_owned()
            }
            (Self::PtBr, CompressionError::FormatMismatch { expected, .. }) => {
                format!("O conteúdo do arquivo não corresponde à extensão {expected}.")
            }
            (Self::En, CompressionError::FormatMismatch { expected, .. }) => {
                format!("File contents do not match the expected {expected} format.")
            }
            (Self::PtBr, CompressionError::FileTooLarge { .. }) => {
                "Arquivo muito grande (limite máximo: 100 MB).".to_owned()
            }
            (Self::En, CompressionError::FileTooLarge { .. }) => {
                "File is too large (maximum limit: 100 MB).".to_owned()
            }
            (Self::PtBr, CompressionError::ImageTooLarge { max_dimension, .. }) => {
                format!("Imagem excede o limite seguro de {max_dimension}×{max_dimension} px.")
            }
            (Self::En, CompressionError::ImageTooLarge { max_dimension, .. }) => {
                format!("Image exceeds the safe limit of {max_dimension}×{max_dimension} px.")
            }
            (Self::PtBr, CompressionError::Io(io_err))
                if io_err.kind() == std::io::ErrorKind::NotFound =>
            {
                "Arquivo não encontrado. Verifique se ele foi movido ou removido.".to_owned()
            }
            (Self::En, CompressionError::Io(io_err))
                if io_err.kind() == std::io::ErrorKind::NotFound =>
            {
                "File not found. Check if it was moved or deleted.".to_owned()
            }
            (Self::PtBr, CompressionError::Io(io_err))
                if io_err.kind() == std::io::ErrorKind::PermissionDenied =>
            {
                "Sem permissão para ler o arquivo ou gravar na pasta de saída.".to_owned()
            }
            (Self::En, CompressionError::Io(io_err))
                if io_err.kind() == std::io::ErrorKind::PermissionDenied =>
            {
                "Permission denied reading the file or writing to the output folder.".to_owned()
            }
            (Self::PtBr, CompressionError::Image(_) | CompressionError::Png(_)) => {
                "Imagem inválida ou corrompida; não foi possível comprimir.".to_owned()
            }
            (Self::En, CompressionError::Image(_) | CompressionError::Png(_)) => {
                "Invalid or corrupted image; could not compress.".to_owned()
            }
            (Self::PtBr, _) => error.to_string(),
            (Self::En, CompressionError::InvalidQuality(q)) => {
                format!("Invalid quality ({q}). Use a value from 1 to 100.")
            }
            (Self::En, CompressionError::TooManyNameCollisions) => {
                "Could not find an available output filename.".to_owned()
            }
            (Self::En, _) => format!("Compression failed: {error}"),
        }
    }

    pub fn format_bytes(self, bytes: u64) -> String {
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
            let formatted = format!("{rounded:.1} {}", UNITS[unit]);
            match self {
                Self::PtBr => formatted.replace('.', ","),
                Self::En => formatted,
            }
        }
    }

    pub fn empty_hints(self) -> [&'static str; 3] {
        match self {
            Self::PtBr => [
                "PNG · JPG · WebP",
                "Arraste arquivos ou pastas",
                "Originais preservados",
            ],
            Self::En => [
                "PNG · JPG · WebP",
                "Drop files or folders",
                "Originals untouched",
            ],
        }
    }

    pub fn quality_low_label(self) -> &'static str {
        match self {
            Self::PtBr => "1 · Menor",
            Self::En => "1 · Smaller",
        }
    }

    pub fn quality_high_label(self) -> &'static str {
        match self {
            Self::PtBr => "Melhor · 100",
            Self::En => "Best · 100",
        }
    }

    pub fn processing_status(self, completed: usize, total: usize) -> String {
        match self {
            Self::PtBr => format!("Comprimindo {completed} de {total}..."),
            Self::En => format!("Compressing {completed} of {total}..."),
        }
    }

    pub fn batch_summary(self, count: usize, before: u64, after: u64) -> String {
        let pct = if before > 0 {
            ((before.saturating_sub(after)) as f64 / before as f64 * 100.0).round() as u64
        } else {
            0
        };
        let before_str = self.format_bytes(before);
        let after_str = self.format_bytes(after);
        match self {
            Self::PtBr => {
                let noun = if count == 1 { "imagem" } else { "imagens" };
                format!("{count} {noun} · {before_str} → {after_str} · você economizou {pct}%")
            }
            Self::En => {
                let noun = if count == 1 { "image" } else { "images" };
                format!("{count} {noun} · {before_str} → {after_str} · you saved {pct}%")
            }
        }
    }

    pub fn open_logs_btn(self) -> &'static str {
        match self {
            Self::PtBr => "Abrir pasta de logs",
            Self::En => "Open logs folder",
        }
    }

    pub fn open_logs_tip(self) -> &'static str {
        match self {
            Self::PtBr => "Abre a pasta local de logs (100% offline, sem nomes de arquivos)",
            Self::En => "Opens the local logs folder (100% offline, no filenames logged)",
        }
    }
}
