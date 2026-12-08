//! The project lock (plan C5 „Projektsperre“, B2-09, B3-05): every run of a
//! project's setups on the hub runs under the file lock
//! `<sync-data>/locks/project-<id>.lock`, taken before the run mark and the
//! pair lock, so two pairs never write into the hub's folder at once. The
//! operating system releases it when its holder ends, also after a crash.
use std::fs::{File, OpenOptions, TryLockError};
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::project::core::types::is_project_id;

/// How often a waiting caller tries again.
const RETRY: Duration = Duration::from_millis(200);
/// Longest wait of `submit`, `resolve` and the run thread (C5: 600 s).
pub const LONG_WAIT: Duration = Duration::from_secs(600);

/// Held while runs of one project's setups proceed.
#[derive(Debug)]
pub struct ProjectLockGuard {
    project_id: String,
    _file: File,
}

impl ProjectLockGuard {
    pub fn project_id(&self) -> &str {
        &self.project_id
    }
}

fn lock_path(project_id: &str) -> io::Result<PathBuf> {
    if !is_project_id(project_id) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "keine Projekt-ID",
        ));
    }
    let dir = crate::support_dirs::sync_data_dir().join("locks");
    crate::support_dirs::ensure_private_dir(&dir)?;
    Ok(dir.join(format!("project-{project_id}.lock")))
}

/// Takes the project lock without waiting: `ErrorKind::WouldBlock` when
/// another run of the project holds it.
pub fn try_lock(project_id: &str) -> io::Result<ProjectLockGuard> {
    let file = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(lock_path(project_id)?)?;
    match file.try_lock() {
        Ok(()) => Ok(ProjectLockGuard {
            project_id: project_id.to_owned(),
            _file: file,
        }),
        Err(TryLockError::WouldBlock) => Err(io::Error::new(
            io::ErrorKind::WouldBlock,
            "Projekt wird gerade abgeglichen",
        )),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

/// Waits up to `wait` for the project lock: `WouldBlock` when it stays
/// taken, `Interrupted` once `cancel` is set.
pub fn lock_wait(
    project_id: &str,
    wait: Duration,
    cancel: &AtomicBool,
) -> io::Result<ProjectLockGuard> {
    let deadline = Instant::now() + wait;
    loop {
        if cancel.load(Ordering::Acquire) {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "abgebrochen"));
        }
        match try_lock(project_id) {
            Err(error)
                if error.kind() == io::ErrorKind::WouldBlock && Instant::now() < deadline =>
            {
                std::thread::sleep(RETRY);
            }
            result => return result,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_lock_excludes_a_second_holder_until_released() {
        let id = crate::project::os::store::new_project_id().unwrap();
        let id = id.as_str();
        let held = try_lock(id).unwrap();
        assert_eq!(try_lock(id).unwrap_err().kind(), io::ErrorKind::WouldBlock);
        let cancel = AtomicBool::new(false);
        let waited = lock_wait(id, Duration::from_millis(300), &cancel).unwrap_err();
        assert_eq!(waited.kind(), io::ErrorKind::WouldBlock);
        drop(held);
        assert_eq!(try_lock(id).unwrap().project_id(), id);
        assert!(try_lock("nicht-hex").is_err());
    }
}
