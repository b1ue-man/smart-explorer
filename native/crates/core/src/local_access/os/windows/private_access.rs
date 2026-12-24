//! Private contents open under the retained directory ancestry. Only a file
//! handle escapes; a synchronous read pin never supplies a watch capability.
use std::{
    ffi::OsStr,
    fs::File,
    io,
    os::windows::fs::{MetadataExt, OpenOptionsExt},
};
use windows_sys::Win32::{
    Foundation::{GENERIC_READ, GENERIC_WRITE},
    Storage::FileSystem::{
        FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES,
        FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, READ_CONTROL, WRITE_DAC,
    },
};

use super::{secure_private_handle, validate_name, DirectoryHandle};

impl DirectoryHandle {
    /// Validate the pinned parent and opened owned object before returning
    /// any contents. The leaf refuses redirects, specials and other hardlinks.
    /// Read-only callers share write and delete so concurrent atomic updates
    /// (`MoveFileExW`) and append logs (`open_private_file_rw`) never collide.
    pub fn open_private_child(&self, name: &OsStr, writable: bool) -> io::Result<File> {
        validate_name(name)?;
        self.secure_private()?;
        let path = self.path().join(name);
        let access = GENERIC_READ
            | FILE_READ_ATTRIBUTES
            | READ_CONTROL
            | WRITE_DAC
            | if writable { GENERIC_WRITE } else { 0 };
        let sharing = if writable {
            FILE_SHARE_READ | FILE_SHARE_WRITE
        } else {
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE
        };
        let probe = match std::fs::OpenOptions::new()
            .access_mode(access)
            .share_mode(sharing)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(&path)
        {
            Ok(file) => file,
            Err(error) if writable => {
                // WOF/filter-backed data reparse files can refuse raw write
                // opens when FILE_FLAG_OPEN_REPARSE_POINT bypasses the filter.
                let Ok(probe) = std::fs::OpenOptions::new()
                    .access_mode(FILE_READ_ATTRIBUTES | READ_CONTROL | WRITE_DAC)
                    .share_mode(sharing)
                    .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
                    .open(&path)
                else {
                    return Err(error);
                };
                if probe.metadata()?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0 {
                    return Err(error);
                }
                probe
            }
            Err(error) => return Err(error),
        };
        secure_private_handle(&probe, false)?;
        if probe.metadata()?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0 {
            return Ok(probe);
        }
        // Data reparse points (WOF, NTFS Dedup, cloud placeholders) passed
        // link/special rejection above; reopen through the filter driver and
        // confirm object identity while `probe` stays open.
        let data_file = std::fs::OpenOptions::new()
            .access_mode(access)
            .share_mode(sharing)
            .open(&path)?;
        if !super::identity::same_object(&probe, &data_file)? {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "private file identity changed while opening data stream",
            ));
        }
        secure_private_handle(&data_file, false)?;
        Ok(data_file)
    }
}
