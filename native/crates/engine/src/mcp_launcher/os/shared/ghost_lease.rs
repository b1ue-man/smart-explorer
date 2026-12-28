//! Installation-wide kernel lease held for every mounted Ghost view.
//!
//! Any OS account that can read the shared installation acquires a shared lock
//! on `mcp/ghost-views.lock` before mounting a Ghost view and holds it until
//! unmount (or process exit, when the kernel releases it automatically). The
//! updater requires an exclusive lock before writing `mcp/update.stop`, so an
//! automatic update never disconnects a live Ghost view of any account.
use crate::mcp_launcher::Installation;
use std::fs::{File, OpenOptions, TryLockError};
use std::path::Path;

pub const GHOST_VIEWS_LOCK: &str = "ghost-views.lock";
const UPDATE_ACTIVE_ERROR: &str =
    "update_in_progress: Smart Explorer wird gerade aktualisiert; Ghost-Sicht nach dem Update öffnen";

/// Held on `project::os::ghost::Runtime` for the lifetime of a mounted Ghost view.
pub struct GhostViewLease {
    _lock: File,
}

/// Acquires a shared Ghost-view lease for the running installation (falling back
/// to `app_data_dir()/ghost-views.lock` for non-managed installations).
pub fn acquire_ghost_view_lease() -> Result<GhostViewLease, String> {
    match Installation::current() {
        Ok(Some(installation)) => acquire_ghost_view_lease_at(&installation),
        Ok(None) => acquire_appdata_lease_in(&crate::support_dirs::app_data_dir()),
        Err(error)
            if error.contains("runtime_installation_lock_filesystem_unsupported")
                || error.contains("runtime_network_installation_unsupported") =>
        {
            acquire_appdata_lease_in(&crate::support_dirs::app_data_dir())
        }
        Err(error) => Err(error),
    }
}

/// Acquires a shared Ghost-view lease against a specific managed installation.
pub fn acquire_ghost_view_lease_at(installation: &Installation) -> Result<GhostViewLease, String> {
    let target = if std::fs::symlink_metadata(installation.root.join("mcp").join(GHOST_VIEWS_LOCK))
        .is_ok()
    {
        GHOST_VIEWS_LOCK
    } else {
        // Pre-v0.5.233 installations without ghost-views.lock still protect
        // live views through operations.lock until the next generation lands.
        "operations.lock"
    };
    let lock = installation.lock(target, false).map_err(|error| {
        if error.starts_with("lock_busy:") {
            UPDATE_ACTIVE_ERROR.to_string()
        } else {
            error
        }
    })?;
    Ok(GhostViewLease { _lock: lock })
}

/// Returns true when any account holds a mounted Ghost view on `root` (or in
/// this account's non-managed fallback lock).
pub fn ghost_view_active_at(root: &Path) -> bool {
    if let Ok(installation) = Installation::load(root) {
        let path = installation.root.join("mcp").join(GHOST_VIEWS_LOCK);
        if std::fs::symlink_metadata(&path).is_ok()
            && matches!(
                installation.lock(GHOST_VIEWS_LOCK, true),
                Err(error) if error.starts_with("lock_busy:")
            )
        {
            return true;
        }
    }
    appdata_ghost_view_active_in(&crate::support_dirs::app_data_dir())
}

/// Returns true when any account holds a mounted Ghost view on the running
/// installation (or this account's non-managed fallback lock).
pub fn ghost_view_active_in_current_installation() -> bool {
    match Installation::current() {
        Ok(Some(installation)) => ghost_view_active_at(&installation.root),
        _ => appdata_ghost_view_active_in(&crate::support_dirs::app_data_dir()),
    }
}

fn acquire_appdata_lease_in(dir: &Path) -> Result<GhostViewLease, String> {
    std::fs::create_dir_all(dir).map_err(|error| format!("ghost lease dir: {error}"))?;
    let path = dir.join(GHOST_VIEWS_LOCK);
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(&path)
        .map_err(|error| format!("lock {}: {error}", path.display()))?;
    match file.try_lock_shared() {
        Ok(()) => Ok(GhostViewLease { _lock: file }),
        Err(TryLockError::WouldBlock) => Err(UPDATE_ACTIVE_ERROR.to_string()),
        Err(TryLockError::Error(error)) => Err(format!("lock {}: {error}", path.display())),
    }
}

fn appdata_ghost_view_active_in(dir: &Path) -> bool {
    let path = dir.join(GHOST_VIEWS_LOCK);
    let Ok(file) = OpenOptions::new().read(true).write(true).open(path) else {
        return false;
    };
    match file.try_lock() {
        Ok(()) => {
            let _ = file.unlock();
            false
        }
        Err(TryLockError::WouldBlock) => true,
        Err(TryLockError::Error(_)) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_ghost_safety_task_ghost_lease_shared_blocks_exclusive_until_drop() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!appdata_ghost_view_active_in(dir.path()));
        let first = acquire_appdata_lease_in(dir.path()).expect("first Ghost view lease");
        let second = acquire_appdata_lease_in(dir.path()).expect("second Ghost view shares lease");
        assert!(appdata_ghost_view_active_in(dir.path()));
        drop(first);
        assert!(
            appdata_ghost_view_active_in(dir.path()),
            "second Ghost view still holds lease"
        );
        drop(second);
        assert!(
            !appdata_ghost_view_active_in(dir.path()),
            "lease must clear once last Ghost view unmounts"
        );
    }
}
