//! Single-command AppContainer boundary for a private Ghost mount.
//! No persistent package registration/profile and no capability SIDs.
use super::exec_account_security::{wide, Sid};
use super::exec_handles::{AttributeList, OwnedHandle};
use super::exec_job_object::{create_job, terminate_job};
use std::io::{self, Result};
use std::mem::{size_of, size_of_val, zeroed};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::*,
    Security::{Isolation::DeriveAppContainerSidFromAppContainerName, *},
    System::{Console::*, Threading::*},
};

pub(crate) fn package(name: &str) -> Result<Sid> {
    let mut raw = null_mut();
    let hr = unsafe { DeriveAppContainerSidFromAppContainerName(wide(name).as_ptr(), &mut raw) };
    if hr < 0 {
        return Err(io::Error::from_raw_os_error(hr));
    }
    let sid = unsafe { Sid::copy_from(raw) };
    unsafe { FreeSid(raw) };
    sid
}

fn inherit(stream: STD_HANDLE) -> Result<OwnedHandle> {
    let mut handle = null_mut();
    unsafe {
        let me = GetCurrentProcess();
        if DuplicateHandle(
            me,
            GetStdHandle(stream),
            me,
            &mut handle,
            0,
            1,
            DUPLICATE_SAME_ACCESS,
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
    }
    OwnedHandle::new(handle)
}

// No tool instruction runs until the *effective* child token has been
// checked. Never edit an ACL on the caller's project to make this work.
fn check(process: HANDLE, root: &str, cwd: &str) -> Result<()> {
    let mut raw = null_mut();
    if unsafe { OpenProcessToken(process, TOKEN_QUERY | TOKEN_DUPLICATE, &mut raw) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let token = OwnedHandle::new(raw)?;
    let mut low: u32 = 0;
    let mut size = 0;
    if unsafe {
        GetTokenInformation(
            token.raw(),
            TokenIsAppContainer,
            (&mut low as *mut u32).cast(),
            4,
            &mut size,
        )
    } == 0
        || low != 1
    {
        return Err(io::Error::other("Ghost: kein AppContainer-Token"));
    }
    if unsafe { ImpersonateLoggedOnUser(token.raw()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let original = std::fs::read_dir(root);
    let work = std::fs::read_dir(cwd);
    if unsafe { RevertToSelf() } == 0 {
        // This helper owns no state except the kill-on-close job.
        std::process::exit(125);
    }
    match original {
        Err(err) if err.kind() == io::ErrorKind::PermissionDenied => (),
        _ => {
            return Err(io::Error::other(
                "Ghost: Original im AppContainer nicht sicher gesperrt",
            ))
        }
    }
    work.map_err(|e| io::Error::other(format!("Ghost: kein Zugriff auf Sicht: {e}")))?;
    Ok(())
}

pub(crate) fn run(
    parent_id: u32,
    token: &str,
    root: &str,
    cwd: &str,
    program: &str,
    line: &str,
    env: &[u16],
) -> Result<i32> {
    let parent = OwnedHandle::new(unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, parent_id) })?;
    let sid = package(token)?;
    let capabilities = SECURITY_CAPABILITIES {
        AppContainerSid: sid.as_psid(),
        Capabilities: null_mut(),
        CapabilityCount: 0,
        Reserved: 0,
    };
    let input = inherit(STD_INPUT_HANDLE)?;
    let output = inherit(STD_OUTPUT_HANDLE)?;
    let errors = inherit(STD_ERROR_HANDLE)?;
    let streams = [input.raw(), output.raw(), errors.raw()];
    let job = create_job()?;
    let jobs = [job.raw()];
    let mut attrs = AttributeList::new(3)?;
    attrs.set(
        PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES as usize,
        (&capabilities as *const SECURITY_CAPABILITIES).cast(),
        size_of_val(&capabilities),
    )?;
    attrs.set(
        PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
        streams.as_ptr().cast(),
        size_of_val(&streams),
    )?;
    attrs.set(
        PROC_THREAD_ATTRIBUTE_JOB_LIST as usize,
        jobs.as_ptr().cast(),
        size_of_val(&jobs),
    )?;
    let mut startup: STARTUPINFOEXW = unsafe { zeroed() };
    startup.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
    startup.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
    startup.StartupInfo.hStdInput = streams[0];
    startup.StartupInfo.hStdOutput = streams[1];
    startup.StartupInfo.hStdError = streams[2];
    startup.lpAttributeList = attrs.ptr();
    let mut command = wide(line);
    let mut pi: PROCESS_INFORMATION = unsafe { zeroed() };
    // SAFETY: all attribute values, the mutable command and double-NUL
    // environment stay alive until CreateProcessW returns.
    let created = unsafe {
        CreateProcessW(
            wide(program).as_ptr(),
            command.as_mut_ptr(),
            null(),
            null(),
            1,
            EXTENDED_STARTUPINFO_PRESENT
                | CREATE_UNICODE_ENVIRONMENT
                | CREATE_SUSPENDED
                | CREATE_NO_WINDOW,
            env.as_ptr().cast(),
            wide(cwd).as_ptr(),
            &startup.StartupInfo,
            &mut pi,
        )
    };
    if created == 0 {
        return Err(io::Error::other(format!(
            "Ghost: AppContainer-Start von {program}: {}",
            io::Error::last_os_error()
        )));
    }
    let process = OwnedHandle::new(pi.hProcess)?;
    let thread = OwnedHandle::new(pi.hThread)?;
    check(process.raw(), root, cwd)?;
    if unsafe { WaitForSingleObject(parent.raw(), 0) } != WAIT_TIMEOUT {
        return Err(io::Error::other("Ghost: Sitzung beendet"));
    }
    if unsafe { ResumeThread(thread.raw()) } == u32::MAX {
        return Err(io::Error::last_os_error());
    }
    let wait = [process.raw(), parent.raw()];
    if unsafe { WaitForMultipleObjects(2, wait.as_ptr(), 0, INFINITE) } != WAIT_OBJECT_0 {
        return Err(io::Error::other("Ghost: Sitzung abgebrochen"));
    }
    let mut code = 0;
    if unsafe { GetExitCodeProcess(process.raw(), &mut code) } == 0 {
        return Err(io::Error::last_os_error());
    }
    terminate_job(job.raw())?;
    Ok(code as i32)
}
