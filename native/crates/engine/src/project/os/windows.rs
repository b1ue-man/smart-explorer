//! Windows path rules & strictly DACL-verified system-wide project-protection
//! file adapter (plan T1-06, T1-08, R2-F).
//!
//! Reuses `%ProgramData%\Smart Explorer` (`exec_account_config::data_dir`),
//! `CONFIG_SDDL`/`DATA_DIR_SDDL`/`write_trusted` (`exec_account_files`) and
//! `Sid`/`SecurityDescriptor`/`current_user_sid` (`exec_account_security`),
//! adding handle-bound positive DACL verification (`SE_DACL_PROTECTED`, allow/
//! deny ACE allowlist, strict non-admin read-only bitmask, no silent repair of
//! existing untrusted directories).
use std::fs::File;
use std::io::{self, Read};
use std::os::windows::io::FromRawHandle;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{
    CloseHandle, LocalFree, ERROR_ALREADY_EXISTS, HANDLE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Security::Authorization::{GetSecurityInfo, SE_FILE_OBJECT};
use windows_sys::Win32::Security::{
    AclSizeInformation, EqualSid, GetAce, GetAclInformation, GetSecurityDescriptorControl,
    WinBuiltinAdministratorsSid, WinLocalSystemSid, ACCESS_ALLOWED_ACE, ACE_HEADER, ACL,
    ACL_SIZE_INFORMATION, DACL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION,
    PSECURITY_DESCRIPTOR, PSID, SE_DACL_PRESENT, SE_DACL_PROTECTED,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateDirectoryW, CreateFileW, GetFileInformationByHandle, LockFileEx, UnlockFileEx,
    BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL,
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_GENERIC_READ, FILE_LIST_DIRECTORY, FILE_READ_ATTRIBUTES, FILE_READ_DATA, FILE_READ_EA,
    FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_TRAVERSE, LOCKFILE_EXCLUSIVE_LOCK,
    OPEN_ALWAYS, OPEN_EXISTING, READ_CONTROL, SYNCHRONIZE,
};
use windows_sys::Win32::System::IO::OVERLAPPED;

use crate::share::platform_exec::exec_account_config::data_dir;
use crate::share::platform_exec::exec_account_files::{
    is_not_found, write_trusted, CONFIG_SDDL, DATA_DIR_SDDL,
};
use crate::share::platform_exec::exec_account_security::{
    current_user_sid, wide, SecurityDescriptor, Sid,
};

/// Admin-only SDDL for the dedicated registry write lock file.
const LOCK_SDDL: &str = "O:BAD:P(A;;FA;;;SY)(A;;FA;;;BA)";
const ACCESS_ALLOWED_ACE_TYPE: u8 = 0;
const ACCESS_DENIED_ACE_TYPE: u8 = 1;
const INHERIT_ONLY_ACE_FLAG: u8 = 0x08;

/// Positive allowlist of rights a non-SYSTEM / non-Administrators SID may hold
/// on the protected directory or file (strictly read/traverse/sync only; zero
/// write, append, delete, delete-child, write-EA, write-attr, write-DAC,
/// write-owner, generic-write, generic-all, or maximum-allowed bits).
const ALLOWED_NON_ADMIN_MASK: u32 = FILE_READ_DATA
    | FILE_LIST_DIRECTORY
    | FILE_READ_EA
    | FILE_READ_ATTRIBUTES
    | FILE_TRAVERSE
    | READ_CONTROL
    | SYNCHRONIZE;

/// Whether names compare without letter case.
pub fn fold_case() -> bool {
    true
}

pub(super) fn executable(_: &std::fs::Metadata) -> u32 {
    0
}

pub(super) fn set_mode(_: &File, _: &std::fs::Metadata, _: u32) -> io::Result<()> {
    Ok(())
}

pub(super) fn flush_parent(dir: &crate::local_access::ConfinedDirectory) -> io::Result<()> {
    dir.confirm_publication_namespace()
}

/// Current OS account identity (`sid:S-1-...`) for project binding checks (plan R2-A).
pub fn current_os_account() -> Result<String, String> {
    let sid = current_user_sid().map_err(|e| format!("Windows-Kontokennung nicht lesbar: {e}"))?;
    let text = sid
        .text()
        .map_err(|e| format!("Windows-SID nicht darstellbar: {e}"))?;
    Ok(format!("sid:{text}"))
}

pub fn system_protected_path() -> Option<PathBuf> {
    data_dir()
        .ok()
        .map(|dir| dir.join("protected-projects.json"))
}

pub(crate) fn system_lock_path() -> Option<PathBuf> {
    data_dir()
        .ok()
        .map(|dir| dir.join(".protected-projects.lock"))
}

pub struct SystemRegistryLock {
    handle: HANDLE,
}

impl Drop for SystemRegistryLock {
    fn drop(&mut self) {
        if !self.handle.is_null() && self.handle != INVALID_HANDLE_VALUE {
            let mut overlapped: OVERLAPPED = unsafe { std::mem::zeroed() };
            unsafe {
                UnlockFileEx(self.handle, 0, u32::MAX, u32::MAX, &mut overlapped);
                CloseHandle(self.handle);
            }
        }
    }
}

struct GuardHandle(HANDLE);

impl GuardHandle {
    fn into_raw(self) -> HANDLE {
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

fn untrusted(path: &Path, why: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        format!("{} {why}", path.display()),
    )
}

fn open_handle(
    path: &Path,
    access: u32,
    disposition: u32,
    flags: u32,
    attrs: Option<&windows_sys::Win32::Security::SECURITY_ATTRIBUTES>,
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

fn handle_info(handle: HANDLE) -> io::Result<BY_HANDLE_FILE_INFORMATION> {
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    if unsafe { GetFileInformationByHandle(handle, &mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(info)
}

fn is_link(info: &BY_HANDLE_FILE_INFORMATION) -> bool {
    info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

fn is_dir(info: &BY_HANDLE_FILE_INFORMATION) -> bool {
    info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY != 0
}

/// Verifies owner (SYSTEM or BUILTIN\Administrators) AND protected positive
/// DACL on the already-open `handle` (plan T1-06, R2-F).
pub fn verify_handle_owner_and_dacl(path: &Path, handle: HANDLE) -> io::Result<()> {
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
    let result = check_sd(path, sd, owner, dacl);
    if !sd.is_null() {
        unsafe { LocalFree(sd) };
    }
    result
}

fn check_sd(path: &Path, sd: PSECURITY_DESCRIPTOR, owner: PSID, dacl: *mut ACL) -> io::Result<()> {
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
    if control & (SE_DACL_PRESENT as u16) == 0 || control & (SE_DACL_PROTECTED as u16) == 0 {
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
        if header.AceFlags & INHERIT_ONLY_ACE_FLAG != 0 {
            continue;
        }
        match header.AceType {
            ACCESS_DENIED_ACE_TYPE => {}
            ACCESS_ALLOWED_ACE_TYPE => {
                let ace = unsafe { &*(raw as *const ACCESS_ALLOWED_ACE) };
                let sid = &ace.SidStart as *const u32 as PSID;
                let trusted = unsafe {
                    EqualSid(sid, sys.as_psid()) != 0 || EqualSid(sid, admins.as_psid()) != 0
                };
                if !trusted && (ace.Mask & !ALLOWED_NON_ADMIN_MASK) != 0 {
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

/// Verifies `%ProgramData%` (not a reparse point) and then strictly verifies
/// `directory` without modifying or repairing it (plan R2-F).
pub fn verify_strict_dir(directory: &Path) -> io::Result<()> {
    let parent = directory
        .parent()
        .ok_or_else(|| untrusted(directory, "hat keinen Elternordner"))?;
    let parent_flags = FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT;
    let parent_h = open_handle(
        parent,
        FILE_READ_ATTRIBUTES,
        OPEN_EXISTING,
        parent_flags,
        None,
    )?;
    let parent_info = handle_info(parent_h.0)?;
    if is_link(&parent_info) || !is_dir(&parent_info) {
        return Err(untrusted(parent, "ist ein Link oder kein Verzeichnis"));
    }
    let dir_h = open_handle(
        directory,
        READ_CONTROL | FILE_READ_ATTRIBUTES,
        OPEN_EXISTING,
        parent_flags,
        None,
    )?;
    let info = handle_info(dir_h.0)?;
    if is_link(&info) || !is_dir(&info) {
        return Err(untrusted(directory, "ist ein Link oder kein Verzeichnis"));
    }
    verify_handle_owner_and_dacl(directory, dir_h.0)
}

/// Strict read of a trusted system file on Windows (`Ok(None)` ONLY after
/// parent verification confirms genuine absence; never repairs on read).
pub fn read_strict_trusted_at(path: &Path, limit: u64) -> io::Result<Option<Vec<u8>>> {
    let directory = path
        .parent()
        .ok_or_else(|| untrusted(path, "hat keinen Elternordner"))?;
    match verify_strict_dir(directory) {
        Err(error) if is_not_found(&error) => {
            // Confirm grandparent itself is not a link before returning Absent.
            let parent = directory
                .parent()
                .ok_or_else(|| untrusted(directory, "hat keinen Elternordner"))?;
            let flags = FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT;
            let parent_h = open_handle(parent, FILE_READ_ATTRIBUTES, OPEN_EXISTING, flags, None)?;
            let parent_info = handle_info(parent_h.0)?;
            if is_link(&parent_info) || !is_dir(&parent_info) {
                return Err(untrusted(parent, "ist ein Link oder kein Verzeichnis"));
            }
            return Ok(None);
        }
        Err(error) => return Err(error),
        Ok(()) => {}
    }
    let handle = match open_handle(
        path,
        FILE_GENERIC_READ | READ_CONTROL | FILE_READ_ATTRIBUTES,
        OPEN_EXISTING,
        FILE_FLAG_OPEN_REPARSE_POINT,
        None,
    ) {
        Err(error) if is_not_found(&error) => return Ok(None),
        other => other?,
    };
    let info = handle_info(handle.0)?;
    if is_link(&info) || is_dir(&info) || info.nNumberOfLinks != 1 {
        return Err(untrusted(
            path,
            "ist ein Link, ein Verzeichnis oder mehrfach verlinkt",
        ));
    }
    verify_handle_owner_and_dacl(path, handle.0)?;
    let file = unsafe { File::from_raw_handle(handle.into_raw().cast()) };
    let mut bytes = Vec::new();
    file.take(limit.saturating_add(1)).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(untrusted(path, "überschreitet das Größenlimit"));
    }
    Ok(Some(bytes))
}

/// Creates a missing `directory` with `DATA_DIR_SDDL`; refuses an already-existing
/// untrusted directory without silently repairing its DACL (plan R2-F).
pub fn ensure_strict_dir_at(directory: &Path) -> io::Result<()> {
    let parent = directory
        .parent()
        .ok_or_else(|| untrusted(directory, "hat keinen Elternordner"))?;
    let flags = FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT;
    let parent_h = open_handle(parent, FILE_READ_ATTRIBUTES, OPEN_EXISTING, flags, None)?;
    let parent_info = handle_info(parent_h.0)?;
    if is_link(&parent_info) || !is_dir(&parent_info) {
        return Err(untrusted(parent, "ist ein Link oder kein Verzeichnis"));
    }
    let descriptor = SecurityDescriptor::from_sddl(DATA_DIR_SDDL)?;
    let attrs = descriptor.attributes(false);
    let name = wide(directory);
    if unsafe { CreateDirectoryW(name.as_ptr(), &attrs) } == 0 {
        let error = io::Error::last_os_error();
        if error.raw_os_error() != Some(ERROR_ALREADY_EXISTS as i32) {
            return Err(error);
        }
    }
    verify_strict_dir(directory)
}

pub fn lock_strict_file_at(lock_path: &Path) -> io::Result<SystemRegistryLock> {
    let directory = lock_path
        .parent()
        .ok_or_else(|| untrusted(lock_path, "hat keinen Elternordner"))?;
    ensure_strict_dir_at(directory)?;
    let descriptor = SecurityDescriptor::from_sddl(LOCK_SDDL)?;
    let attrs = descriptor.attributes(false);
    let handle = open_handle(
        lock_path,
        FILE_GENERIC_READ | READ_CONTROL | FILE_READ_ATTRIBUTES | 0x4000_0000,
        OPEN_ALWAYS,
        FILE_ATTRIBUTE_NORMAL | FILE_FLAG_OPEN_REPARSE_POINT,
        Some(&attrs),
    )?;
    let info = handle_info(handle.0)?;
    if is_link(&info) || is_dir(&info) || info.nNumberOfLinks != 1 {
        return Err(untrusted(
            lock_path,
            "Sperrdatei ist ein Link, ein Verzeichnis oder mehrfach verlinkt",
        ));
    }
    verify_handle_owner_and_dacl(lock_path, handle.0)?;
    let mut overlapped: OVERLAPPED = unsafe { std::mem::zeroed() };
    if unsafe {
        LockFileEx(
            handle.0,
            LOCKFILE_EXCLUSIVE_LOCK,
            0,
            u32::MAX,
            u32::MAX,
            &mut overlapped,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(SystemRegistryLock {
        handle: handle.into_raw(),
    })
}

pub fn remove_strict_trusted_at(path: &Path) -> io::Result<bool> {
    let directory = path
        .parent()
        .ok_or_else(|| untrusted(path, "hat keinen Elternordner"))?;
    verify_strict_dir(directory)?;
    let handle = match open_handle(
        path,
        READ_CONTROL | FILE_READ_ATTRIBUTES,
        OPEN_EXISTING,
        FILE_FLAG_OPEN_REPARSE_POINT,
        None,
    ) {
        Err(error) if is_not_found(&error) => return Ok(false),
        other => other?,
    };
    let info = handle_info(handle.0)?;
    if is_link(&info) || is_dir(&info) || info.nNumberOfLinks != 1 {
        return Err(untrusted(
            path,
            "Entfernen verweigert: unsichere oder mehrfach verlinkte Datei",
        ));
    }
    verify_handle_owner_and_dacl(path, handle.0)?;
    drop(handle);
    std::fs::remove_file(path)?;
    Ok(true)
}

pub(crate) fn read_system_protected(limit: u64) -> io::Result<Option<Vec<u8>>> {
    let path = data_dir()?.join("protected-projects.json");
    read_strict_trusted_at(&path, limit)
}

pub(crate) fn lock_system_protected() -> io::Result<SystemRegistryLock> {
    let path = data_dir()?.join(".protected-projects.lock");
    lock_strict_file_at(&path)
}

pub(crate) fn write_system_protected(bytes: &[u8]) -> io::Result<()> {
    let dir = data_dir()?;
    ensure_strict_dir_at(&dir)?;
    write_trusted(&dir.join("protected-projects.json"), bytes, CONFIG_SDDL)
}

pub(crate) fn remove_system_protected() -> io::Result<bool> {
    let path = data_dir()?.join("protected-projects.json");
    remove_strict_trusted_at(&path)
}
