use std::fs::File;
use std::io;
use std::path::Path;

pub(super) fn volume_is_rotational(_target: &Path) -> Option<bool> {
    None
}

pub(super) fn copy_device_pair(_source: &Path, _target: &Path) -> Option<(u64, u64)> {
    None
}

pub(super) fn local_target_folds_case(_dir: &str) -> bool {
    true
}

pub(super) fn try_lock_job_file(lock_path: &Path) -> io::Result<File> {
    let lock = crate::support_dirs::open_private_lock(lock_path)?;
    lock.try_lock()
        .map_err(|error| io::Error::other(error.to_string()))?;
    Ok(lock)
}
