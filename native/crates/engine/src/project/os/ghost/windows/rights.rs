//! Publication is stricter than ordinary copy. A replacement must have
//! precisely the same owner and DACL as its predecessor, not just its bytes.
use super::{host, tree, Dir};
use crate::share::platform_exec::exec_account_security::default_owner_sid;
use std::{
    ffi::OsStr,
    fs::File,
    io::{self, Result},
    os::windows::io::{AsRawHandle, FromRawHandle},
    ptr::null_mut,
};
use windows_sys::Win32::{Foundation::INVALID_HANDLE_VALUE, Security::*, Storage::FileSystem::*};

fn denied(path: &str, why: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        format!("Ghost: keine sichere Übergabe von {path}: {why}"),
    )
}

fn permissions(path: &str, file: &File) -> Result<Vec<u8>> {
    let want = OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION | GROUP_SECURITY_INFORMATION;
    let mut needed = 0;
    unsafe { GetKernelObjectSecurity(file.as_raw_handle(), want, null_mut(), 0, &mut needed) };
    if needed == 0 {
        return Err(io::Error::last_os_error());
    }
    let mut storage = vec![0u32; (needed as usize).div_ceil(4)];
    let sd = storage.as_mut_ptr().cast();
    let mut owner = null_mut();
    let mut defaulted = 0;
    let mut control = 0;
    let mut revision = 0;
    let mut acl = null_mut();
    let mut present = 0;
    // SAFETY: this is a kernel-produced self-relative descriptor, alive
    // through all accesses to its owner and DACL.
    unsafe {
        if GetKernelObjectSecurity(file.as_raw_handle(), want, sd, needed, &mut needed) == 0
            || GetSecurityDescriptorOwner(sd, &mut owner, &mut defaulted) == 0
            || GetSecurityDescriptorControl(sd, &mut control, &mut revision) == 0
            || GetSecurityDescriptorDacl(sd, &mut present, &mut acl, &mut defaulted) == 0
        {
            return Err(io::Error::last_os_error());
        }
        if owner.is_null() || EqualSid(owner, default_owner_sid()?.as_psid()) == 0 {
            return Err(denied(path, "abweichender Besitzer"));
        }
        if present == 0 || acl.is_null() || control & SE_DACL_PROTECTED != 0 {
            return Err(denied(path, "keine vererbte DACL"));
        }
        for i in 0..(*acl).AceCount as u32 {
            let mut entry = null_mut();
            if GetAce(acl, i, &mut entry) == 0 {
                return Err(io::Error::last_os_error());
            }
            if (*entry.cast::<ACE_HEADER>()).AceFlags as u32 & INHERITED_ACE == 0 {
                return Err(denied(path, "explizite Zugriffsrechte"));
            }
        }
        Ok(std::slice::from_raw_parts(sd.cast(), needed as usize).to_vec())
    }
}

#[derive(PartialEq)]
pub(in crate::project::os) struct Target {
    identity: (u64, u64, i64, i64, i64),
    security: Vec<u8>,
}
pub(in crate::project::os) fn snapshot(path: &str, file: &File) -> Result<Target> {
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    let raw = file.as_raw_handle();
    if unsafe { GetFileInformationByHandle(raw, &mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let mut reasons = Vec::new();
    if info.nNumberOfLinks != 1 {
        reasons.push("Mehrfachlink")
    }
    for (flag, what) in [
        (FILE_ATTRIBUTE_READONLY, "schreibgeschützt"),
        (FILE_ATTRIBUTE_SYSTEM, "Systemdatei"),
        (FILE_ATTRIBUTE_ENCRYPTED, "verschlüsselt"),
        (FILE_ATTRIBUTE_OFFLINE, "offline"),
        (FILE_ATTRIBUTE_REPARSE_POINT, "Reparse-Point"),
        (FILE_ATTRIBUTE_DIRECTORY, "Verzeichnis"),
    ] {
        if info.dwFileAttributes & flag != 0 {
            reasons.push(what)
        }
    }
    // FILE_STREAM_INFO: only one unnamed default data stream is representable.
    let mut streams = [0u64; 128];
    if unsafe {
        GetFileInformationByHandleEx(
            raw,
            FileStreamInfo,
            streams.as_mut_ptr().cast(),
            std::mem::size_of_val(&streams) as u32,
        )
    } == 0
        || streams[0] != (14u64 << 32)
        || unsafe { std::slice::from_raw_parts(streams.as_ptr().add(3).cast::<u16>(), 7) }
            != "::$DATA".encode_utf16().collect::<Vec<_>>().as_slice()
    {
        reasons.push("Zusatzdatenströme oder Streamprüfung fehlgeschlagen")
    }
    if !reasons.is_empty() {
        return Err(denied(path, &reasons.join("; ")));
    }
    let handle = unsafe {
        ReOpenFile(
            raw,
            FILE_WRITE_DATA | DELETE,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            FILE_FLAG_OPEN_REPARSE_POINT,
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(denied(
            path,
            &format!("kein Schreib-/Löschzugriff: {}", io::Error::last_os_error()),
        ));
    }
    drop(unsafe { File::from_raw_handle(handle) });
    Ok(Target {
        identity: host::facts(file)?,
        security: permissions(path, file)?,
    })
}

pub(in crate::project::os) fn check_target(
    path: &str,
    _: &Dir,
    file: &File,
    old: &Target,
) -> Result<()> {
    if snapshot(path, file)? != *old {
        return Err(denied(path, "Ziel inzwischen verändert"));
    }
    Ok(())
}
pub(in crate::project::os) fn prepare(
    path: &str,
    out: &File,
    old: Option<&File>,
    _: &Dir,
    _: u32,
) -> Result<()> {
    if let Some(old) = old {
        if permissions(path, old)? != permissions(path, out)? {
            return Err(denied(path, "Besitzer oder DACL der Stufe abweichend"));
        }
    }
    Ok(())
}

pub(in crate::project::os) fn preflight(root: &Dir, path: &str, existed: bool) -> Result<()> {
    let mut parent = root.clone();
    let mut segments = path.split('/').peekable();
    while let Some(part) = segments.next() {
        tree::component(part)?;
        match parent.entry(OsStr::new(part)) {
            Err(e) if !existed && e.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e),
            Ok(pin) => {
                let actual = host::dos(&pin)?;
                let leaf = std::path::Path::new(&actual).file_name();
                if leaf != Some(OsStr::new(part))
                    || crate::local_access::classify_open_file(&pin)?.link_like
                {
                    return Err(denied(path, "Alias oder Umleitung"));
                }
            }
        }
        if segments.peek().is_none() {
            if !existed {
                return Err(denied(path, "neues Ziel inzwischen vorhanden"));
            }
            snapshot(path, &tree::open(root, path)?)?;
        } else {
            parent = parent.child(OsStr::new(part))?
        }
    }
    Ok(())
}
pub(in crate::project::os) fn make_dir(parent: &Dir, name: &OsStr, _: &str) -> Result<Dir> {
    parent.create_dir(name)
}
