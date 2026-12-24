//! Files of se Desktop under `<AD>/desktop/` (C5.4): `state.json`,
//! `config.json`, the shell's runtime file `shell.json`, its log `shell.log`,
//! the restart request `shell.stop` and `state.lock`, which orders the
//! writers (`se desktop`, the settings and the shell when it halts). `absent`
//! is the missing folder, so reading never creates it; only `enable` does.
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use serde::{Deserialize, Serialize};

use crate::desktop::core::config::DesktopConfig;
use crate::desktop::core::state::ModuleState;

/// Bound of every JSON file of the folder.
const MAX_JSON: u64 = 256 * 1024;
/// `shell.log` moves to `shell.log.1` above this size.
const MAX_LOG: u64 = 256 * 1024;
/// How long a writer waits for `state.lock`.
const LOCK_WAIT: Duration = Duration::from_secs(10);

/// What the running shell reports about itself (`shell.json`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShellRuntime {
    pub shell_pid: u32,
    /// The shell's own program; status and stop check images against it.
    pub exe: String,
    pub surfaces: Vec<SurfaceRuntime>,
    /// Monitors the shell wants a surface on.
    pub monitors: usize,
    /// `live` or `profiles` (C4.4), as the shell's model feed sees it.
    pub share_state: String,
    pub share_state_reason: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurfaceRuntime {
    pub monitor: String,
    pub pid: u32,
}

/// The folder `<AD>/desktop/`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DesktopDir {
    root: PathBuf,
}

/// Held while one writer changes `state.json` or `config.json`.
pub struct StateLock {
    _file: File,
}

impl DesktopDir {
    pub fn production() -> DesktopDir {
        DesktopDir::at(crate::support_dirs::app_data_dir().join("desktop"))
    }

