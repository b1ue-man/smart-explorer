//! Private application objects. Creation sets restrictive mode bits before
//! publication; validation and migration operate on the opened object.
use std::ffi::{CString, OsStr, OsString};
use std::fs::{DirBuilder, File};
use std::io;
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};

fn component(name: &OsStr) -> io::Result<CString> {
    CString::new(name.as_bytes())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "NUL in private path"))
}

fn normalize_lexical(path: &Path) -> io::Result<PathBuf> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()?.join(path)
    };
    let mut names: Vec<OsString> = Vec::new();
    for part in absolute.components() {
        match part {
            Component::Normal(name) => names.push(name.to_os_string()),
            Component::ParentDir => {
                names.pop();
            }
            Component::RootDir | Component::CurDir => {}
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "Unsupported private root",
                ))
            }
        }
    }
    let mut out = PathBuf::from("/");
    for name in names {
        out.push(name);
    }
    Ok(out)
}

/// Resolves only the host/OS base root (such as Android's `/data/data` alias or
/// a symlinked `$HOME`/`$XDG_DATA_HOME`), keeping every application subdirectory
/// in the returned suffix so `openat(..., O_NOFOLLOW)` refuses intermediate links.
fn split_os_anchor(logical: &Path, create: bool) -> io::Result<(PathBuf, Vec<OsString>)> {
    let mut candidates = vec![crate::support_dirs::data_home_path()];
    if let Some(host) = crate::support_dirs::host() {
        candidates.push(host.cache_dir.clone());
    }
    candidates.push(std::env::temp_dir());
    if let Some(home) = crate::support_dirs::home_dir() {
        candidates.push(home);
    }
    for raw_anchor in candidates {
        let Ok(anchor) = normalize_lexical(&raw_anchor) else {
            continue;
        };
        if anchor == Path::new("/") || logical == anchor {
            continue;
        }
        if let Ok(relative) = logical.strip_prefix(&anchor) {
            let suffix: Vec<OsString> = relative
                .components()
                .filter_map(|part| match part {
                    Component::Normal(name) => Some(name.to_os_string()),
                    _ => None,
                })
                .collect();
            if !suffix.is_empty() {
                if create && !anchor.exists() {
                    DirBuilder::new()
                        .recursive(true)
                        .mode(0o700)
                        .create(&anchor)?;
                }
                let canonical = std::fs::canonicalize(&anchor)?;
                return Ok((canonical, suffix));
            }
        }
    }
    let suffix: Vec<OsString> = logical
        .components()
        .filter_map(|part| match part {
            Component::Normal(name) => Some(name.to_os_string()),
            _ => None,
        })
        .collect();
    Ok((PathBuf::from("/"), suffix))
}

