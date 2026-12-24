use std::fs::File;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

pub(super) fn volume_is_rotational(target: &Path) -> Option<bool> {
    crate::transfer::platform::volume_is_rotational(target)
}

pub(super) fn copy_device_pair(source: &Path, target: &Path) -> Option<(u64, u64)> {
    crate::transfer::platform::copy_device_pair(source, target)
}

pub(super) fn local_target_folds_case(_dir: &str) -> bool {
    false
}

fn lock_matches_current_inode(file: &File, path: &Path) -> io::Result<bool> {
    let file_meta = file.metadata()?;
    if file_meta.nlink() == 0 {
        return Ok(false);
    }
    match std::fs::symlink_metadata(path) {
        Ok(path_meta) => Ok(path_meta.file_type().is_file()
            && path_meta.dev() == file_meta.dev()
            && path_meta.ino() == file_meta.ino()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

pub(super) fn try_lock_job_file(lock_path: &Path) -> io::Result<File> {
    for _ in 0..4 {
        let lock = crate::support_dirs::open_private_lock(lock_path)?;
        lock.try_lock()
            .map_err(|error| io::Error::other(error.to_string()))?;
        if lock_matches_current_inode(&lock, lock_path)? {
            return Ok(lock);
        }
    }
    Err(io::Error::other(
        "Job-Sperrdatei wurde während des Sperrens ersetzt",
    ))
}
