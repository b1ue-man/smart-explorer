//! Persistent Quick Share settings (`<app data>/quickshare.json`).
//!
//! Portable `core/` module: uses `crate::support_dirs` atomic private storage
//! and provides `load_from`/`save_to` so tests isolate strictly inside `TempDir`.

use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};

use super::types::{now_unix_secs, QsVisibility, MIN_CONFIGURED_PORT};

pub const SETTINGS_FILE_NAME: &str = "quickshare.json";
const MAX_SETTINGS_BYTES: u64 = 64 * 1024;
const MAX_DEVICE_NAME_CHARS: usize = 64;

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuickShareSettings {
    #[serde(default)]
    pub visibility: QsVisibility,
    #[serde(default)]
    pub device_name: Option<String>,
    #[serde(default)]
    pub download_dir: Option<String>,
    /// Optional fixed TCP listen port (`1024..=65535`); `None` binds OS ephemeral port `0`.
    #[serde(default)]
    pub listen_port: Option<u16>,
    #[serde(default = "default_true")]
    pub ble_enabled: bool,
}

impl Default for QuickShareSettings {
    fn default() -> Self {
        Self {
            visibility: QsVisibility::Off,
            device_name: None,
            download_dir: None,
            listen_port: None,
            ble_enabled: true,
        }
    }
}

impl QuickShareSettings {
    pub fn default_path() -> PathBuf {
        crate::support_dirs::app_data_file(SETTINGS_FILE_NAME)
    }

    pub fn validate(&self) -> Result<(), String> {
        if let Some(port) = self.listen_port {
            if port < MIN_CONFIGURED_PORT {
                return Err(format!(
                    "Quick-Share-Port {port} liegt unter {MIN_CONFIGURED_PORT}; erlaubt sind {MIN_CONFIGURED_PORT}..=65535 oder auto"
                ));
            }
        }
        if let Some(name) = &self.device_name {
            let trimmed = name.trim();
            if trimmed.is_empty() {
                return Err("Quick-Share-Gerätename darf nicht leer sein".into());
            }
            if trimmed.chars().count() > MAX_DEVICE_NAME_CHARS {
                return Err(format!(
                    "Quick-Share-Gerätename ist länger als {MAX_DEVICE_NAME_CHARS} Zeichen"
                ));
            }
            if trimmed.chars().any(|c| c.is_control()) {
                return Err("Quick-Share-Gerätename darf keine Steuerzeichen enthalten".into());
            }
        }
        if let Some(dir) = &self.download_dir {
            if dir.trim().is_empty() || dir.contains('\0') {
                return Err("Quick-Share-Download-Ordner ist ungültig".into());
            }
        }
        Ok(())
    }

    pub fn effective_visibility(&self, now_unix: u64) -> QsVisibility {
        self.visibility.normalized_at(now_unix)
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let settings: Self = serde_json::from_str(text)
            .map_err(|error| format!("Quick-Share-Einstellungen ungültig: {error}"))?;
        settings.validate()?;
        Ok(settings)
    }

    pub fn encode(&self) -> Result<String, String> {
        self.validate()?;
        serde_json::to_string_pretty(self)
            .map_err(|error| format!("Quick-Share-Einstellungen serialisieren: {error}"))
    }

    /// Missing file returns defaults; unreadable or malformed file returns an error.
    pub fn load_from(path: &Path) -> Result<Self, String> {
        let metadata = match std::fs::symlink_metadata(path) {
            Ok(meta) => meta,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(format!("Quick-Share-Einstellungen lesen: {error}")),
        };
        if !metadata.file_type().is_file() {
            return Err("Quick-Share-Einstellungen sind keine reguläre Datei".into());
        }
        if metadata.len() > MAX_SETTINGS_BYTES {
            return Err("Quick-Share-Einstellungen sind unplausibel groß".into());
        }
        let text = crate::support_dirs::read_private_text(path, MAX_SETTINGS_BYTES)
            .map_err(|error| format!("Quick-Share-Einstellungen lesen: {error}"))?;
        Self::parse(&text)
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        let encoded = self.encode()?;
        crate::support_dirs::write_private_atomic(path, encoded.as_bytes())
            .map_err(|error| format!("Quick-Share-Einstellungen speichern: {error}"))
    }

    pub fn load() -> Result<Self, String> {
        Self::load_from(&Self::default_path())
    }

    pub fn save(&self) -> Result<(), String> {
        self.save_to(&Self::default_path())
    }

    pub fn update(edit: impl FnOnce(&mut Self) -> Result<(), String>) -> Result<Self, String> {
        let mut settings = Self::load()?;
        edit(&mut settings)?;
        settings.save()?;
        Ok(settings)
    }

    pub fn has_active_visibility_at(path: &Path, now_unix: u64) -> bool {
        Self::load_from(path)
            .map(|settings| settings.effective_visibility(now_unix).is_active_at(now_unix))
            .unwrap_or(false)
    }

    pub fn has_active_visibility_in_app_data() -> bool {
        Self::has_active_visibility_at(&Self::default_path(), now_unix_secs())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quickshare_settings_roundtrip_validation_and_temporary_expiry() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(SETTINGS_FILE_NAME);

        assert_eq!(
            QuickShareSettings::load_from(&path).unwrap(),
            QuickShareSettings::default()
        );
        assert!(!QuickShareSettings::has_active_visibility_at(&path, 500));

        let configured = QuickShareSettings {
            visibility: QsVisibility::Temporary { until_unix: 1_500 },
            device_name: Some("Mein-Desktop".into()),
            download_dir: Some(dir.path().to_string_lossy().into_owned()),
            listen_port: Some(42_424),
            ble_enabled: false,
        };
        configured.save_to(&path).unwrap();

        let reloaded = QuickShareSettings::load_from(&path).unwrap();
        assert_eq!(reloaded, configured);
        assert!(QuickShareSettings::has_active_visibility_at(&path, 1_499));
        assert!(!QuickShareSettings::has_active_visibility_at(&path, 1_500));
        assert_eq!(reloaded.effective_visibility(1_500), QsVisibility::Off);

        let mut bad_port = configured.clone();
        bad_port.listen_port = Some(80);
        assert!(bad_port.validate().is_err());

        let mut bad_name = configured;
        bad_name.device_name = Some("bad\nname".into());
        assert!(bad_name.validate().is_err());
    }
}
