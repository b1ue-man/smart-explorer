//! Windows handle-bound DACL and trust verification for system-wide
//! project-protection files and installed hook executables (split from
//! `windows.rs`, plan T1-06, R2-F, Tor 2 T2-13, T2-14).
use std::io;
use std::path::Path;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{CloseHandle, LocalFree, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Security::Authorization::{GetSecurityInfo, SE_FILE_OBJECT};
use windows_sys::Win32::Security::{
    AclSizeInformation, EqualSid, GetAce, GetAclInformation, GetSecurityDescriptorControl,
    WinBuiltinAdministratorsSid, WinLocalSystemSid, ACCESS_ALLOWED_ACE, ACE_HEADER, ACL,
    ACL_SIZE_INFORMATION, DACL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION,
    PSECURITY_DESCRIPTOR, PSID, SECURITY_ATTRIBUTES, SE_DACL_PRESENT, SE_DACL_PROTECTED,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_DIRECTORY,
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_EXECUTE, FILE_FLAG_BACKUP_SEMANTICS,
    FILE_FLAG_OPEN_REPARSE_POINT, FILE_LIST_DIRECTORY, FILE_READ_ATTRIBUTES, FILE_READ_DATA,
    FILE_READ_EA, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_TRAVERSE,
    OPEN_EXISTING, READ_CONTROL, SYNCHRONIZE,
};

use crate::share::platform_exec::exec_account_security::{wide, Sid};

const ACCESS_ALLOWED_ACE_TYPE: u8 = 0;
const ACCESS_DENIED_ACE_TYPE: u8 = 1;

/// Positive allowlist of rights a non-SYSTEM / non-Administrators SID may hold
/// on the protected directory or file (strictly read/traverse/sync only; zero
/// write, append, delete, delete-child, write-EA, write-attr, write-DAC,
/// write-owner, generic-write, generic-all, or maximum-allowed bits).
pub(super) const ALLOWED_NON_ADMIN_MASK: u32 = FILE_READ_DATA
    | FILE_LIST_DIRECTORY
    | FILE_READ_EA
    | FILE_READ_ATTRIBUTES
    | FILE_TRAVERSE
    | READ_CONTROL
    | SYNCHRONIZE;

pub(super) struct GuardHandle(pub(super) HANDLE);

impl GuardHandle {
    pub(super) fn into_raw(self) -> HANDLE {
        let h = self.0;
        std::mem::forget(self);
        h
    }
}

impl Drop for GuardHandle {
    fn drop(&mut self) {
        if !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE {
            unsafe { CloseHandle(self.0) };
        }
    }
}

pub(super) fn untrusted(path: &Path, why: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        format!("{} {why}", path.display()),
    )
}

