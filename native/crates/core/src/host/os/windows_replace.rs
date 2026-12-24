//! Replacing a local file on Windows. Below vfs and support_dirs (plan
//! docs/plaene/2026-11-01-idealzustand, D13); vfs re-exports it.
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::Path;

use windows_sys::Win32::Foundation::ERROR_ACCESS_DENIED;
use windows_sys::Win32::Storage::FileSystem::{
    FileRenameInfoEx, GetFileAttributesW, MoveFileExW, SetFileAttributesW,
    SetFileInformationByHandle, DELETE, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_READONLY,
    FILE_FLAG_OPEN_REPARSE_POINT, FILE_RENAME_INFO, FILE_RENAME_INFO_0, FILE_SHARE_DELETE,
    FILE_SHARE_READ, FILE_SHARE_WRITE, INVALID_FILE_ATTRIBUTES, MOVEFILE_REPLACE_EXISTING,
    MOVEFILE_WRITE_THROUGH,
};

const FILE_RENAME_FLAG_REPLACE_IF_EXISTS: u32 = 0x0000_0001;
const FILE_RENAME_FLAG_POSIX_SEMANTICS: u32 = 0x0000_0002;

/// A path as the NUL-terminated wide string the Win32 calls take, normalised
/// like scan roots (verbatim prefix for long paths).
pub fn wide(path: &Path) -> Vec<u16> {
    crate::local_access::normalize_scan_root(path)
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect()
}

fn move_replacing(source: &[u16], destination: &[u16]) -> io::Result<()> {
    // SAFETY: both are NUL-terminated wide strings that outlive the call.
    let ok = unsafe {
        MoveFileExW(
            source.as_ptr(),
            destination.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// Replaces `destination` with `source` using NTFS POSIX rename semantics so
/// concurrent readers holding `FILE_SHARE_DELETE` (e.g. `open_private_file`)
/// do not block atomic replacement with `ERROR_ACCESS_DENIED`.
fn move_replacing_posix(source: &Path, destination_wide_nul: &[u16]) -> io::Result<()> {
    let dst_units = destination_wide_nul.len().saturating_sub(1);
    let dst_bytes = u32::try_from(dst_units.saturating_mul(2))
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "destination path too long"))?;
    let file = std::fs::OpenOptions::new()
        .access_mode(DELETE)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(source)?;
    let name_offset = std::mem::offset_of!(FILE_RENAME_INFO, FileName);
    let total_bytes = name_offset + destination_wide_nul.len().saturating_mul(2);
    let words = total_bytes.div_ceil(std::mem::size_of::<u64>());
    let mut buffer = vec![0u64; words];
    let info = buffer.as_mut_ptr().cast::<FILE_RENAME_INFO>();
    // SAFETY: `buffer` is 8-byte aligned and sized for `FILE_RENAME_INFO` plus
    // all UTF-16 code units of `destination_wide_nul`.
    unsafe {
        (*info).Anonymous = FILE_RENAME_INFO_0 {
            Flags: FILE_RENAME_FLAG_REPLACE_IF_EXISTS | FILE_RENAME_FLAG_POSIX_SEMANTICS,
        };
        (*info).RootDirectory = std::ptr::null_mut();
        (*info).FileNameLength = dst_bytes;
        let dst_ptr = buffer.as_mut_ptr().cast::<u8>().add(name_offset).cast::<u16>();
        std::ptr::copy_nonoverlapping(
            destination_wide_nul.as_ptr(),
            dst_ptr,
            destination_wide_nul.len(),
        );
        let ok = SetFileInformationByHandle(
            file.as_raw_handle(),
            FileRenameInfoEx,
            buffer.as_ptr().cast(),
            total_bytes as u32,
        );
        if ok == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }
}

/// Atomically replace `destination` (a regular file the caller checked) with
/// `source`, written through to disk. Windows refuses to replace a read-only
/// file or a file held open by a `FILE_SHARE_DELETE` reader via `MoveFileExW`:
/// handle both cleanly without weakening directory rejection.
pub fn replace_file(source: &Path, destination: &Path) -> io::Result<()> {
    let source_wide = wide(source);
    let destination_wide = wide(destination);
    let error = match move_replacing(&source_wide, &destination_wide) {
        Ok(()) => return Ok(()),
        Err(error) => error,
    };
    if error.raw_os_error() != Some(ERROR_ACCESS_DENIED as i32) {
        return Err(error);
    }
    // SAFETY: NUL-terminated wide string that outlives the call.
    let attributes = unsafe { GetFileAttributesW(destination_wide.as_ptr()) };
    if attributes == INVALID_FILE_ATTRIBUTES || attributes & FILE_ATTRIBUTE_DIRECTORY != 0 {
        return Err(error);
    }
    if attributes & FILE_ATTRIBUTE_READONLY == 0 {
        return move_replacing_posix(source, &destination_wide).map_err(|_| error);
    }
    // SAFETY: as above.
    if unsafe {
        SetFileAttributesW(
            destination_wide.as_ptr(),
            attributes & !FILE_ATTRIBUTE_READONLY,
        )
    } == 0
    {
        return Err(error);
    }
    if let Err(retry) = move_replacing(&source_wide, &destination_wide)
        .or_else(|_| move_replacing_posix(source, &destination_wide))
    {
        // SAFETY: as above; best effort to leave the old file as it was.
        unsafe { SetFileAttributesW(destination_wide.as_ptr(), attributes) };
        return Err(retry);
    }
    // SAFETY: as above. The content is published; the attribute is metadata
    // and a failure to set it is not a failed replacement.
    unsafe {
        let published = GetFileAttributesW(destination_wide.as_ptr());
        if published != INVALID_FILE_ATTRIBUTES {
            SetFileAttributesW(
                destination_wide.as_ptr(),
                published | FILE_ATTRIBUTE_READONLY,
            );
        }
    }
    Ok(())
}
