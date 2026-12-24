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
/// `CommandLineToArgvW` rules, including `\r` so downstream line/token splitters
/// cannot split unquoted carriage returns.
pub fn windows_quote_arg(arg: &str) -> String {
    if !arg.is_empty() && !arg.contains([' ', '\t', '\n', '\r', '\u{b}', '"']) {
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

pub(crate) struct ComApartment {
    uninitialize: bool,
}

impl ComApartment {
    pub(crate) fn initialize() -> io::Result<Self> {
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

fn encode_wide_no_nul(
    value: &std::ffi::OsStr,
    allow_empty: bool,
    label: &str,
) -> io::Result<Vec<u16>> {
    use std::os::windows::ffi::OsStrExt;
    let mut units = Vec::new();
    for unit in value.encode_wide() {
        if unit == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{label} contains NUL"),
            ));
        }
        units.push(unit);
    }
    if !allow_empty && units.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{label} is empty"),
        ));
    }
    units.push(0);
    Ok(units)
}

fn encode_elevated_parameters(args: &[String]) -> io::Result<Vec<u16>> {
    for arg in args {
        if arg.contains('\0') {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "elevated argument contains NUL",
            ));
        }
    }
    let parameters = windows_command_line(args);
    if parameters.encode_utf16().count() > MAX_SHELL_EXECUTE_PARAMETERS {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "elevated command exceeds the Windows command-line limit",
        ));
    }
    Ok(wide_nul(&parameters))
}

/// Launches `program` elevated via `ShellExecuteExW` (`"runas"`, `SW_HIDE`),
/// waits for it to finish, and returns its exit code (or `1223` when the user
/// declines the UAC prompt). No intermediate PowerShell wrapper is spawned.
pub fn run_elevated_hidden(program: &Path, args: &[String]) -> io::Result<i32> {
    let file = encode_wide_no_nul(program.as_os_str(), false, "elevated program path")?;
    let parameters = encode_elevated_parameters(args)?;
    let _com = ComApartment::initialize()?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::System::Com::COINIT_MULTITHREADED;

    #[test]
    fn windows_process_quotes_cr_preserves_wide_units_and_rejects_nul() {
        assert_eq!(windows_quote_arg("plain-arg"), "plain-arg");
        assert_eq!(windows_quote_arg(""), "\"\"");
        assert_eq!(windows_quote_arg("line1\rline2"), "\"line1\rline2\"");
        assert_eq!(windows_quote_arg("a b"), "\"a b\"");
        assert_eq!(windows_quote_arg("a\\\""), "\"a\\\\\\\"\"");
        assert_eq!(windows_quote_arg("C:\\dir with space\\"), "\"C:\\dir with space\\\\\"");

        // Unpaired UTF-16 surrogate must survive intact instead of U+FFFD replacement.
        let surrogate_units = [0x0043u16, 0x003A, 0x005C, 0xD800, 0x0061];
        let os_path = OsString::from_wide(&surrogate_units);
        let encoded = encode_wide_no_nul(&os_path, false, "program").unwrap();
        assert_eq!(encoded, [0x0043u16, 0x003A, 0x005C, 0xD800, 0x0061, 0]);

        let with_nul = OsString::from_wide(&[0x0043u16, 0x0000, 0x0061]);
        assert_eq!(
            encode_wide_no_nul(&with_nul, false, "program")
                .unwrap_err()
                .kind(),
            io::ErrorKind::InvalidInput
        );
        assert_eq!(
            run_elevated_hidden(Path::new(""), &[]).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
        assert_eq!(
            run_elevated_hidden(&PathBuf::from(with_nul), &[])
                .unwrap_err()
                .kind(),
            io::ErrorKind::InvalidInput
        );
        assert_eq!(
            run_elevated_hidden(
                Path::new(r"C:\Windows\System32\cmd.exe"),
                &["/c\0ignored".to_string()]
            )
            .unwrap_err()
            .kind(),
            io::ErrorKind::InvalidInput
        );

        // MTA thread must not cause ComApartment::initialize to fail (RPC_E_CHANGED_MODE).
        std::thread::spawn(|| {
            let hr = unsafe { CoInitializeEx(null(), COINIT_MULTITHREADED as u32) };
            assert!(hr >= 0, "MTA init failed: {hr:#x}");
            let apartment = ComApartment::initialize().expect("RPC_E_CHANGED_MODE is accepted");
            assert!(!apartment.uninitialize);
            drop(apartment);
            unsafe { CoUninitialize() };
        })
        .join()
        .unwrap();
    }
}
