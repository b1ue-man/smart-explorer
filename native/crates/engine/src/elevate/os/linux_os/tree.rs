//! Process groups of started commands (Linux) and waiting for a child
//! without reaping it.
//!
//! A group's id is its first process's pid (`process_group(0)`). A pid stays
//! allocated until its process is reaped, also as a zombie, and a new group
//! always takes its creator's own pid, so as long as the first process is
//! not reaped no other process or group can hold that id. A [`Tree`] waits
//! for the first process without reaping it ([`Tree::wait_first`]), sends
//! its last signals, and only then reaps it ([`Tree::reap`]); every signal
//! checks under one lock that the reap has not happened yet. A late signal
//! (the KILL after a TERM) therefore never reaches a group that took the id
//! over.
use std::io;
use std::process::{Child, ExitStatus};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

/// Time between TERM and KILL when a tree is cancelled.
const KILL_AFTER: Duration = Duration::from_secs(10);

pub struct Tree {
    group: libc::pid_t,
    /// `true` once the first process is reaped or no longer reserved.
    released: Arc<Mutex<bool>>,
}

impl Tree {
    pub fn adopt(child: &Child) -> io::Result<Self> {
        let group = libc::pid_t::try_from(child.id())
            .map_err(|_| io::Error::other("process id out of range"))?;
        Ok(Self {
            group,
            released: Arc::new(Mutex::new(false)),
        })
    }

    /// TERM to the group, KILL after `KILL_AFTER` unless reaped by then.
    pub fn terminate(&self) {
        let _ = self.terminate_after(KILL_AFTER);
    }

    /// TERM now, KILL after `delay`; the handle answers whether the KILL
    /// was sent (`false` when the group was released in between).
    pub fn terminate_after(&self, delay: Duration) -> Option<JoinHandle<bool>> {
        self.signal(libc::SIGTERM);
        let group = self.group;
        let released = self.released.clone();
        std::thread::Builder::new()
            .name("se-elevate-kill".into())
            .spawn(move || {
                std::thread::sleep(delay);
                signal_reserved(group, &released, libc::SIGKILL)
            })
            .ok()
    }

    pub fn kill(&self) {
        self.signal(libc::SIGKILL);
    }

    /// Sends `signal` to the group while its id is reserved; whether the
    /// system accepted it.
    pub fn signal(&self, signal: libc::c_int) -> bool {
        signal_reserved(self.group, &self.released, signal)
    }

    /// Blocks until the first process ended; it stays unreaped, so the
    /// group's id stays reserved. Should the system refuse that wait, the
    /// process is reaped instead and the group gets no further signal.
    pub fn wait_first(&self, child: &mut Child) -> io::Result<()> {
        match wait_exited(child.id()) {
            Ok(()) => Ok(()),
            Err(_) => {
                self.release();
                child.wait().map(drop)
            }
        }
    }

    /// Ends the reservation and reaps the first process: its status.
    pub fn reap(&self, child: &mut Child) -> io::Result<ExitStatus> {
        self.release();
        child.wait()
    }

    fn release(&self) {
        *self.released.lock().unwrap_or_else(PoisonError::into_inner) = true;
    }
}

fn signal_reserved(group: libc::pid_t, released: &Mutex<bool>, signal: libc::c_int) -> bool {
    let released = released.lock().unwrap_or_else(PoisonError::into_inner);
    if *released || group <= 0 {
        return false;
    }
    // SAFETY: a negative pid addresses the process group `group`, whose id
    // the unreaped first process keeps reserved while the lock is held.
    unsafe { libc::kill(-group, signal) == 0 }
}

/// Blocks until the child `pid` of this process exited, without reaping
/// it (`waitid` with `WNOWAIT`).
pub fn wait_exited(pid: u32) -> io::Result<()> {
    loop {
        // SAFETY: a zeroed siginfo_t is a valid output buffer.
        let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
        // SAFETY: waitid on one child id with a valid buffer; WNOWAIT
        // leaves the child waitable.
        let result =
            unsafe { libc::waitid(libc::P_PID, pid, &mut info, libc::WEXITED | libc::WNOWAIT) };
        if result == 0 {
            return Ok(());
        }
        let error = io::Error::last_os_error();
        if error.kind() != io::ErrorKind::Interrupted {
            return Err(error);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::process::{CommandExt, ExitStatusExt};
    use std::process::{Command, Stdio};

    fn group_command(script: &str) -> Child {
        Command::new("/bin/sh")
            .args(["-c", script])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()
            .unwrap()
    }

    /// The state letter of `/proc/<pid>/stat` (after the command's `)`).
    fn state(pid: u32) -> Option<char> {
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        stat.rsplit_once(')')?.1.trim_start().chars().next()
    }

    #[test]
    fn elevate_rest_task_group_id_stays_reserved_until_the_last_signal() {
        let mut child = group_command("exit 4");
        let pid = child.id();
        let tree = Tree::adopt(&child).unwrap();
        tree.wait_first(&mut child).unwrap();
        // The first process ended but is not reaped: its pid, the group's id,
        // still belongs to it, and the group still takes signals.
        assert_eq!(state(pid), Some('Z'));
        assert!(tree.signal(0));
        tree.kill();
        assert_eq!(tree.reap(&mut child).unwrap().code(), Some(4));
        // After the reap no signal goes out any more, whoever has the id now.
        assert!(!tree.signal(0));
        assert!(!tree.signal(libc::SIGTERM));
    }

    #[test]
    fn elevate_rest_task_late_kill_after_terminate_skips_a_reaped_group() {
        let mut child = group_command("sleep 30");
        let tree = Tree::adopt(&child).unwrap();
        let late = tree.terminate_after(Duration::from_secs(2)).unwrap();
        tree.wait_first(&mut child).unwrap();
        let status = tree.reap(&mut child).unwrap();
        assert_eq!(status.signal(), Some(libc::SIGTERM));
        // The KILL two seconds later finds the group released and is not sent.
        assert!(!late.join().unwrap());
        // A KILL while the first process still lives is sent.
        let mut child = group_command("trap '' TERM; sleep 30");
        let tree = Tree::adopt(&child).unwrap();
        std::thread::sleep(Duration::from_millis(500));
        let late = tree.terminate_after(Duration::from_millis(300)).unwrap();
        assert!(late.join().unwrap());
        tree.wait_first(&mut child).unwrap();
        assert_eq!(tree.reap(&mut child).unwrap().signal(), Some(libc::SIGKILL));
    }
}