    pub fn at(root: PathBuf) -> DesktopDir {
        DesktopDir { root }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn exists(&self) -> bool {
        self.root.is_dir()
    }

    pub fn state_path(&self) -> PathBuf {
        self.root.join("state.json")
    }

    pub fn config_path(&self) -> PathBuf {
        self.root.join("config.json")
    }

    pub fn shell_path(&self) -> PathBuf {
        self.root.join("shell.json")
    }

    pub fn log_path(&self) -> PathBuf {
        self.root.join("shell.log")
    }

    pub fn stop_path(&self) -> PathBuf {
        self.root.join("shell.stop")
    }

    /// Linux single-instance lock of the shell (C5.5).
    pub fn instance_lock_path(&self) -> PathBuf {
        self.root.join("shell.lock")
    }

    pub fn layout_dir(&self) -> PathBuf {
        self.root.join("layout")
    }

    /// Creates the folder (the step `absent → enabled`).
    pub fn create(&self) -> Result<(), String> {
        crate::support_dirs::ensure_private_dir(&self.root)
            .map_err(|error| format!("{}: {error}", self.root.display()))
    }

    fn read_text(&self, path: &Path) -> Result<Option<String>, String> {
        if !self.exists() || !path.is_file() {
            return Ok(None);
        }
        match crate::support_dirs::read_private_text(path, MAX_JSON) {
            Ok(text) => Ok(Some(text)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(format!("{}: {error}", path.display())),
        }
    }

    fn write_text(&self, path: &Path, text: &str) -> Result<(), String> {
        crate::support_dirs::write_private_atomic(path, text.as_bytes())
            .map_err(|error| format!("{}: {error}", path.display()))
    }

    /// `None`: absent (no folder or no `state.json`).
    pub fn read_state(&self) -> Result<Option<ModuleState>, String> {
        match self.read_text(&self.state_path())? {
            Some(text) => ModuleState::from_json(&text)
                .map(Some)
                .map_err(|error| error.to_string()),
            None => Ok(None),
        }
    }

    pub fn write_state(&self, state: &ModuleState) -> Result<(), String> {
        let text = state.to_json().map_err(|error| error.to_string())?;
        self.write_text(&self.state_path(), &text)
    }

    pub fn read_config(&self) -> Result<Option<DesktopConfig>, String> {
        match self.read_text(&self.config_path())? {
            Some(text) => DesktopConfig::from_json(&text)
                .map(Some)
                .map_err(|error| error.to_string()),
            None => Ok(None),
        }
    }

    pub fn write_config(&self, config: &DesktopConfig) -> Result<(), String> {
        let text = config.to_json().map_err(|error| error.to_string())?;
        self.write_text(&self.config_path(), &text)
    }

    /// The shell's runtime file; `None` when missing or unreadable.
    pub fn read_shell(&self) -> Option<ShellRuntime> {
        let text = self.read_text(&self.shell_path()).ok()??;
        serde_json::from_str(&text).ok()
    }

    pub fn write_shell(&self, runtime: &ShellRuntime) -> Result<(), String> {
        let text = serde_json::to_string_pretty(runtime).map_err(|error| error.to_string())?;
        self.write_text(&self.shell_path(), &text)
    }

    pub fn clear_shell(&self) {
        let _ = std::fs::remove_file(self.shell_path());
    }

    /// Takes `state.lock`; the folder must exist. Waits up to ten seconds.
    pub fn lock(&self) -> Result<StateLock, String> {
        let path = self.root.join("state.lock");
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let deadline = Instant::now() + LOCK_WAIT;
        loop {
            match file.try_lock() {
                Ok(()) => return Ok(StateLock { _file: file }),
                Err(TryLockError::WouldBlock) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err(TryLockError::WouldBlock) => {
                    return Err("se Desktop wird gerade von einem anderen Vorgang geändert".into())
                }
                Err(TryLockError::Error(error)) => {
                    return Err(format!("{}: {error}", path.display()))
                }
            }
        }
    }

    /// Asks a running shell to stop for a restart (`shell.stop`, new mtime).
    pub fn request_stop(&self) -> Result<(), String> {
        self.write_text(&self.stop_path(), "restart")
    }

    /// Modification time of `shell.stop`; the shell compares it with the
    /// time it saw at its start (same rule as the update stop, V8).
    pub fn stop_marker(&self) -> Option<SystemTime> {
        std::fs::metadata(self.stop_path())
            .and_then(|meta| meta.modified())
            .ok()
    }

    /// Whether an arrangement file exists (`layout_saved` of the status).
    pub fn layout_saved(&self) -> bool {
        std::fs::read_dir(self.layout_dir()).is_ok_and(|entries| {
            entries.flatten().any(|entry| {
                entry
                    .path()
                    .extension()
                    .is_some_and(|extension| extension == "json")
            })
        })
    }

    /// `se desktop remove`: the whole folder. Links inside are removed as
    /// links through `local_access` confinement; nothing outside the folder is touched.
    pub fn delete_all(&self) -> Result<(), String> {
        let meta = match crate::local_access::symlink_metadata(&self.root) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(format!("{}: {error}", self.root.display())),
            Ok(meta) => meta,
        };
        if crate::local_access::metadata_is_link_like(&self.root, &meta) {
            return std::fs::remove_file(&self.root)
                .or_else(|_| std::fs::remove_dir(&self.root))
                .map_err(|error| format!("{}: {error}", self.root.display()));
        }
        if !meta.is_dir() {
            return std::fs::remove_file(&self.root)
                .map_err(|error| format!("{}: {error}", self.root.display()));
        }
        let parent = self
            .root
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .ok_or_else(|| {
                format!(
                    "{}: Stammverzeichnis kann nicht als Desktop-Ordner gelöscht werden",
                    self.root.display()
                )
            })?;
        crate::transfer::remove_owned_tree(parent, &self.root)
            .map_err(|error| format!("{}: {error}", self.root.display()))
    }

    /// Appends one line `<unix s.ms>\t<event>\t<detail>` to `shell.log` (the
    /// shell's protocol, read by the suite). Never creates the folder.
    pub fn log(&self, event: &str, detail: &str) {
        if !self.exists() {
            return;
        }
        let path = self.log_path();
        if std::fs::metadata(&path).is_ok_and(|meta| meta.len() > MAX_LOG) {
            let _ = std::fs::rename(&path, self.root.join("shell.log.1"));
        }
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default();
        let line = format!(
            "{}.{:03}\t{event}\t{}\n",
            now.as_secs(),
            now.subsec_millis(),
            detail.replace(['\n', '\r', '\t'], " ")
        );
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
            let _ = file.write_all(line.as_bytes());
        }
    }
}

pub fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|elapsed| i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delete_all_removes_nested_desktop_tree_and_is_idempotent_when_missing() {
        let tmp = tempfile::tempdir().unwrap();
        let desktop_root = tmp.path().join("desktop");
        let dir = DesktopDir::at(desktop_root.clone());
        dir.create().unwrap();
        std::fs::write(desktop_root.join("state.json"), b"{}").unwrap();
        std::fs::create_dir_all(desktop_root.join("layout")).unwrap();
        std::fs::write(desktop_root.join("layout").join("main.json"), b"{}").unwrap();

        dir.delete_all().unwrap();
        assert!(!desktop_root.exists());
        dir.delete_all().unwrap();
    }
}
