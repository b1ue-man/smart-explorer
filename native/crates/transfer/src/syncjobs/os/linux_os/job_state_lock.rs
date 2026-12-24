//! Exclusive per-job lock of the job state on Linux and Android (RV1, V4):
//! `flock` on `job-state/<id>.lock`. The lock belongs to the open file
//! description, so it excludes other processes and other threads of this
//! process alike (each writer opens its own descriptor) and ends with the
//! descriptor, also when a writer crashes.

use std::fs::{File, OpenOptions};
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;
use std::time::{Duration, Instant};

const RETRY: Duration = Duration::from_millis(20);

/// Held while a writer changes the state; dropping it closes the descriptor
/// and releases the lock.
pub struct StateLock {
    _file: File,
}

fn open_lock_file(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_CLOEXEC | libc::O_NOFOLLOW)
        .open(path)
}

pub(crate) fn locked_file_matches_path(file: &File, path: &Path) -> io::Result<bool> {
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

impl StateLock {
    /// Waits at most `wait` for the lock; `TimedOut` when another writer keeps
    /// it longer. Verifies after `flock` that the locked descriptor still names
    /// the live inode at `path` (defending against unlink/recreate races).
    pub fn acquire(path: &Path, wait: Duration) -> io::Result<Self> {
        let mut file = open_lock_file(path)?;
        let deadline = Instant::now() + wait;
        loop {
            if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
                if locked_file_matches_path(&file, path)? {
                    return Ok(Self { _file: file });
                }
                drop(file);
                if Instant::now() >= deadline {
                    return Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        "job state lock file was replaced while acquiring lock",
                    ));
                }
                file = open_lock_file(path)?;
                continue;
            }
            let error = io::Error::last_os_error();
            if error.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            let busy = error
                .raw_os_error()
                .is_some_and(|code| code == libc::EWOULDBLOCK || code == libc::EAGAIN);
            if !busy {
                return Err(error);
            }
            if Instant::now() >= deadline {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "job state is locked by another writer",
                ));
            }
            std::thread::sleep(RETRY);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_lock_reopens_when_lock_file_was_unlinked_before_flock() {
        let dir = tempfile::tempdir().unwrap();
        let lock_path = dir.path().join("state.lock");
        let stale = open_lock_file(&lock_path).unwrap();
        std::fs::remove_file(&lock_path).unwrap();
        assert!(!locked_file_matches_path(&stale, &lock_path).unwrap());

        let acquired = StateLock::acquire(&lock_path, Duration::from_secs(1)).unwrap();
        assert!(locked_file_matches_path(&acquired._file, &lock_path).unwrap());
        assert!(
            StateLock::acquire(&lock_path, Duration::from_millis(40))
                .err()
                .is_some_and(|e| e.kind() == io::ErrorKind::TimedOut)
        );
    }
}
