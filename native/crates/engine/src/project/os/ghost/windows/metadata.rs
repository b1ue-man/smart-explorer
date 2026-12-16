//! Dokany answers for the synthetic drive root and the authenticated epoch.
use super::super::{host::errors as e, Attr, Kind};
use super::callbacks::{call, error, handle, writer, DRIVE};
use crate::mount::os::windows::DokanFileInfo as Info;
use std::{
    ffi::c_void,
    mem::zeroed,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::{Foundation::*, Storage::FileSystem::*};

const EPOCH: u64 = 116444736000000000;

pub(super) fn root_index(serial: u32) -> u64 {
    u64::from(serial) << 32 | 1
}

fn timestamp(time: SystemTime) -> FILETIME {
    let ticks = time
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
        / 100
        + EPOCH as u128;
    FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    }
}
fn flags(attr: &Attr) -> u32 {
    if attr.kind == Kind::Dir {
        FILE_ATTRIBUTE_DIRECTORY
    } else if attr.perm & 0o222 == 0 {
        FILE_ATTRIBUTE_READONLY
    } else {
        FILE_ATTRIBUTE_NORMAL
    }
}

pub(super) unsafe extern "system" fn info(
    _: *const u16,
    out: *mut BY_HANDLE_FILE_INFORMATION,
    raw: *mut Info,
) -> i32 {
    call(raw, |ctx, s, i| {
        let id = handle(i)?;
        let a = s.attr(if id == DRIVE { 1 } else { id })?;
        let ft = timestamp(a.modified);
        let index = if id == 1 { root_index(ctx.serial) } else { id };
        let data = BY_HANDLE_FILE_INFORMATION {
            dwFileAttributes: flags(&a),
            ftCreationTime: ft,
            ftLastAccessTime: ft,
            ftLastWriteTime: ft,
            dwVolumeSerialNumber: ctx.serial,
            nFileSizeHigh: (a.size >> 32) as u32,
            nFileSizeLow: a.size as u32,
            nNumberOfLinks: 1,
            nFileIndexHigh: (index >> 32) as u32,
            nFileIndexLow: index as u32,
        };
        *unsafe { out.as_mut() }.ok_or_else(|| error(e::EINVAL))? = data;
        Ok(0)
    })
}

type Fill = unsafe extern "system" fn(*mut WIN32_FIND_DATAW, *mut Info) -> i32;
pub(super) unsafe extern "system" fn list(_: *const u16, fill: Fill, raw: *mut Info) -> i32 {
    call(raw, |ctx, s, i| {
        let id = handle(i)?;
        let items = if id == DRIVE {
            vec![(ctx.token.clone(), s.attr(1)?)]
        } else {
            s.list(id)?
        };
        for (name, mut a) in items {
            if name == "." || name == ".." {
                continue;
            }
            if matches!(a.kind, Kind::Link(_)) {
                if i.process_id == ctx.issuer || !s.link_allowed(a.ino) {
                    continue;
                }
                let Ok(target) = s.link_target(a.ino) else {
                    continue;
                };
                a = target;
                a.perm &= !0o222;
            }
            let mut item: WIN32_FIND_DATAW = unsafe { zeroed() };
            item.dwFileAttributes = flags(&a);
            item.nFileSizeHigh = (a.size >> 32) as u32;
            item.nFileSizeLow = a.size as u32;
            item.ftLastWriteTime = timestamp(a.modified);
            item.ftCreationTime = item.ftLastWriteTime;
            item.ftLastAccessTime = item.ftLastWriteTime;
            let name: Vec<_> = name.encode_utf16().collect();
            if name.len() >= item.cFileName.len() {
                return Err(error(e::EINVAL));
            }
            item.cFileName[..name.len()].copy_from_slice(&name);
            if unsafe { fill(&mut item, i) } != 0 {
                return Ok(STATUS_BUFFER_OVERFLOW);
            }
        }
        Ok(0)
    })
}

pub(super) unsafe extern "system" fn space(
    available: *mut u64,
    total: *mut u64,
    free: *mut u64,
    raw: *mut Info,
) -> i32 {
    call(raw, |ctx, _, _| {
        if unsafe { GetDiskFreeSpaceExW(ctx.home.as_ptr(), available, total, free) } == 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(0)
    })
}

pub(super) unsafe extern "system" fn volume(
    name: *mut u16,
    n: u32,
    serial: *mut u32,
    max: *mut u32,
    flags: *mut u32,
    fs: *mut u16,
    m: u32,
    raw: *mut Info,
) -> i32 {
    call(raw, |ctx, _, _| {
        for (ptr, len, text) in [(name, n, "SE Ghost"), (fs, m, "SEGhost")] {
            let units: Vec<_> = text.encode_utf16().chain([0]).collect();
            if ptr.is_null() || units.len() > len as usize {
                return Ok(STATUS_BUFFER_TOO_SMALL);
            }
            unsafe { std::ptr::copy_nonoverlapping(units.as_ptr(), ptr, units.len()) }
        }
        unsafe {
            *serial.as_mut().ok_or_else(|| error(e::EINVAL))? = ctx.serial;
            *max.as_mut().ok_or_else(|| error(e::EINVAL))? = 255;
            *flags.as_mut().ok_or_else(|| error(e::EINVAL))? = 0x6; // Unicode, case preserving
        }
        Ok(0)
    })
}

pub(super) unsafe extern "system" fn time(
    _: *const u16,
    _: *const FILETIME,
    _: *const FILETIME,
    write: *const FILETIME,
    raw: *mut Info,
) -> i32 {
    call(raw, |_, s, i| {
        if let Some(t) = unsafe { write.as_ref() } {
            let ticks = u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime);
            if ticks != 0 && ticks != u64::MAX {
                let d = ticks.checked_sub(EPOCH).ok_or_else(|| error(e::EINVAL))?;
                let dt = Duration::new(d / 10000000, (d % 10000000) as u32 * 100);
                s.setattr(writer(i)?, None, None, Some(UNIX_EPOCH + dt))?;
            }
        }
        Ok(0)
    })
}
pub(super) unsafe extern "system" fn attributes(_: *const u16, flags: u32, raw: *mut Info) -> i32 {
    call(raw, |_, _, i| {
        writer(i)?;
        if flags & !(FILE_ATTRIBUTE_NORMAL | FILE_ATTRIBUTE_ARCHIVE | FILE_ATTRIBUTE_DIRECTORY) != 0
        {
            return Ok(STATUS_NOT_SUPPORTED);
        }
        Ok(0)
    })
}
pub(super) unsafe extern "system" fn security(
    _: *const u16,
    _: *mut u32,
    out: *mut c_void,
    len: u32,
    needed: *mut u32,
    raw: *mut Info,
) -> i32 {
    call(raw, |ctx, _, _| {
        *unsafe { needed.as_mut() }.ok_or_else(|| error(e::EINVAL))? = ctx.descriptor.len() as u32;
        if out.is_null() || (len as usize) < ctx.descriptor.len() {
            return Ok(STATUS_BUFFER_OVERFLOW);
        }
        unsafe {
            std::ptr::copy_nonoverlapping(ctx.descriptor.as_ptr(), out.cast(), ctx.descriptor.len())
        }
        Ok(0)
    })
}
pub(super) unsafe extern "system" fn reject_acl(
    _: *const u16,
    _: *mut u32,
    _: *mut c_void,
    _: u32,
    _: *mut Info,
) -> i32 {
    STATUS_ACCESS_DENIED
}
