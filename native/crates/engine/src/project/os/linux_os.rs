//! Linux and Android path rules & system-wide trusted project-protection file
//! adapter (plan T1-06, T1-08, R2-F, R2-J).
//!
//! Names compare exactly (`fold_case() == false`). Linux system-wide trusted
//! protection files live under `/etc/smart-explorer/protected-projects.json`
//! and reuse the atomic staging helpers from `share::platform_exec::exec_binary_copy`.
//! Android and non-Linux Unix targets compile cleanly without Linux-only code.
use std::io;
use std::path::{Path, PathBuf};

/// Whether names compare without letter case.
pub fn fold_case() -> bool {
    false
}

pub(super) fn executable(meta: &std::fs::Metadata) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o111
}

// Never import privileged bits from the agent or the project.
pub(super) fn set_mode(
    file: &std::fs::File,
    original: &std::fs::Metadata,
    exec: u32,
) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    file.set_permissions(std::fs::Permissions::from_mode(
        (original.permissions().mode() & 0o666) | (exec & 0o111),
    ))
}

pub(super) fn flush_parent(dir: &crate::local_access::ConfinedDirectory) -> io::Result<()> {
    dir.file().sync_all()
}

pub(super) fn is_redirect_link(path: &Path, meta: &std::fs::Metadata) -> bool {
    crate::local_access::metadata_is_link_like(path, meta)
}

pub(super) fn is_missing_path_error(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::NotFound || error.raw_os_error() == Some(libc::ENOTDIR)
}

/// Platform trust verification for the installed `se` hook binary (Tor 2 T2-13).
pub fn verify_hook_program_trust(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    if !path.is_absolute() {
        return Err("Pfad ist nicht absolut".into());
    }
    let meta = std::fs::metadata(path).map_err(|e| format!("nicht lesbar: {e}"))?;
    if !meta.is_file() {
        return Err("Pfad ist keine reguläre Datei".into());
    }
    let mode = meta.permissions().mode();
    if mode & 0o002 != 0 {
        return Err("Datei ist weltweit beschreibbar (o+w)".into());
    }
    if mode & 0o111 == 0 {
        return Err("Datei ist nicht ausführbar".into());
    }
    if let Some(parent) = path.parent() {
        let pm = std::fs::metadata(parent).map_err(|e| format!("Elternordner unlesbar: {e}"))?;
        let pmode = pm.permissions().mode();
        if pmode & 0o002 != 0 && pmode & 0o1000 == 0 {
            return Err("Elternordner ist weltweit beschreibbar ohne Sticky-Bit".into());
        }
    }
    Ok(())
}

/// Current OS account identity (`uid:<u32>`) for project binding checks (plan R2-A).
pub fn current_os_account() -> Result<String, String> {
    let uid = unsafe { libc::geteuid() };
    Ok(format!("uid:{uid}"))
}

#[cfg(target_os = "linux")]
pub struct SystemRegistryLock {
    _file: std::fs::File,
}

#[cfg(not(target_os = "linux"))]
pub struct SystemRegistryLock;

#[cfg(target_os = "linux")]
pub fn system_protected_path() -> Option<PathBuf> {
    Some(PathBuf::from("/etc/smart-explorer/protected-projects.json"))
}

#[cfg(not(target_os = "linux"))]
pub fn system_protected_path() -> Option<PathBuf> {
    None
}

#[cfg(target_os = "linux")]
pub(crate) fn system_lock_path() -> Option<PathBuf> {
    Some(PathBuf::from(
        "/etc/smart-explorer/.protected-projects.lock",
    ))
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn system_lock_path() -> Option<PathBuf> {
    None
}

#[cfg(target_os = "linux")]
pub(crate) fn read_system_protected(limit: u64) -> io::Result<Option<Vec<u8>>> {
    let path = Path::new("/etc/smart-explorer/protected-projects.json");
    read_strict_trusted_below(Path::new("/"), path, 0, limit)
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn read_system_protected(_limit: u64) -> io::Result<Option<Vec<u8>>> {
    Ok(None)
}

#[cfg(target_os = "linux")]
pub(crate) fn lock_system_protected() -> io::Result<SystemRegistryLock> {
    let lock_path = Path::new("/etc/smart-explorer/.protected-projects.lock");
    let file = lock_strict_file_below(Path::new("/"), lock_path, 0)?;
    Ok(SystemRegistryLock { _file: file })
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn lock_system_protected() -> io::Result<SystemRegistryLock> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Systemweite Projektschutz-Liste wird auf dieser Plattform nicht unterstützt.",
    ))
}

