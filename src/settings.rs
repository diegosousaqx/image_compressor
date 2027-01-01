use std::{env, fs, path::PathBuf};

use crate::i18n::Locale;

pub const MIN_FONT_SIZE: u8 = 11;
pub const MAX_FONT_SIZE: u8 = 22;
pub const DEFAULT_FONT_SIZE: u8 = 14;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppSettings {
    pub locale: Locale,
    pub theme: ThemeMode,
    pub font_size: u8,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            locale: Locale::PtBr,
            theme: ThemeMode::Dark,
            font_size: DEFAULT_FONT_SIZE,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypeScale {
    pub title: f32,
    pub body: f32,
    pub label: f32,
    pub caption: f32,
}

impl TypeScale {
    pub fn from_base(font_size: u8) -> Self {
        let base = f32::from(font_size.clamp(MIN_FONT_SIZE, MAX_FONT_SIZE));
        Self {
            title: base + 2.0,
            body: base,
            label: (base - 1.5).max(10.0),
            caption: (base - 2.5).max(9.5),
        }
    }
}

impl AppSettings {
    pub fn type_scale(&self) -> TypeScale {
        TypeScale::from_base(self.font_size)
    }

    pub fn serialize(&self) -> String {
        let locale = match self.locale {
            Locale::PtBr => "pt-BR",
            Locale::En => "en",
        };
        let theme = match self.theme {
            ThemeMode::Dark => "dark",
            ThemeMode::Light => "light",
        };
        format!(
            "locale={locale}\ntheme={theme}\nfont_size={}\n",
            self.font_size.clamp(MIN_FONT_SIZE, MAX_FONT_SIZE)
        )
    }

    pub fn parse(content: &str) -> Self {
        let mut settings = Self::default();
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let Some((key, value)) = trimmed.split_once('=') else {
                continue;
            };
            let key = key.trim();
            let value = value.trim();
            match key {
                "locale" => match value {
                    "pt-BR" | "pt" => settings.locale = Locale::PtBr,
                    "en" | "en-US" => settings.locale = Locale::En,
                    _ => {}
                },
                "theme" => match value {
                    "dark" => settings.theme = ThemeMode::Dark,
                    "light" => settings.theme = ThemeMode::Light,
                    _ => {}
                },
                "font_size" => {
                    if let Ok(parsed) = value.parse::<u8>() {
                        settings.font_size = parsed.clamp(MIN_FONT_SIZE, MAX_FONT_SIZE);
                    }
                }
                _ => {}
            }
        }
        settings
    }

    pub fn load() -> Self {
        let Some(path) = config_path() else {
            return Self::default();
        };
        match fs::read_to_string(path) {
            Ok(content) => Self::parse(&content),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) {
        let Some(path) = config_path() else {
            return;
        };
        if let Some(parent) = path.parent()
            && let Err(err) = fs::create_dir_all(parent)
        {
            crate::diagnostics::log_event(
                "settings_save_failed",
                &[
                    ("stage", "create_dir".to_owned()),
                    ("kind", format!("{:?}", err.kind())),
                ],
            );
            return;
        }
        if let Err(err) = fs::write(path, self.serialize()) {
            crate::diagnostics::log_event(
                "settings_save_failed",
                &[
                    ("stage", "write".to_owned()),
                    ("kind", format!("{:?}", err.kind())),
                ],
            );
        }
    }
}

fn config_path() -> Option<PathBuf> {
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

    Some(base.join("guainumbit").join("settings.ini"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip_serialize_and_parse() {
        let original = AppSettings {
            locale: Locale::En,
            theme: ThemeMode::Light,
            font_size: 17,
        };
        let encoded = original.serialize();
        assert_eq!(AppSettings::parse(&encoded), original);
    }

    #[test]
    fn settings_parse_falls_back_and_clamps_invalid_values() {
        let parsed = AppSettings::parse(
            "# comment\nlocale=fr\ntheme=sepia\nfont_size=99\nunknown=123\nbroken_line\n",
        );
        assert_eq!(parsed.locale, Locale::PtBr);
        assert_eq!(parsed.theme, ThemeMode::Dark);
        assert_eq!(parsed.font_size, MAX_FONT_SIZE);

        let too_small = AppSettings::parse("font_size=2\n");
        assert_eq!(too_small.font_size, MIN_FONT_SIZE);
    }

    #[test]
    fn type_scale_derives_consistent_roles_from_base_size() {
        let scale = TypeScale::from_base(17);
        assert_eq!(scale.title, 19.0);
        assert_eq!(scale.body, 17.0);
        assert_eq!(scale.label, 15.5);
        assert_eq!(scale.caption, 14.5);
    }
}
