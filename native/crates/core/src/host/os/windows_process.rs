//! Windows child-process and UAC helpers that prevent visible console windows.
//!
//! Microsoft Learn ("Process Creation Flags"): `CREATE_NO_WINDOW` is ignored
//! when combined with `DETACHED_PROCESS` or `CREATE_NEW_CONSOLE`. Use
//! `CREATE_NO_WINDOW` (optionally with `CREATE_NEW_PROCESS_GROUP` and
//! `CREATE_BREAKAWAY_FROM_JOB`) so console binaries never flash a console or
//! trigger Windows 11's default-terminal handoff, and prefer the GUI-subsystem
//! sibling (`Smart Explorer.exe`) for UAC `ShellExecuteExW("runas")` launches.
use std::io;
use std::mem::{size_of, zeroed};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_CANCELLED, WAIT_OBJECT_0};
use windows_sys::Win32::System::Com::{
    CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
};
use windows_sys::Win32::System::Threading::{
    GetExitCodeProcess, WaitForSingleObject, CREATE_BREAKAWAY_FROM_JOB, CREATE_NEW_PROCESS_GROUP,
    CREATE_NO_WINDOW, INFINITE,
};
use windows_sys::Win32::UI::Shell::{
    ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS,
    SHELLEXECUTEINFOW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

/// `RPC_E_CHANGED_MODE`: COM is already initialized on this thread in another
/// apartment model, so we must neither fail nor call `CoUninitialize`.
const RPC_E_CHANGED_MODE: i32 = -2_147_417_850; // 0x8001_0106
const MAX_SHELL_EXECUTE_PARAMETERS: usize = 32_000;

/// Applies `CREATE_NO_WINDOW` to `command` so Windows creates no console
/// window and never delegates to Windows Terminal.
pub fn hide_console(command: &mut Command) {
    command.creation_flags(CREATE_NO_WINDOW);
}

/// Creation flags for a detached background child without a visible console.
/// Never combines `DETACHED_PROCESS` with `CREATE_NO_WINDOW` (Windows ignores
/// `CREATE_NO_WINDOW` when `DETACHED_PROCESS` is set).
pub fn detached_no_window_flags(breakaway: bool) -> u32 {
    let base = CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP;
    if breakaway {
        base | CREATE_BREAKAWAY_FROM_JOB
    } else {
        base
    }
}

/// Returns the GUI-subsystem executable (`Smart Explorer.exe` or
/// `smart_explorer.exe`) in the same folder as `exe`, or `exe` itself when it
/// already is one of those GUI binaries.
pub fn windows_gui_sibling(exe: &Path) -> Option<PathBuf> {
    let name = exe.file_name().and_then(|value| value.to_str())?;
    if name.eq_ignore_ascii_case("Smart Explorer.exe")
        || name.eq_ignore_ascii_case("smart_explorer.exe")
    {
        return exe.is_file().then(|| exe.to_path_buf());
    }
    ["Smart Explorer.exe", "smart_explorer.exe"]
        .into_iter()
        .map(|candidate| exe.with_file_name(candidate))
        .find(|candidate| candidate.is_file())
}

/// Quotes one Win32 command-line argument according to Microsoft's C runtime
/// `CommandLineToArgvW` rules.
pub fn windows_quote_arg(arg: &str) -> String {
    if !arg.is_empty() && !arg.contains([' ', '\t', '\n', '\u{b}', '"']) {
        return arg.to_string();
    }
    let mut out = String::from("\"");
    let mut backslashes = 0usize;
    for ch in arg.chars() {
        match ch {
            '\\' => backslashes += 1,
            '"' => {
                out.extend(std::iter::repeat_n('\\', backslashes * 2 + 1));
                out.push('"');
                backslashes = 0;
            }
            other => {
                out.extend(std::iter::repeat_n('\\', backslashes));
                out.push(other);
                backslashes = 0;
            }
        }
    }
    out.extend(std::iter::repeat_n('\\', backslashes * 2));
    out.push('"');
    out
}

/// Joins `args` into one Win32 parameter string for `ShellExecuteExW`.
pub fn windows_command_line(args: &[String]) -> String {
    args.iter()
        .map(|arg| windows_quote_arg(arg))
        .collect::<Vec<_>>()
        .join(" ")
}

struct ComApartment {
    uninitialize: bool,
}

impl ComApartment {
    fn initialize() -> io::Result<Self> {
        // SAFETY: STA COM initialization for ShellExecuteExW on this thread.
        let hr = unsafe {
            CoInitializeEx(
                null(),
                (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
            )
        };
        if hr == RPC_E_CHANGED_MODE {
            return Ok(Self {
                uninitialize: false,
            });
        }
        if hr < 0 {
            return Err(io::Error::other(format!("COM for UAC failed: {hr:#x}")));
        }
        Ok(Self { uninitialize: true })
    }
}

impl Drop for ComApartment {
    fn drop(&mut self) {
        if self.uninitialize {
            // SAFETY: pairs the successful CoInitializeEx in `initialize`.
            unsafe { CoUninitialize() };
        }
    }
}

fn wide_nul(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

/// Launches `program` elevated via `ShellExecuteExW` (`"runas"`, `SW_HIDE`),
/// waits for it to finish, and returns its exit code (or `1223` when the user
/// declines the UAC prompt). No intermediate PowerShell wrapper is spawned.
pub fn run_elevated_hidden(program: &Path, args: &[String]) -> io::Result<i32> {
    let _com = ComApartment::initialize()?;
    let parameters = windows_command_line(args);
    if parameters.encode_utf16().count() > MAX_SHELL_EXECUTE_PARAMETERS {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "elevated command exceeds the Windows command-line limit",
        ));
    }
    let file = wide_nul(&program.to_string_lossy());
    let parameters = wide_nul(&parameters);
    let verb = wide_nul("runas");
    // SAFETY: zeroed Win32 struct whose wide-string pointers outlive the call.
    let mut execute: SHELLEXECUTEINFOW = unsafe { zeroed() };
    execute.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
    execute.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
    execute.hwnd = null_mut();
    execute.lpVerb = verb.as_ptr();
    execute.lpFile = file.as_ptr();
    execute.lpParameters = parameters.as_ptr();
    execute.lpDirectory = null();
    execute.nShow = SW_HIDE;
    if unsafe { ShellExecuteExW(&mut execute) } == 0 {
        let code = unsafe { GetLastError() };
        if code == ERROR_CANCELLED {
            return Ok(ERROR_CANCELLED as i32);
        }
        return Err(io::Error::from_raw_os_error(code as i32));
    }
    if execute.hProcess.is_null() {
        return Err(io::Error::other(
            "Windows returned no elevated process handle",
        ));
    }
    let waited = unsafe { WaitForSingleObject(execute.hProcess, INFINITE) };
    let mut exit_code = 1u32;
    let read = unsafe { GetExitCodeProcess(execute.hProcess, &mut exit_code) };
    unsafe { CloseHandle(execute.hProcess) };
    if waited != WAIT_OBJECT_0 || read == 0 {
        return Err(io::Error::other("elevated process exit code unavailable"));
    }
    Ok(exit_code as i32)
}
