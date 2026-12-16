//! Dokany 2.3.1. Inodes never enter bit 63. Keep that bit for the write
//! reservation until CloseFile (not Cleanup: there can still be paging I/O).
use super::super::{host::errors as e, Kind};
use super::{io, metadata, Context, DokanOperations, Result, State};
use crate::mount::os::windows::DokanFileInfo as Info;
use std::ffi::c_void;
use windows_sys::Win32::Foundation::*;

const WRITE: u64 = 1 << 63;
pub(super) const DRIVE: u64 = WRITE - 1;

pub(super) fn operations() -> DokanOperations {
    DokanOperations {
        create_file: Some(open),
        cleanup: Some(cleanup),
        close_file: Some(close),
        read_file: Some(read),
        write_file: Some(write),
        flush_file_buffers: Some(flush),
        get_file_information: Some(metadata::info),
        find_files: Some(metadata::list),
        get_disk_free_space: Some(metadata::space),
        get_volume_information: Some(metadata::volume),
        set_file_time: Some(metadata::time),
        set_file_attributes: Some(metadata::attributes),
        get_file_security: Some(metadata::security),
        set_file_security: Some(metadata::reject_acl),
        move_file: Some(rename),
        delete_directory: Some(delete),
        delete_file: Some(delete),
        set_end_of_file: Some(size),
        set_allocation_size: Some(allocation),
        ..Default::default()
    }
}

fn status(error: io::Error) -> i32 {
    match error.raw_os_error() {
        Some(e::ENOENT) => STATUS_OBJECT_NAME_NOT_FOUND,
        Some(e::EEXIST) => STATUS_OBJECT_NAME_COLLISION,
        Some(e::EROFS | e::EACCES) => STATUS_ACCESS_DENIED,
        Some(e::ENOTEMPTY) => STATUS_DIRECTORY_NOT_EMPTY,
        Some(e::ENOTDIR) => STATUS_NOT_A_DIRECTORY,
        Some(e::ENOSPC) => STATUS_DISK_FULL,
        Some(e::EINVAL) => STATUS_INVALID_PARAMETER,
        Some(e::EBUSY) => STATUS_SHARING_VIOLATION,
        Some(e::EFBIG) => STATUS_FILE_TOO_LARGE,
        _ => STATUS_IO_DEVICE_ERROR,
    }
}

pub(super) fn error(code: i32) -> io::Error {
    io::Error::from_raw_os_error(code)
}

// SAFETY boundary: Dokany owns Info and the pointed-to buffers only for the
// duration of each call. Our boxed global context outlives DokanCloseHandle.
// Never unwind over the ABI. A failed infallible callback revokes the mount.
pub(super) fn call(
    info: *mut Info,
    f: impl FnOnce(&Context, &mut State, &mut Info) -> Result<i32>,
) -> i32 {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let Some(info) = (unsafe { info.as_mut() }) else {
            return STATUS_INVALID_PARAMETER;
        };
        let Some(opts) = (unsafe { info.dokan_options.as_ref() }) else {
            return STATUS_INVALID_PARAMETER;
        };
        let Some(ctx) = (unsafe { (opts.global_context as usize as *const Context).as_ref() })
        else {
            return STATUS_DEVICE_NOT_READY;
        };
        let Ok(mut lock) = ctx.state.lock() else {
            return STATUS_IO_DEVICE_ERROR;
        };
        let Some(s) = lock.as_mut() else {
            return STATUS_DEVICE_NOT_READY;
        };
        f(ctx, s, info).unwrap_or_else(status)
    }))
    .unwrap_or(STATUS_IO_DEVICE_ERROR)
}

pub(super) fn handle(info: &Info) -> Result<u64> {
    let id = info.context & !WRITE;
    if id == 0 {
        return Err(error(e::EBADF));
    }
    Ok(id)
}
pub(super) fn writer(info: &Info) -> Result<u64> {
    if info.context & WRITE == 0 {
        return Err(error(e::EACCES));
    }
    handle(info)
}

