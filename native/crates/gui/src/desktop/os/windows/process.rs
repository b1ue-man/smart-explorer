//! Processes of se Desktop on Windows (DSK-M3, C5.5, C5.7): the shell starts
//! detached from its caller, a surface starts with pipes for its channel, and
//! a process is ended by PID only after `QueryFullProcessImageNameW` named
//! the expected program on the same handle (no PID-reuse race).
use std::ffi::OsString;
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, PoisonError};

use windows_sys::Win32::Foundation::{
    CloseHandle, GetHandleInformation, SetHandleInformation, HANDLE, HANDLE_FLAG_INHERIT,
    INVALID_HANDLE_VALUE, STILL_ACTIVE,
};
use windows_sys::Win32::System::Threading::{
    GetExitCodeProcess, OpenProcess, QueryFullProcessImageNameW, TerminateProcess,
    CREATE_NO_WINDOW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
};

/// Exit code given to a process ended by force.
const KILLED: u32 = 1;

static STD_HANDLE_SPAWN_LOCK: Mutex<()> = Mutex::new(());

/// Starts `exe args` detached from the caller: no console, its own process
/// group, null standard streams. Any inheritable standard handles are made
/// non-inheritable only for the duration of `spawn()` under a lock and then
/// restored via RAII so process-wide handle flags are never permanently mutated.
pub fn spawn_detached(exe: &Path, args: &[&str]) -> io::Result<Child> {
    let _serial = STD_HANDLE_SPAWN_LOCK
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let _restore = StdHandleInheritanceGuard::suppress_temporarily()?;
    Command::new(exe)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(crate::host::detached_no_window_flags(false))
        .spawn()
}

/// Starts a surface with stdin/stdout as its channel to the shell.
pub fn spawn_piped(exe: &Path, args: &[String]) -> io::Result<Child> {
    Command::new(exe)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
}

struct ProcessHandle(HANDLE);

impl ProcessHandle {
    fn open(pid: u32, access: u32) -> Option<ProcessHandle> {
        if pid == 0 {
            return None;
        }
        let handle = unsafe { OpenProcess(access, 0, pid) };
        (!handle.is_null()).then_some(ProcessHandle(handle))
    }

    fn image(&self) -> Option<PathBuf> {
        let mut buffer = vec![0u16; 32_768];
        let mut size = buffer.len() as u32;
        let ok = unsafe {
            QueryFullProcessImageNameW(self.0, PROCESS_NAME_WIN32, buffer.as_mut_ptr(), &mut size)
        };
        if ok == 0 {
            return None;
        }
        buffer.truncate(size as usize);
        Some(PathBuf::from(OsString::from_wide(&buffer)))
    }

    fn running(&self) -> bool {
        let mut code = 0u32;
        let ok = unsafe { GetExitCodeProcess(self.0, &mut code) };
        ok != 0 && code == STILL_ACTIVE as u32
    }
}

impl Drop for ProcessHandle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

fn normalized(path: &Path) -> String {
    let text = path.to_string_lossy().replace('/', "\\");
    text.strip_prefix(r"\\?\").unwrap_or(&text).to_lowercase()
}

/// Whether the image `found` is the program `expected` (case-insensitive,
/// with or without the `\\?\` prefix of a canonical path).
pub fn same_image(found: &Path, expected: &Path) -> bool {
    let found = normalized(found);
    if found == normalized(expected) {
        return true;
    }
    std::fs::canonicalize(expected).is_ok_and(|canonical| found == normalized(&canonical))
}

/// The process `pid` runs and its image is `expected`.
pub fn alive_with_image(pid: u32, expected: &Path) -> bool {
    ProcessHandle::open(pid, PROCESS_QUERY_LIMITED_INFORMATION).is_some_and(|process| {
        process.running()
            && process
                .image()
                .is_some_and(|image| same_image(&image, expected))
    })
}

/// Ends `pid` only when its image is `expected`; `Ok(false)` when the process
/// is gone or runs another program.
pub fn terminate_checked(pid: u32, expected: &Path) -> io::Result<bool> {
    let Some(process) =
        ProcessHandle::open(pid, PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE)
    else {
        return Ok(false);
    };
    let matches = process.running()
        && process
            .image()
            .is_some_and(|image| same_image(&image, expected));
    if !matches {
        return Ok(false);
    }
    if unsafe { TerminateProcess(process.0, KILLED) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(true)
}

struct StdHandleInheritanceGuard {
    restore: Vec<HANDLE>,
}

impl StdHandleInheritanceGuard {
    fn suppress_temporarily() -> io::Result<Self> {
        let mut guard = Self {
            restore: Vec::with_capacity(3),
        };
        for handle in [
            io::stdin().as_raw_handle(),
            io::stdout().as_raw_handle(),
            io::stderr().as_raw_handle(),
        ] {
            if handle.is_null() || handle == INVALID_HANDLE_VALUE || guard.restore.contains(&handle)
            {
                continue;
            }
            let mut flags: u32 = 0;
            if unsafe { GetHandleInformation(handle, &mut flags) } == 0 {
                // Console pseudo-handles or unbound GUI handles cannot report
                // kernel handle flags and are not inherited across CreateProcessW.
                continue;
            }
            if (flags & HANDLE_FLAG_INHERIT) != 0 {
                if unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0) } == 0 {
                    return Err(io::Error::last_os_error());
                }
                guard.restore.push(handle);
            }
        }
        Ok(guard)
    }
}

impl Drop for StdHandleInheritanceGuard {
    fn drop(&mut self) {
        for &handle in &self.restore {
            unsafe {
                let _ = SetHandleInformation(handle, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temporary_std_handle_suppression_restores_original_inheritance_flags() {
        let handle = io::stderr().as_raw_handle();
        let mut before: u32 = 0;
        let queryable = !handle.is_null()
            && handle != INVALID_HANDLE_VALUE
            && unsafe { GetHandleInformation(handle, &mut before) } != 0;
        {
            let _guard = StdHandleInheritanceGuard::suppress_temporarily()
                .expect("suppress standard handle inheritance");
            if queryable {
                let mut during: u32 = 0;
                assert_ne!(unsafe { GetHandleInformation(handle, &mut during) }, 0);
                assert_eq!(during & HANDLE_FLAG_INHERIT, 0);
            }
        }
        if queryable {
            let mut after: u32 = 0;
            assert_ne!(unsafe { GetHandleInformation(handle, &mut after) }, 0);
            assert_eq!(after & HANDLE_FLAG_INHERIT, before & HANDLE_FLAG_INHERIT);
        }
    }
}
