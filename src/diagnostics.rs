use std::{
    env,
    fs::{self, OpenOptions},
    io::Write,
    panic,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use guainumbit::compression::{CompressionError, CompressionProfile};

const MAX_LOG_BYTES: u64 = 1_048_576;
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

static NEXT_BATCH_SEQ: AtomicU64 = AtomicU64::new(1);

pub fn logs_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    let base = env::var_os("APPDATA").map(PathBuf::from)?;

    #[cfg(target_os = "macos")]
    let base = env::var_os("HOME")
        .map(PathBuf::from)?
        .join("Library")
        .join("Application Support");

    #[cfg(all(unix, not(target_os = "macos")))]
    let base = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;

    Some(base.join("guainumbit").join("logs"))
}

pub fn ensure_logs_dir() -> Option<PathBuf> {
    let dir = logs_dir()?;
    fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

pub fn install_panic_hook() {
    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        if let Some(dir) = ensure_logs_dir() {
            let path = dir.join("crash.log");
            let ts = unix_timestamp_secs();
            let location = info
                .location()
                .map(|loc| format!("{}:{}", loc.file(), loc.line()))
                .unwrap_or_else(|| "unknown".to_owned());
            let payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
                (*s).to_owned()
            } else if let Some(s) = info.payload().downcast_ref::<String>() {
                s.clone()
            } else {
                "non-string panic payload".to_owned()
            };
            let truncated: String = payload.chars().take(512).collect();
            let report = format!(
                "timestamp={ts}\nversion={APP_VERSION}\nos={}\narch={}\nlocation={location}\nmessage={truncated}\n---\n",
                env::consts::OS,
                env::consts::ARCH,
            );
            if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
                let _ = file.write_all(report.as_bytes());
            }
        }
        previous(info);
    }));
}

pub fn new_batch_id() -> String {
    let seq = NEXT_BATCH_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("{}-{seq}", unix_timestamp_secs())
}

pub fn profile_name(profile: CompressionProfile) -> &'static str {
    match profile {
        CompressionProfile::Fast => "fast",
        CompressionProfile::Balanced => "balanced",
        CompressionProfile::Max => "max",
    }
}

pub fn format_name(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("png") => "png",
        Some("jpg" | "jpeg") => "jpeg",
        Some("webp") => "webp",
        _ => "other",
    }
}

pub fn error_kind(error: &CompressionError) -> &'static str {
    match error {
        CompressionError::UnsupportedFormat(_) => "unsupported_format",
        CompressionError::FormatMismatch { .. } => "format_mismatch",
        CompressionError::FileTooLarge { .. } => "file_too_large",
        CompressionError::ImageTooLarge { .. } => "image_too_large",
        CompressionError::InvalidQuality(_) => "invalid_quality",
        CompressionError::MissingFileName => "missing_file_name",
        CompressionError::TooManyNameCollisions => "too_many_collisions",
        CompressionError::Io(_) => "io_error",
        CompressionError::Image(_) => "image_error",
        CompressionError::Png(_) => "png_error",
        CompressionError::Perceptual(_) => "perceptual_error",
        CompressionError::Webp(_) => "webp_error",
        CompressionError::Cleanup { .. } => "cleanup_error",
    }
}

pub fn log_event(event: &str, fields: &[(&str, String)]) {
    let Some(dir) = ensure_logs_dir() else {
        return;
    };
    let path = dir.join("guainumbit.log");
    if let Ok(meta) = fs::metadata(&path)
        && meta.len() >= MAX_LOG_BYTES
    {
        let rotated = dir.join("guainumbit.log.1");
        let _ = fs::rename(&path, rotated);
    }

    let line = format_jsonl(unix_timestamp_secs(), event, fields);
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = file.write_all(line.as_bytes());
    }
}

fn unix_timestamp_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn escape_json(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn format_jsonl(ts: u64, event: &str, fields: &[(&str, String)]) -> String {
    let mut line = format!(
        "{{\"ts\":{ts},\"v\":\"{APP_VERSION}\",\"event\":\"{}\"",
        escape_json(event)
    );
    for (key, value) in fields {
        line.push_str(&format!(
            ",\"{}\":\"{}\"",
            escape_json(key),
            escape_json(value)
        ));
    }
    line.push_str("}\n");
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jsonl_escapes_special_characters() {
        let line = format_jsonl(
            12345,
            "file_failed",
            &[("error_kind", "io\"error\\line\n".to_owned())],
        );
        assert!(line.starts_with("{\"ts\":12345,\"v\":\""));
        assert!(line.contains("\"event\":\"file_failed\""));
        assert!(line.contains("\"error_kind\":\"io\\\"error\\\\line\\n\""));
        assert!(line.ends_with("}\n"));
    }

    #[test]
    fn format_name_classifies_without_leaking_filename() {
        assert_eq!(format_name(Path::new("C:/Users/secret/photo.PNG")), "png");
        assert_eq!(format_name(Path::new("private.jpeg")), "jpeg");
        assert_eq!(format_name(Path::new("banner.webp")), "webp");
        assert_eq!(format_name(Path::new("notes.txt")), "other");
    }
}