fn directory(path: &Path, create: bool) -> io::Result<File> {
    let logical = normalize_lexical(path)?;
    if logical == Path::new("/") {
        return Err(io::Error::other(
            "Filesystem root is not private application storage",
        ));
    }
    if std::fs::symlink_metadata(&logical).is_ok_and(|meta| meta.file_type().is_symlink()) {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Private directory must not be a link",
        ));
    }
    let (canonical_anchor, suffix) = split_os_anchor(&logical, create)?;
    let anchor_names: Vec<OsString> = canonical_anchor
        .components()
        .filter_map(|part| match part {
            Component::Normal(name) => Some(name.to_os_string()),
            _ => None,
        })
        .collect();
    let traversal = libc::O_PATH | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC;
    let readable = libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC;
    // System ancestors may grant search but no listing (Android's data root).
    // Only created private directories and the final private directory need a
    // readable fchmod/fsync handle.
    let fd = unsafe { libc::open(c"/".as_ptr(), traversal) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    let mut parent = unsafe { File::from_raw_fd(fd) };
    for name in &anchor_names {
        let name = component(name)?;
        let fd = unsafe { libc::openat(parent.as_raw_fd(), name.as_ptr(), traversal) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        parent = unsafe { File::from_raw_fd(fd) };
    }
    for (index, name) in suffix.iter().enumerate() {
        let is_final = index + 1 == suffix.len();
        let flags = if is_final { readable } else { traversal };
        let c_name = component(name)?;
        let mut created_here = false;
        let mut fd = unsafe { libc::openat(parent.as_raw_fd(), c_name.as_ptr(), flags) };
        if fd < 0 {
            let error = io::Error::last_os_error();
            if create && error.kind() == io::ErrorKind::NotFound {
                let made = unsafe { libc::mkdirat(parent.as_raw_fd(), c_name.as_ptr(), 0o700) };
                if made == 0 {
                    created_here = true;
                } else if io::Error::last_os_error().kind() != io::ErrorKind::AlreadyExists {
                    return Err(io::Error::last_os_error());
                }
                let reopen_flags = if created_here { readable } else { flags };
                fd = unsafe { libc::openat(parent.as_raw_fd(), c_name.as_ptr(), reopen_flags) };
            } else if matches!(error.raw_os_error(), Some(libc::ELOOP | libc::ENOTDIR)) {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "Private directory must not traverse a link",
                ));
            } else {
                return Err(error);
            }
        }
        if fd < 0 {
            let error = io::Error::last_os_error();
            if matches!(error.raw_os_error(), Some(libc::ELOOP | libc::ENOTDIR)) {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "Private directory must not traverse a link",
                ));
            }
            return Err(error);
        }
        let next = unsafe { File::from_raw_fd(fd) };
        if !next.metadata()?.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Private directory must not traverse a link",
            ));
        }
        if created_here || is_final {
            secure(&next, true)?;
        }
        parent = next;
    }
    Ok(parent)
}

pub fn ensure_directory(path: &Path) -> io::Result<()> {
    directory(path, true).map(drop)
}

pub fn create_file(path: &Path) -> io::Result<File> {
    open_inner(path, true, true, true)
}

pub fn open_file(path: &Path, writable: bool) -> io::Result<File> {
    open_inner(path, writable, false, false)
}

pub fn open_or_create_lock_file(path: &Path) -> io::Result<File> {
    open_inner(path, true, true, false)
}

fn open_inner(path: &Path, writable: bool, create: bool, exclusive: bool) -> io::Result<File> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("Private file needs a parent"))?;
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::other("Private file needs a name"))?;
    let parent = directory(parent, create)?;
    let name = component(name)?;
    let flags = (if writable {
        libc::O_RDWR
    } else {
        libc::O_RDONLY
    }) | libc::O_NOFOLLOW
        | libc::O_CLOEXEC
        | libc::O_NONBLOCK
        | if create { libc::O_CREAT } else { 0 }
        | if exclusive { libc::O_EXCL } else { 0 };
    let fd = unsafe { libc::openat(parent.as_raw_fd(), name.as_ptr(), flags, 0o600) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    let file = unsafe { File::from_raw_fd(fd) };
    secure(&file, false)?;
    crate::local_access::clear_nonblock(&file)?;
    Ok(file)
}

pub fn secure(file: &File, directory: bool) -> io::Result<()> {
    let metadata = file.metadata()?;
    let uid = unsafe { libc::geteuid() };
    let kind_matches = if directory {
        metadata.is_dir()
    } else {
        metadata.is_file() && metadata.nlink() == 1
    };
    if metadata.uid() != uid || !kind_matches {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "private application object has the wrong owner, kind or link count",
        ));
    }
    let mode = if directory { 0o700 } else { 0o600 };
    if metadata.mode() & 0o7777 != mode {
        file.set_permissions(std::fs::Permissions::from_mode(mode))?;
    }
    let verified = file.metadata()?;
    if verified.uid() != uid
        || verified.mode() & 0o7777 != mode
        || (!directory && verified.nlink() != 1)
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "private application permissions could not be retained",
        ));
    }
    Ok(())
}

pub fn sync_directory(path: &Path) -> io::Result<()> {
    directory(path, false)?.sync_all()
}

#[cfg(test)]
#[path = "private_storage_tests.rs"]
mod tests;
