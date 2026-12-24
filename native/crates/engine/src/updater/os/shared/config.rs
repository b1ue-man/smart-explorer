use std::path::{Path, PathBuf};

pub(super) fn appdata_dir() -> PathBuf {
    crate::support_dirs::app_data_dir()
}

fn override_path() -> PathBuf {
    appdata_dir().join("update_source.txt")
}

pub(super) fn last_applied_path() -> PathBuf {
    appdata_dir().join("last_applied_update.txt")
}

pub(super) fn updater_error_path() -> PathBuf {
    appdata_dir().join("last_updater_error.txt")
}

pub(super) fn staged_update_manifest_path() -> PathBuf {
    appdata_dir().join("staged_update.json")
}

pub fn take_updater_error() -> Option<String> {
    let message = peek_updater_error();
    let _ = std::fs::remove_file(updater_error_path());
    message
}

/// The helper's last failure report, left in place for the app to show.
pub fn peek_updater_error() -> Option<String> {
    let raw = std::fs::read_to_string(updater_error_path()).ok()?;
    let msg = raw.trim().to_string();
    if msg.is_empty() {
        None
    } else {
        Some(msg)
    }
}

/// The raw configured update source string (folder path OR http(s) URL),
/// first hit wins. Used by the UI text field and the transport classifier.
pub fn update_source_str() -> Option<String> {
    let read = |p: &Path| -> Option<String> {
        let s = std::fs::read_to_string(p).ok()?;
        let line = s.lines().next()?.trim().to_string();
        if line.is_empty() {
            None
        } else {
            Some(line)
        }
    };
    if let Some(s) = read(&override_path()) {
        return Some(s);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            if let Some(s) = read(&dir.join("update_source.txt")) {
                return Some(s);
            }
        }
    }
    None
}

/// Persist a user-chosen feed folder (empty string removes the override).
pub fn set_update_source(path: &str) -> std::io::Result<()> {
    let path = path.trim();
    if path.is_empty() {
        match std::fs::remove_file(override_path()) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error),
        }
    } else {
        crate::support_dirs::write_private_atomic(&override_path(), path.as_bytes())
    }
}

fn startup_check_path() -> PathBuf {
    appdata_dir().join("update_startup_check.txt")
}

/// Whether se updates itself automatically („Automatisch aktualisieren“,
/// `se update --startup-check`; Android has its own switch): the check at
/// start and hourly and the install once nothing is in use (`auto.rs`). On
/// unless the user turned it off; a rollback pin pauses it separately.
pub fn startup_check_enabled() -> bool {
    std::fs::read_to_string(startup_check_path())
        .map(|value| value.trim() != "0")
        .unwrap_or(true)
}

/// Turns the start-up update check on (removes the marker) or off.
pub fn set_startup_check(enabled: bool) -> std::io::Result<()> {
    if enabled {
        match std::fs::remove_file(startup_check_path()) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error),
        }
    } else {
        crate::support_dirs::write_private_atomic(&startup_check_path(), b"0")
    }
}