pub(super) fn open_handle(
    path: &Path,
    access: u32,
    disposition: u32,
    flags: u32,
    attrs: Option<&SECURITY_ATTRIBUTES>,
) -> io::Result<GuardHandle> {
    let name = wide(path);
    let share = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
    let attrs_ptr = attrs.map_or(null(), |a| a as *const _);
    let handle = unsafe {
        CreateFileW(
            name.as_ptr(),
            access,
            share,
            attrs_ptr,
            disposition,
            flags,
            null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    Ok(GuardHandle(handle))
}

pub(super) fn handle_info(handle: HANDLE) -> io::Result<BY_HANDLE_FILE_INFORMATION> {
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    if unsafe { GetFileInformationByHandle(handle, &mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(info)
}

pub(super) fn is_link(info: &BY_HANDLE_FILE_INFORMATION) -> bool {
    info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

pub(super) fn is_dir(info: &BY_HANDLE_FILE_INFORMATION) -> bool {
    info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY != 0
}

/// Verifies owner (SYSTEM or BUILTIN\Administrators) AND protected positive
/// DACL on the already-open `handle` (plan T1-06, R2-F, Tor 2 T2-14).
/// Positively checks EVERY ACE (including inherit-only ACEs).
pub fn verify_handle_owner_and_dacl(path: &Path, handle: HANDLE) -> io::Result<()> {
    verify_handle_dacl_with(path, handle, true, ALLOWED_NON_ADMIN_MASK)
}

/// Platform DACL trust verification for the installed `se` hook binary (Tor 2 T2-13).
pub fn verify_hook_program_trust(path: &Path) -> Result<(), String> {
    if !path.is_absolute() {
        return Err("Pfad ist nicht absolut".into());
    }
    let allowed = ALLOWED_NON_ADMIN_MASK | FILE_EXECUTE;
    let h = open_handle(
        path,
        READ_CONTROL | FILE_READ_ATTRIBUTES,
        OPEN_EXISTING,
        FILE_FLAG_OPEN_REPARSE_POINT,
        None,
    )
    .map_err(|e| format!("nicht lesbar: {e}"))?;
    let info = handle_info(h.0).map_err(|e| format!("Metadaten unlesbar: {e}"))?;
    if is_link(&info) || is_dir(&info) {
        return Err("Pfad ist ein Link oder keine reguläre Datei".into());
    }
    verify_handle_dacl_with(path, h.0, false, allowed).map_err(|e| e.to_string())?;
    let parent = path
        .parent()
        .ok_or_else(|| "Elternordner fehlt".to_string())?;
    let ph = open_handle(
        parent,
        READ_CONTROL | FILE_READ_ATTRIBUTES,
        OPEN_EXISTING,
        FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
        None,
    )
    .map_err(|e| format!("Elternordner unlesbar: {e}"))?;
    let pinfo = handle_info(ph.0).map_err(|e| format!("Eltern-Metadaten unlesbar: {e}"))?;
    if is_link(&pinfo) || !is_dir(&pinfo) {
        return Err("Elternordner ist ein Link oder kein Verzeichnis".into());
    }
    verify_handle_dacl_with(parent, ph.0, false, allowed).map_err(|e| e.to_string())
}

fn verify_handle_dacl_with(
    path: &Path,
    handle: HANDLE,
    require_protected: bool,
    allowed_non_admin_mask: u32,
) -> io::Result<()> {
    let mut owner: PSID = null_mut();
    let mut dacl: *mut ACL = null_mut();
    let mut sd: PSECURITY_DESCRIPTOR = null_mut();
    let status = unsafe {
        GetSecurityInfo(
            handle,
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            &mut owner,
            null_mut(),
            &mut dacl,
            null_mut(),
            &mut sd,
        )
    };
    if status != 0 {
        return Err(io::Error::from_raw_os_error(status as i32));
    }
    let result = check_sd(
        path,
        sd,
        owner,
        dacl,
        require_protected,
        allowed_non_admin_mask,
    );
    if !sd.is_null() {
        unsafe { LocalFree(sd) };
    }
    result
}

fn check_sd(
    path: &Path,
    sd: PSECURITY_DESCRIPTOR,
    owner: PSID,
    dacl: *mut ACL,
    require_protected: bool,
    allowed_non_admin_mask: u32,
) -> io::Result<()> {
    if sd.is_null() || owner.is_null() || dacl.is_null() {
        return Err(untrusted(
            path,
            "hat keinen gültigen Eigentümer oder keine DACL",
        ));
    }
    let sys = Sid::well_known(WinLocalSystemSid)?;
    let admins = Sid::well_known(WinBuiltinAdministratorsSid)?;
    let owner_ok =
        unsafe { EqualSid(owner, sys.as_psid()) != 0 || EqualSid(owner, admins.as_psid()) != 0 };
    if !owner_ok {
        return Err(untrusted(
            path,
            "gehört weder SYSTEM noch den Administratoren",
        ));
    }
    let mut control: u16 = 0;
    let mut revision: u32 = 0;
    if unsafe { GetSecurityDescriptorControl(sd, &mut control, &mut revision) } == 0 {
        return Err(io::Error::last_os_error());
    }
    if control & (SE_DACL_PRESENT as u16) == 0
        || (require_protected && control & (SE_DACL_PROTECTED as u16) == 0)
    {
        return Err(untrusted(
            path,
            "hat keine geschützte DACL (Vererbung nicht gesperrt)",
        ));
    }
    let mut acl_info: ACL_SIZE_INFORMATION = unsafe { std::mem::zeroed() };
    if unsafe {
        GetAclInformation(
            dacl,
            (&mut acl_info as *mut ACL_SIZE_INFORMATION).cast(),
            std::mem::size_of::<ACL_SIZE_INFORMATION>() as u32,
            AclSizeInformation,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    for index in 0..acl_info.AceCount {
        let mut raw = null_mut();
        if unsafe { GetAce(dacl, index, &mut raw) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let header = unsafe { &*(raw as *const ACE_HEADER) };
        match header.AceType {
            ACCESS_DENIED_ACE_TYPE => {}
            ACCESS_ALLOWED_ACE_TYPE => {
                let ace = unsafe { &*(raw as *const ACCESS_ALLOWED_ACE) };
                let sid = &ace.SidStart as *const u32 as PSID;
                let trusted = unsafe {
                    EqualSid(sid, sys.as_psid()) != 0 || EqualSid(sid, admins.as_psid()) != 0
                };
                if !trusted && (ace.Mask & !allowed_non_admin_mask) != 0 {
                    return Err(untrusted(
                        path,
                        "gewährt Nicht-Administratoren unzulässige Schreib- oder Änderungsrechte",
                    ));
                }
            }
            _ => {
                return Err(untrusted(
                    path,
                    "enthält eine nicht sicher bewertbare ACE-Form in der DACL",
                ));
            }
        }
    }
    Ok(())
}
