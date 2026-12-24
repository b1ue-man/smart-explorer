use std::ffi::OsStr;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Threading::{
    CreateProcessW, CREATE_UNICODE_ENVIRONMENT, PROCESS_INFORMATION, STARTUPINFOW,
};

pub(super) struct DaemonLaunchPlan {
    pub(super) application: Vec<u16>,
    pub(super) command_line: Vec<u16>,
    pub(super) environment: Vec<u16>,
    pub(super) inherit_handles: bool,
}

impl DaemonLaunchPlan {
    pub(super) fn build(
        exe: &Path,
        handoff_generation: Option<&str>,
        retiring_generation: Option<&str>,
    ) -> io::Result<Self> {
        Self::build_with_args(
            exe,
            &["--sync-daemon"],
            handoff_generation,
            retiring_generation,
        )
    }

    pub(super) fn build_with_args(
        exe: &Path,
        args: &[&str],
        handoff_generation: Option<&str>,
        retiring_generation: Option<&str>,
    ) -> io::Result<Self> {
        let application = encode_wide_nul(exe.as_os_str(), "daemon executable path")?;
        let mut command_line = quote_windows_arg(exe.as_os_str())?;
        for arg in args {
            command_line.push(b' ' as u16);
            if arg.is_empty() || arg.contains([' ', '\t', '"']) {
                command_line.extend(quote_windows_arg(OsStr::new(arg))?);
            } else {
                for unit in arg.encode_utf16() {
                    if unit == 0 {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidInput,
                            "daemon argument contains NUL",
                        ));
                    }
                    command_line.push(unit);
                }
            }
        }
        command_line.push(0);
        let environment = build_environment_block(handoff_generation, retiring_generation)?;
        Ok(Self {
            application,
            command_line,
            environment,
            inherit_handles: false,
        })
    }
}

fn encode_wide_nul(value: &OsStr, label: &str) -> io::Result<Vec<u16>> {
    let encoded: Vec<u16> = value.encode_wide().collect();
    if encoded.contains(&0) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{label} contains NUL"),
        ));
    }
    let mut out = Vec::with_capacity(encoded.len() + 1);
    out.extend_from_slice(&encoded);
    out.push(0);
    Ok(out)
}

fn quote_windows_arg(arg: &OsStr) -> io::Result<Vec<u16>> {
    let mut out = Vec::new();
    out.push(b'"' as u16);
    let mut backslashes = 0usize;
    for unit in arg.encode_wide() {
        if unit == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "command-line argument contains NUL",
            ));
        }
        if unit == b'\\' as u16 {
            backslashes += 1;
        } else if unit == b'"' as u16 {
            out.extend(std::iter::repeat_n(b'\\' as u16, backslashes * 2 + 1));
            out.push(b'"' as u16);
            backslashes = 0;
        } else {
            out.extend(std::iter::repeat_n(b'\\' as u16, backslashes));
            out.push(unit);
            backslashes = 0;
        }
    }
    out.extend(std::iter::repeat_n(b'\\' as u16, backslashes * 2));
    out.push(b'"' as u16);
    Ok(out)
}

fn build_environment_block(
    handoff_generation: Option<&str>,
    retiring_generation: Option<&str>,
) -> io::Result<Vec<u16>> {
    let mut entries: Vec<(Vec<u16>, Vec<u16>)> = Vec::new();
    for (key, value) in std::env::vars_os() {
        let key_str = key.to_string_lossy();
        if key_str.eq_ignore_ascii_case(super::super::DAEMON_HANDOFF_ENV)
            || key_str.eq_ignore_ascii_case(super::super::DAEMON_RETIRING_GENERATION_ENV)
        {
            continue;
        }
        let key_wide: Vec<u16> = key.encode_wide().collect();
        let val_wide: Vec<u16> = value.encode_wide().collect();
        if key_wide.is_empty()
            || key_wide.contains(&0)
            || key_wide[1..].contains(&(b'=' as u16))
            || val_wide.contains(&0)
        {
            continue;
        }
        entries.push((key_wide, val_wide));
    }
    for (name, maybe_val) in [
        (super::super::DAEMON_HANDOFF_ENV, handoff_generation),
        (
            super::super::DAEMON_RETIRING_GENERATION_ENV,
            retiring_generation,
        ),
    ] {
        if let Some(value) = maybe_val {
            let val_wide: Vec<u16> = value.encode_utf16().collect();
            if val_wide.contains(&0) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("{name} contains NUL"),
                ));
            }
            entries.push((name.encode_utf16().collect(), val_wide));
        }
    }
    let upper_key = |units: &[u16]| -> Vec<u16> {
        units
            .iter()
            .map(|&u| {
                if u <= 0x7f {
                    u16::from((u as u8).to_ascii_uppercase())
                } else {
                    u
                }
            })
            .collect()
    };
    entries.sort_by(|left, right| upper_key(&left.0).cmp(&upper_key(&right.0)));

    let mut block = Vec::new();
    for (key_wide, val_wide) in entries {
        block.extend_from_slice(&key_wide);
        block.push(b'=' as u16);
        block.extend_from_slice(&val_wide);
        block.push(0);
    }
    if block.is_empty() {
        block.push(0);
    }
    block.push(0);
    Ok(block)
}

pub(super) fn spawn_launch_plan(plan: &DaemonLaunchPlan) -> io::Result<()> {
    let try_create = |breakaway: bool| -> io::Result<()> {
        let mut cmd = plan.command_line.clone();
        let mut env = plan.environment.clone();
        let mut startup: STARTUPINFOW = unsafe { std::mem::zeroed() };
        startup.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
        let mut process: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };
        let created = unsafe {
            CreateProcessW(
                plan.application.as_ptr(),
                cmd.as_mut_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                i32::from(plan.inherit_handles),
                crate::host::detached_no_window_flags(breakaway) | CREATE_UNICODE_ENVIRONMENT,
                env.as_mut_ptr().cast(),
                std::ptr::null(),
                &startup,
                &mut process,
            )
        };
        if created == 0 {
            return Err(io::Error::last_os_error());
        }
        if !process.hThread.is_null() && process.hThread != INVALID_HANDLE_VALUE {
            unsafe { CloseHandle(process.hThread) };
        }
        if !process.hProcess.is_null() && process.hProcess != INVALID_HANDLE_VALUE {
            unsafe { CloseHandle(process.hProcess) };
        }
        Ok(())
    };
    try_create(true).or_else(|_| try_create(false))
}
