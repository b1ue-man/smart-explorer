//! One temporary Windows profile per lease that actually runs a tool.
//! A separate se process owns the registration: closing the last writer
//! signals cleanup even if the MCP host exits without running destructors.
use super::{host, stage, AtomicBool, Mutex};
use crate::share::platform_exec::{exec_account_security::wide, exec_ghost};
use std::io::{self, BufRead, Read, Result, Write};
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use windows_sys::Win32::{
    Security::{
        EqualSid, FreeSid,
        Isolation::{CreateAppContainerProfile, DeleteAppContainerProfile},
    },
    System::Threading::CREATE_NO_WINDOW,
};

const NAME: &str = "SE_GHOST_PROFILE_NAME";

#[derive(Default)]
pub(super) struct Keeper(Mutex<Option<Child>>);

impl Keeper {
    pub(super) fn ensure(&self, name: &str) -> Result<()> {
        let mut slot = self
            .0
            .lock()
            .map_err(|_| io::Error::other("Ghost: Profil gesperrt"))?;
        if let Some(child) = slot.as_mut() {
            return match child.try_wait()? {
                None => Ok(()),
                Some(_) => Err(io::Error::other("Ghost: AppContainer-Profil beendet")),
            };
        }
        let mut child = Command::new(std::env::current_exe()?)
            .arg("--project-ghost-profile")
            .env(NAME, name)
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(stage("AppContainer-Profilhelfer"))?;
        // On any early return the parent's pipe closes; never terminate
        // the owner while it may be creating or removing its profile.
        let pipe = child
            .stdout
            .take()
            .ok_or_else(|| io::Error::other("Ghost: Profil-Pipe fehlt"))?;
        host::wait(&pipe, &AtomicBool::new(false)).map_err(stage("AppContainer-Profilstart"))?;
        let mut reply = String::new();
        io::BufReader::new(pipe.take(1024)).read_line(&mut reply)?;
        if reply.trim_end() != "ready" {
            return Err(io::Error::other(format!(
                "Ghost: AppContainer-Profil nicht bereit: {}",
                reply.trim_end()
            )));
        }
        *slot = Some(child);
        Ok(())
    }

    pub(super) fn finish(self) -> Result<()> {
        let Some(mut child) = self.0.into_inner().unwrap_or_else(|e| e.into_inner()) else {
            return Ok(());
        };
        drop(child.stdin.take());
        let start = Instant::now();
        loop {
            match child.try_wait()? {
                Some(status) if status.success() => return Ok(()),
                Some(status) => {
                    return Err(io::Error::other(format!(
                        "Ghost: AppContainer-Profil nicht entfernt: {status}"
                    )))
                }
                None if start.elapsed() < Duration::from_secs(10) => {
                    std::thread::sleep(Duration::from_millis(25));
                }
                None => return Err(io::Error::other("Ghost: Profilbereinigung nicht bestätigt")),
            }
        }
    }
}

fn serve(name: &str) -> Result<()> {
    if !name
        .strip_prefix("se.ghost.")
        .is_some_and(crate::project::is_project_id)
    {
        return Err(io::Error::other("Ungültiger Ghost-Profilname"));
    }
    let expected = exec_ghost::package(name)?;
    let name = wide(name);
    let label = wide("Smart Explorer Ghost");
    let mut raw = std::ptr::null_mut();
    // SAFETY: all strings are NUL-terminated, no capabilities, one SID output.
    let hr = unsafe {
        CreateAppContainerProfile(
            name.as_ptr(),
            label.as_ptr(),
            label.as_ptr(),
            std::ptr::null(),
            0,
            &mut raw,
        )
    };
    // In particular, never adopt or delete an already existing profile.
    if hr != 0 {
        return Err(io::Error::other(format!(
            "CreateAppContainerProfile: {hr:#010x}"
        )));
    }
    // SAFETY: S_OK transfers the profile SID to us; the volume ACL uses
    // the independently derived SID of the same random lease name.
    let matches = !raw.is_null() && unsafe { EqualSid(raw, expected.as_psid()) != 0 };
    if !raw.is_null() {
        unsafe { FreeSid(raw) };
    }
    let result = if matches {
        hold()
    } else {
        Err(io::Error::other("Abweichende AppContainer-SID"))
    };
    // A killed host also releases the tool job. Its last handles may
    // still be closing. Only use the OS profile API, never walk its files.
    let start = Instant::now();
    loop {
        let hr = unsafe { DeleteAppContainerProfile(name.as_ptr()) };
        if hr == 0 {
            return result;
        }
        if start.elapsed() >= Duration::from_secs(5) {
            return Err(io::Error::other(format!(
                "DeleteAppContainerProfile: {hr:#010x}"
            )));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn hold() -> Result<()> {
    let mut out = io::stdout().lock();
    out.write_all(b"ready\n")?;
    out.flush()?;
    // Only the owner holds the non-inheritable write end. No payload.
    let mut byte = [0];
    match io::stdin().read(&mut byte) {
        Ok(_) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        Err(e) => Err(e),
    }
}

/// Private se.exe entry point. The helper has no command execution mode.
pub fn run_ghost_profile() -> i32 {
    match serve(&std::env::var(NAME).unwrap_or_default()) {
        Ok(()) => 0,
        Err(e) => {
            let _ = writeln!(io::stdout(), "{e}");
            125
        }
    }
}
