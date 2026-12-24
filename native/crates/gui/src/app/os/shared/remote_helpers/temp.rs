//! Remote files opened for editing and the startup sweep of earlier sessions.
//! Temp-copy allocation and cleanup live in `crate::transfer`.
use super::recovery_manifest::{stale_temp_disposition, StaleTempDisposition};
use crate::app::platform_helpers::EditProcess;
use std::path::{Path, PathBuf};

#[cfg(test)]
pub(in crate::app) use crate::transfer::safe_temp_name;
pub(in crate::app) use crate::transfer::{
    cleanup_session_temp, cleanup_temp_copy, open_temp_path, session_tag, session_temp_dir,
    temp_root,
};
use crate::transfer::session_marker_path;

pub(super) const PRESERVE_MARKER: &str = "preserved-recovery.txt";

fn now_epoch_ms() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

pub(in crate::app) fn write_session_marker_atomic_at(
    dir: &Path,
    pid: u32,
    started_ms: u128,
) -> std::io::Result<()> {
    crate::support_dirs::ensure_private_dir(dir)?;
    let body = format!("pid={pid}\nstarted_ms={started_ms}\n");
    crate::support_dirs::write_private_atomic(&session_marker_path(dir), body.as_bytes())
}

pub(in crate::app) fn ensure_current_session_marker() -> std::io::Result<()> {
    let dir = session_temp_dir();
    if read_session_pid(&dir) == Some(std::process::id()) {
        return Ok(());
    }
    write_session_marker_atomic_at(&dir, std::process::id(), now_epoch_ms())
}

pub(in crate::app) fn init_temp_session_checked() -> (usize, Option<String>) {
    let recoverable_sessions = sweep_stale_temp();
    let marker_error = write_session_marker_atomic_at(
        &session_temp_dir(),
        std::process::id(),
        now_epoch_ms(),
    )
    .err()
    .map(|error| {
        crate::daemon::log_worker(&format!(
            "temp-session: write_session_marker failed: {error}"
        ));
        format!("Temp-Sitzungsmarkierung konnte nicht geschrieben werden: {error}")
    });
    (recoverable_sessions, marker_error)
}

#[allow(dead_code)]
pub(in crate::app) fn init_temp_session() -> usize {
    init_temp_session_checked().0
}

pub(in crate::app) fn read_session_pid(dir: &Path) -> Option<u32> {
    let text = std::fs::read_to_string(session_marker_path(dir)).ok()?;
    for line in text.lines() {
        if let Some(pid) = line
            .strip_prefix("pid=")
            .and_then(|s| s.trim().parse().ok())
        {
            return Some(pid);
        }
        if let Ok(pid) = line.trim().parse() {
            return Some(pid);
        }
    }
    None
}

/// Remove leftover temp copies from previous sessions.
pub(in crate::app) fn sweep_stale_temp() -> usize {
    let mut recoverable = 0usize;
    if let Ok(rd) = std::fs::read_dir(temp_root()) {
        for e in rd.flatten() {
            match stale_temp_disposition(&e.path()) {
                StaleTempDisposition::Cleanup => {
                    let _ = super::temp_delete::remove_owned_tree(&temp_root(), &e.path());
                }
                StaleTempDisposition::Recovery => {
                    recoverable = recoverable.saturating_add(1);
                }
                StaleTempDisposition::Ignore => {}
            }
        }
    }
    recoverable
}

pub(in crate::app) fn file_mtime_ms(p: &Path) -> i64 {
    std::fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

/// A remote file opened for editing in temp mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum RemoteEditPhase {
    /// Only a private download stage may exist; no editor owns this path yet.
    Downloading,
    /// Published locally, but not yet protected by a durable recovery manifest.
    Downloaded,
    /// Manifested before handing the path to an editor, which may replace it.
    Editing,
}

pub(in crate::app) struct RemoteEdit {
    pub(in crate::app) phase: RemoteEditPhase,
    pub(in crate::app) temp: PathBuf,
    pub(in crate::app) backend: crate::vfs::BackendHandle,
    pub(in crate::app) remote_path: String,
    pub(in crate::app) name: String,
    /// Last mtime uploaded/downloaded: a change above this is a save.
    pub(in crate::app) baseline_mtime: i64,
    /// mtime seen last poll.
    pub(in crate::app) seen_mtime: i64,
    /// The remote file's mtime when we last synced it.
    pub(in crate::app) remote_known_mtime: i64,
    pub(in crate::app) dirty: bool,
    pub(in crate::app) uploading: bool,
    pub(in crate::app) process: Option<EditProcess>,
}

/// Outcome of a save-back upload attempt.
pub(in crate::app) enum SaveResult {
    /// Uploaded; carries the remote's new mtime to re-baseline against.
    Ok(i64),
    /// The remote changed since we downloaded it and was not overwritten.
    Conflict(i64),
    /// Upload failed.
    Failed(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_session_marker_writes_parseable_pid_without_leaving_temp_files() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("session-a");
        write_session_marker_atomic_at(&dir, 4242, 1_700_000_000_123).unwrap();
        assert_eq!(read_session_pid(&dir), Some(4242));
        let names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        let expected_name = session_marker_path(&dir)
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        assert_eq!(names, vec![expected_name]);
    }
}
