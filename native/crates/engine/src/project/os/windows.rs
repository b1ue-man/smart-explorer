//! Windows path rules & strictly DACL-verified system-wide project-protection
//! file adapter (plan T1-06, T1-08, R2-F).
//!
//! Reuses `%ProgramData%\Smart Explorer` (`exec_account_config::data_dir`),
//! `CONFIG_SDDL`/`DATA_DIR_SDDL`/`write_trusted` (`exec_account_files`) and
//! `SecurityDescriptor`/`current_user_sid` (`exec_account_security`); DACL
//! checks live in `windows_acl.rs`.
#[path = "windows_acl.rs"]
mod acl;

use std::fs::File;
use std::io::{self, Read};
use std::os::windows::io::FromRawHandle;
use std::path::{Path, PathBuf};

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, HANDLE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateDirectoryW, LockFileEx, UnlockFileEx, FILE_ATTRIBUTE_NORMAL, FILE_FLAG_BACKUP_SEMANTICS,
    FILE_FLAG_OPEN_REPARSE_POINT, FILE_GENERIC_READ, FILE_READ_ATTRIBUTES, LOCKFILE_EXCLUSIVE_LOCK,
    OPEN_ALWAYS, OPEN_EXISTING, READ_CONTROL,
};
use windows_sys::Win32::System::IO::OVERLAPPED;

use crate::share::platform_exec::exec_account_config::data_dir;
use crate::share::platform_exec::exec_account_files::{
    is_not_found, write_trusted, CONFIG_SDDL, DATA_DIR_SDDL,
};
use crate::share::platform_exec::exec_account_security::{
    current_user_sid, wide, SecurityDescriptor,
};

use acl::{handle_info, is_dir, is_link, open_handle, untrusted};
pub use acl::{verify_handle_owner_and_dacl, verify_hook_program_trust};

/// Admin-only SDDL for the dedicated registry write lock file.
const LOCK_SDDL: &str = "O:BAD:P(A;;FA;;;SY)(A;;FA;;;BA)";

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

pub(super) fn is_redirect_link(path: &Path, meta: &std::fs::Metadata) -> bool {
    crate::local_access::metadata_is_link_like(path, meta)
}

pub(super) fn is_missing_path_error(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::NotFound || is_not_found(error)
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
