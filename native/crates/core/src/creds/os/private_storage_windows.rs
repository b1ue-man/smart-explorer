//! Windows private objects reuse the V1 protected-DACL implementation.
use std::fs::File;
use std::io;
use std::path::Path;

pub fn ensure_directory(path: &Path) -> io::Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES,
        FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
    };
    let probe = std::fs::OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path);
    match probe {
        Ok(probe) => {
            let class = crate::local_access::classify_open_file(&probe)?;
            if !probe.metadata()?.is_dir() || class.link_like || class.special {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "private directory must not be a link or special object",
                ));
            }
            crate::local_access::DirectoryHandle::open_root(path)?.secure_private()
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let parent = path
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
                .ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "private directory needs a parent",
                    )
                })?;
            if !parent.exists() {
                ensure_directory(parent)?;
            }
            let name = path.file_name().ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "private directory needs a name",
                )
            })?;
            let root = crate::local_access::DirectoryHandle::open_root(parent)?;
            match root.create_private_child(name) {
                Ok(_) => Ok(()),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                    ensure_directory(path)
                }
                Err(error) => Err(error),
            }
        }
        Err(error) => Err(error),
    }
}

pub fn create_file(path: &Path) -> io::Result<File> {
    let parent = path.parent().ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidInput, "private file needs a parent")
    })?;
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "private file needs a name"))?;
    ensure_directory(parent)?;
    let root = crate::local_access::DirectoryHandle::open_root(parent)?;
    root.secure_private()?;
    root.create_file_new(name)
}

pub fn open_file(path: &Path, writable: bool) -> io::Result<File> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("private file needs a parent"))?;
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::other("private file needs a name"))?;
    let root = crate::local_access::DirectoryHandle::open_root(parent)?;
    root.open_private_child(name, writable)
}

pub fn open_or_create_lock_file(path: &Path) -> io::Result<File> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "private file needs a parent"))?;
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "private file needs a name"))?;
    ensure_directory(parent)?;
    let root = crate::local_access::DirectoryHandle::open_root(parent)?;
    root.secure_private()?;
    root.open_or_create_private_lock(name)
}

pub fn secure(file: &File, directory: bool) -> io::Result<()> {
    crate::local_access::secure_private_handle(file, directory)
}

pub fn sync_directory(_path: &Path) -> io::Result<()> {
    // Win32 has no documented durable directory-flush contract. The private
    // writer flushes the file and uses V1's write-through promotion instead.
    Ok(())
}