#[cfg(target_os = "linux")]
pub(crate) fn write_system_protected(bytes: &[u8]) -> io::Result<()> {
    let path = Path::new("/etc/smart-explorer/protected-projects.json");
    write_strict_file_below(Path::new("/"), path, bytes, 0o644, 0)
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn write_system_protected(_bytes: &[u8]) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Systemweite Projektschutz-Liste wird auf dieser Plattform nicht unterstützt.",
    ))
}

#[cfg(target_os = "linux")]
pub(crate) fn remove_system_protected() -> io::Result<bool> {
    let path = Path::new("/etc/smart-explorer/protected-projects.json");
    remove_strict_file_below(Path::new("/"), path, 0)
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn remove_system_protected() -> io::Result<bool> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Systemweite Projektschutz-Liste wird auf dieser Plattform nicht unterstützt.",
    ))
}

#[cfg(target_os = "linux")]
mod linux_strict {
    use std::fs::{self, File, OpenOptions};
    use std::io::{self, Read, Write};
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
    use std::path::Path;

    use crate::share::platform_exec::exec_binary_copy::{
        commit_temporary, create_temporary, sync_directory, FOREIGN_WRITE,
    };

    fn untrusted(path: &Path, what: &str) -> io::Error {
        io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("{} {what}", path.display()),
        )
    }

    /// Strict directory chain verification from `directory` up to and including `anchor`.
    pub fn trusted_directories_below(
        anchor: &Path,
        directory: &Path,
        expected_uid: u32,
    ) -> io::Result<()> {
        if !directory.is_absolute() || !anchor.is_absolute() || !directory.starts_with(anchor) {
            return Err(untrusted(
                directory,
                "liegt außerhalb des vertrauenswürdigen Ankers",
            ));
        }
        for ancestor in directory.ancestors() {
            let meta = fs::symlink_metadata(ancestor)?;
            if !meta.file_type().is_dir()
                || meta.uid() != expected_uid
                || meta.mode() & FOREIGN_WRITE != 0
            {
                return Err(untrusted(
                    ancestor,
                    "ist kein vertrauenswürdiges, schreibgeschütztes Systemverzeichnis",
                ));
            }
            if ancestor == anchor {
                break;
            }
        }
        Ok(())
    }

    /// Strict non-blocking read under `anchor` (plan T1-06, R2-J):
    /// - Verifies grandparents up to `anchor` first.
    /// - Missing `parent` returns `Ok(None)` ONLY when grandparents are trusted;
    ///   an existing untrusted `parent` fails closed even if the leaf is missing.
    /// - Opens leaf with `O_NOFOLLOW | O_CLOEXEC | O_NONBLOCK` (never blocks on FIFO).
    /// - Verifies `is_file() && uid == expected_uid && mode & 0o022 == 0 && nlink == 1`.
    /// - Reads at most `limit + 1` bytes and fails closed on overflow.
    pub fn read_strict_trusted_below(
        anchor: &Path,
        path: &Path,
        expected_uid: u32,
        limit: u64,
    ) -> io::Result<Option<Vec<u8>>> {
        let directory = path
            .parent()
            .ok_or_else(|| untrusted(path, "hat keinen Elternordner"))?;
        let grandparent = directory
            .parent()
            .ok_or_else(|| untrusted(directory, "hat keinen Großelternordner"))?;
        trusted_directories_below(anchor, grandparent, expected_uid)?;
        match fs::symlink_metadata(directory) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
            Ok(meta) => {
                if !meta.file_type().is_dir()
                    || meta.uid() != expected_uid
                    || meta.mode() & FOREIGN_WRITE != 0
                {
                    return Err(untrusted(
                        directory,
                        "ist kein vertrauenswürdiges Systemverzeichnis",
                    ));
                }
            }
        }
        let file = match OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK)
            .open(path)
        {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        let meta = file.metadata()?;
        if !meta.file_type().is_file()
            || meta.uid() != expected_uid
            || meta.mode() & FOREIGN_WRITE != 0
            || meta.nlink() != 1
        {
            return Err(untrusted(
                path,
                "ist keine vertrauenswürdige Einzel-Link-Datei des Systemkontos",
            ));
        }
        let mut bytes = Vec::new();
        file.take(limit.saturating_add(1)).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > limit {
            return Err(untrusted(path, "überschreitet das Größenlimit"));
        }
        Ok(Some(bytes))
    }

    /// Creates a missing `directory` with `0o755`; refuses an already-existing
    /// untrusted directory without silently repairing it (plan R2-F).
    pub fn ensure_strict_directory_below(
        anchor: &Path,
        directory: &Path,
        expected_uid: u32,
    ) -> io::Result<()> {
        let parent = directory
            .parent()
            .ok_or_else(|| untrusted(directory, "hat keinen Elternordner"))?;
        trusted_directories_below(anchor, parent, expected_uid)?;
        match fs::symlink_metadata(directory) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                fs::DirBuilder::new().mode(0o755).create(directory)?;
                if expected_uid == 0 {
                    std::os::unix::fs::lchown(directory, Some(0), Some(0))?;
                }
                fs::set_permissions(directory, fs::Permissions::from_mode(0o755))?;
            }
            Err(error) => return Err(error),
            Ok(_) => {}
        }
        trusted_directories_below(anchor, directory, expected_uid)
    }

    /// Exclusive lock on a dedicated stable lock file (plan T1-08).
    pub fn lock_strict_file_below(
        anchor: &Path,
        lock_path: &Path,
        expected_uid: u32,
    ) -> io::Result<File> {
        let directory = lock_path
            .parent()
            .ok_or_else(|| untrusted(lock_path, "hat keinen Elternordner"))?;
        ensure_strict_directory_below(anchor, directory, expected_uid)?;
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK)
            .open(lock_path)?;
        let meta = file.metadata()?;
        if !meta.file_type().is_file()
            || meta.uid() != expected_uid
            || meta.mode() & 0o077 != 0
            || meta.nlink() != 1
        {
            return Err(untrusted(
                lock_path,
                "ist keine vertrauenswürdige exklusive Sperrdatei",
            ));
        }
        file.lock()?;
        Ok(file)
    }

    pub fn write_strict_file_below(
        anchor: &Path,
        path: &Path,
        contents: &[u8],
        mode: u32,
        expected_uid: u32,
    ) -> io::Result<()> {
        let directory = path
            .parent()
            .ok_or_else(|| untrusted(path, "hat keinen Elternordner"))?;
        trusted_directories_below(anchor, directory, expected_uid)?;
        let (temporary, mut file) = create_temporary(path)?;
        let written = file.write_all(contents).and_then(|()| {
            if expected_uid == 0 {
                std::os::unix::fs::fchown(&file, Some(0), Some(0))?;
            }
            file.set_permissions(fs::Permissions::from_mode(mode))?;
            file.sync_all()
        });
        commit_temporary(&temporary, path, written)
    }

    pub fn remove_strict_file_below(
        anchor: &Path,
        path: &Path,
        expected_uid: u32,
    ) -> io::Result<bool> {
        let directory = path
            .parent()
            .ok_or_else(|| untrusted(path, "hat keinen Elternordner"))?;
        trusted_directories_below(anchor, directory, expected_uid)?;
        let meta = match fs::symlink_metadata(path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(error),
            Ok(meta) => meta,
        };
        if !meta.file_type().is_file()
            || meta.uid() != expected_uid
            || meta.mode() & FOREIGN_WRITE != 0
            || meta.nlink() != 1
        {
            return Err(untrusted(
                path,
                "Entfernen verweigert: unsichere oder mehrfach verlinkte Datei",
            ));
        }
        fs::remove_file(path)?;
        let _ = sync_directory(path);
        Ok(true)
    }
}

#[cfg(target_os = "linux")]
pub use linux_strict::{
    ensure_strict_directory_below, lock_strict_file_below, read_strict_trusted_below,
    remove_strict_file_below, trusted_directories_below, write_strict_file_below,
};
