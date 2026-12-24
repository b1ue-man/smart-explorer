//! Windows source and directory identity, without following a junction.
use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::Path;

use windows_sys::Win32::Storage::FileSystem::{
    GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION, FILE_FLAG_BACKUP_SEMANTICS,
    FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ, FILE_SHARE_WRITE,
};

pub(crate) fn identity(file: &File) -> io::Result<(u64, u64)> {
    let mut info = std::mem::MaybeUninit::<BY_HANDLE_FILE_INFORMATION>::uninit();
    // SAFETY: file owns the handle, info is writable and read only on success.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle() as _, info.as_mut_ptr()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: GetFileInformationByHandle initialized the entire struct.
    let info = unsafe { info.assume_init() };
    Ok((u64::from(info.dwVolumeSerialNumber),
        (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow)))
}

/// Pin ancestors without FILE_SHARE_DELETE so a renamed parent cannot
/// redirect a later MoveFileExW or Zone.Identifier write.
pub(crate) fn directory(path: &Path) -> io::Result<Vec<File>> {
    walk(path, false)
}

pub(crate) fn ensure_directory(path: &Path) -> io::Result<()> {
    walk(path, true).map(drop)
}

fn walk(path: &Path, create: bool) -> io::Result<Vec<File>> {
    let mut pins = Vec::new();
    let ancestors: Vec<_> = path.ancestors().filter(|p| !p.as_os_str().is_empty()).collect();
    for dir in ancestors.into_iter().rev() {
        let pin = || OpenOptions::new()
            .access_mode(0x80) // FILE_READ_ATTRIBUTES
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(dir);
        let handle = match pin() {
            Ok(handle) => handle,
            Err(error) if create && error.kind() == io::ErrorKind::NotFound => {
                if let Err(error) = std::fs::create_dir(dir) {
                    if error.kind() != io::ErrorKind::AlreadyExists {
                        return Err(error);
                    }
                }
                pin()?
            }
            Err(error) => return Err(error),
        };
        let meta = handle.metadata()?;
        if !meta.is_dir() || crate::local_access::metadata_is_link_like(dir, &meta) {
            return Err(io::Error::other("Verzeichnis ist ein Link oder keine Verzeichnisdatei"));
        }
        pins.push(handle);
    }
    Ok(pins)
}

pub(crate) fn open(path: &Path) -> io::Result<File> {
    let _pins = directory(path.parent().unwrap_or_else(|| Path::new(".")))?;
    let handle = OpenOptions::new().read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(path)?;
    let meta = handle.metadata()?;
    if !meta.is_file() || crate::local_access::metadata_is_link_like(path, &meta) {
        return Err(io::Error::other("Keine reguläre Quelldatei"));
    }
    // Keep cloud data reparse points readable by their filesystem provider.
    use std::os::windows::fs::MetadataExt;
    if meta.file_attributes() & 0x400 != 0 {
        let hydrated = File::open(path)?;
        if identity(&hydrated)? != identity(&handle)? {
            return Err(io::Error::other("Geänderte Quelldatei"));
        }
        return Ok(hydrated);
    }
    Ok(handle)
}