fn path(ptr: *const u16, ctx: &Context) -> Result<Option<String>> {
    if ptr.is_null() {
        return Err(error(e::EINVAL));
    }
    let mut n = 0;
    while n < 32768 && unsafe { *ptr.add(n) } != 0 {
        n += 1;
    }
    if n == 32768 {
        return Err(error(e::EINVAL));
    }
    let raw = String::from_utf16(unsafe { std::slice::from_raw_parts(ptr, n) })
        .map_err(|_| error(e::EINVAL))?;
    let raw = raw.trim_matches('\\');
    if raw.is_empty() {
        return Ok(None);
    }
    let (token, tail) = raw.split_once('\\').unwrap_or((raw, ""));
    if !token.eq_ignore_ascii_case(&ctx.token) {
        return Err(error(e::ENOENT));
    }
    if tail.contains([':', '/']) || tail.split('\\').any(|p| matches!(p, "." | "..")) {
        return Err(error(e::EINVAL));
    }
    Ok(Some(tail.into()))
}

unsafe extern "system" fn open(
    name: *const u16,
    _security: *mut c_void,
    access: u32,
    attrs: u32,
    _sharing: u32,
    disp: u32,
    options: u32,
    raw: *mut Info,
) -> i32 {
    call(raw, |ctx, s, info| {
        // FILE_OPEN_BY_FILE_ID, invalid disposition or an unrepresentable creation.
        if options & 0x2000 != 0 || disp > 5 || attrs & (0x400 | 0x4000) != 0 {
            return Err(error(e::EINVAL));
        }
        // Reject inconsistent directory flags *before* inserting any node.
        if options & 1 != 0 && (options & 0x40 != 0 || matches!(disp, 0 | 4 | 5)) {
            return Err(error(e::EINVAL));
        }
        let delete_on_close = options & 0x1000 != 0;
        // Includes DELETE, DELETE_CHILD and MAXIMUM_ALLOWED. Even a CREATE
        // asking only for attributes mutates the namespace.
        let write = access & (GENERIC_WRITE | GENERIC_ALL | 0x0201_0156) != 0
            || delete_on_close
            || disp != 1;
        let Some(path) = path(name, ctx)? else {
            if write || disp != 1 {
                return Err(error(e::EACCES));
            }
            info.is_directory = 1;
            info.context = DRIVE;
            return Ok(0);
        };
        let (parent, leaf, old) =
            s.resolve(&path, !write && info.process_id != ctx.issuer && disp == 1)?;
        if delete_on_close && old.as_ref().is_some_and(|a| a.ino == 1) {
            return Err(error(e::EACCES));
        }
        let existed = old.is_some();
        let attr = match old {
            Some(_) if disp == 2 => return Err(error(e::EEXIST)),
            Some(a) => a,
            None if matches!(disp, 1 | 4) => return Err(error(e::ENOENT)),
            None => {
                let dir = options & 1 != 0;
                s.create(parent, &leaf, if dir { 0o755 } else { 0o644 }, dir)?
            }
        };
        if delete_on_close {
            s.unlink(attr.ino, false)?;
        }
        let dir = attr.kind == Kind::Dir;
        if dir && (options & 0x40 != 0 || matches!(disp, 0 | 4 | 5)) {
            return Ok(STATUS_FILE_IS_A_DIRECTORY);
        }
        if !dir && options & 1 != 0 {
            return Ok(STATUS_NOT_A_DIRECTORY);
        }
        if dir {
            if write {
                s.mutable_dir(attr.ino, true)?
            }
        } else {
            s.acquire(attr.ino, write, existed && matches!(disp, 0 | 4 | 5))?
        }
        info.is_directory = u8::from(dir);
        info.context = attr.ino | if write { WRITE } else { 0 };
        Ok(if existed && matches!(disp, 0 | 3 | 5) {
            STATUS_OBJECT_NAME_COLLISION
        } else {
            0
        })
    })
}

