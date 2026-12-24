//! Open without following any redirecting component. Retain only the
//! active source fd, not one descriptor per item in a large introduction.
use std::ffi::CString;
use std::fs::File;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, RawFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

pub(crate) fn identity(file: &File) -> io::Result<(u64, u64)> {
    let meta = file.metadata()?;
    Ok((meta.dev(), meta.ino()))
}

pub(crate) fn open_at(dir: RawFd, path: &Path, flags: i32) -> io::Result<File> {
    let name = CString::new(path.as_os_str().as_bytes())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "NUL in path"))?;
    // SAFETY: name is a live NUL-terminated string; mode is supplied even
    // when the flags do not create a file. Only a fresh fd is adopted.
    let fd = unsafe {
        libc::openat(dir, name.as_ptr(), flags | libc::O_NOFOLLOW | libc::O_CLOEXEC, 0o600)
    };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: openat returned a new, owned descriptor.
    Ok(unsafe { File::from_raw_fd(fd) })
}

pub(crate) fn directory(path: &Path) -> io::Result<File> {
    let flags = libc::O_DIRECTORY | libc::O_PATH;
    let mut parent = open_at(libc::AT_FDCWD, Path::new("."), flags)?;
    for segment in path.components() {
        parent = open_at(parent.as_raw_fd(), Path::new(segment.as_os_str()), flags)?;
    }
    Ok(parent)
}

pub(crate) fn open(path: &Path) -> io::Result<File> {
    let name = path.file_name().ok_or_else(|| io::Error::other("Dateiname fehlt"))?;
    let dir = directory(path.parent().unwrap_or_else(|| Path::new(".")))?;
    // O_NONBLOCK prevents waiting on a FIFO swapped in for a regular file.
    let file = open_at(dir.as_raw_fd(), Path::new(name), libc::O_RDONLY | libc::O_NONBLOCK)?;
    if !file.metadata()?.is_file() {
        return Err(io::Error::other("Keine reguläre Quelldatei"));
    }
    Ok(file)
}