unsafe extern "system" fn cleanup(_: *const u16, raw: *mut Info) {
    call(raw, |_, s, i| {
        if i.delete_pending != 0 && i.context != 0 {
            if let Err(e) = writer(i).and_then(|id| s.unlink(id, true)) {
                s.fault = Some(e.to_string())
            }
        }
        Ok(0)
    });
}
unsafe extern "system" fn close(_: *const u16, raw: *mut Info) {
    call(raw, |_, s, i| {
        if i.context == 0 {
            return Ok(0);
        }
        let id = handle(i)?;
        let write = i.context & WRITE != 0;
        i.context = 0;
        let result = if i.is_directory == 0 {
            s.release(id, write)
        } else if write {
            s.mutable_dir(id, false)
        } else {
            Ok(())
        };
        if let Err(e) = result {
            s.fault = Some(e.to_string())
        }
        Ok(0)
    });
}
unsafe extern "system" fn delete(_: *const u16, raw: *mut Info) -> i32 {
    call(raw, |_, s, i| {
        if i.delete_pending != 0 {
            s.unlink(writer(i)?, false)?
        }
        Ok(0)
    })
}
unsafe extern "system" fn rename(
    _: *const u16,
    to: *const u16,
    replace: i32,
    raw: *mut Info,
) -> i32 {
    call(raw, |ctx, s, i| {
        let dest = path(to, ctx)?.ok_or_else(|| error(e::EACCES))?;
        s.move_to(writer(i)?, &dest, replace != 0)?;
        Ok(0)
    })
}
unsafe extern "system" fn read(
    _: *const u16,
    buf: *mut c_void,
    len: u32,
    count: *mut u32,
    offset: i64,
    raw: *mut Info,
) -> i32 {
    call(raw, |_, s, i| {
        if offset < 0 || count.is_null() || (len != 0 && buf.is_null()) {
            return Err(error(e::EINVAL));
        }
        unsafe { *count = 0 }
        let data = s.read(handle(i)?, offset as u64, len)?;
        if !data.is_empty() {
            if data.len() > len as usize {
                return Err(error(e::EIO));
            }
            unsafe {
                std::ptr::copy_nonoverlapping(data.as_ptr(), buf.cast(), data.len());
                *count = data.len() as u32;
            }
        }
        Ok(0)
    })
}
unsafe extern "system" fn write(
    _: *const u16,
    buf: *const c_void,
    len: u32,
    count: *mut u32,
    offset: i64,
    raw: *mut Info,
) -> i32 {
    call(raw, |_, s, i| {
        if offset < -1 || count.is_null() || (len != 0 && buf.is_null()) {
            return Err(error(e::EINVAL));
        }
        unsafe { *count = 0 }
        let id = writer(i)?;
        let end = s.attr(id)?.size;
        let start = if offset == -1 || i.write_to_end_of_file != 0 {
            end
        } else {
            offset as u64
        };
        let len = if i.paging_io != 0 {
            (len as u64).min(end.saturating_sub(start))
        } else {
            len as u64
        };
        if len != 0 {
            let bytes = unsafe { std::slice::from_raw_parts(buf.cast::<u8>(), len as usize) };
            let written = s.write(id, start, bytes)?;
            unsafe { *count = written }
        }
        Ok(0)
    })
}
unsafe extern "system" fn size(_: *const u16, len: i64, raw: *mut Info) -> i32 {
    call(raw, |_, s, i| {
        let len = u64::try_from(len).map_err(|_| error(e::EINVAL))?;
        s.setattr(writer(i)?, None, Some(len), None)?;
        Ok(0)
    })
}
unsafe extern "system" fn allocation(_: *const u16, len: i64, raw: *mut Info) -> i32 {
    call(raw, |_, s, i| {
        let id = writer(i)?;
        let len = u64::try_from(len).map_err(|_| error(e::EINVAL))?;
        if len < s.attr(id)?.size {
            s.setattr(id, None, Some(len), None)?;
        }
        Ok(0)
    })
}
unsafe extern "system" fn flush(_: *const u16, raw: *mut Info) -> i32 {
    call(raw, |_, s, i| {
        let id = handle(i)?;
        if id != DRIVE {
            s.sync(id)?
        }
        Ok(0)
    })
}
