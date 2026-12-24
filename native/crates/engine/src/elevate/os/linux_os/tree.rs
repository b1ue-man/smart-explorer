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
//!
//! A child of the first process that is the init of its own PID namespace
//! (bwrap of a Ghost view, `project/os/ghost/launch.rs`) is not in the group:
//! it sits in a new session and ignores TERM. Every stop of the tree sends it
//! KILL, which ends its whole namespace, and [`Tree::kill`] returns only once
//! that init is gone (`docs/refs/bubblewrap-pid1.md`).
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::process::{Child, ExitStatus};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Time between TERM and KILL when a tree is cancelled.
const KILL_AFTER: Duration = Duration::from_secs(10);
/// Longest wait for a killed namespace to empty: its init ends only after
/// the kernel ended every other process in it.
const NAMESPACE_END_WAIT: Duration = Duration::from_secs(10);

pub struct Tree {
    group: libc::pid_t,
    /// `true` once the first process is reaped or no longer reserved.
    released: Arc<Mutex<bool>>,
    /// Inits of PID namespaces that were sent KILL (pidfds), until gone.
    namespaces: Mutex<Vec<OwnedFd>>,
}

impl Tree {
    pub fn adopt(child: &Child) -> io::Result<Self> {
        let group = libc::pid_t::try_from(child.id())
            .map_err(|_| io::Error::other("process id out of range"))?;
        Ok(Self {
            group,
            released: Arc::new(Mutex::new(false)),
            namespaces: Mutex::new(Vec::new()),
        })
    }

    /// KILL to the PID namespaces the first process started, TERM to the
    /// group, KILL after `KILL_AFTER` unless reaped by then.
    pub fn terminate(&self) {
        self.stop_namespaces();
        if self.terminate_after(KILL_AFTER).is_none() {
            // Exhausted thread quota: never leave a TERM-resistant group.
            self.signal(libc::SIGKILL);
        }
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

    /// KILL to the namespaces and the group; returns once every namespace
    /// sent KILL has ended (at most `NAMESPACE_END_WAIT`).
    pub fn kill(&self) {
        self.stop_namespaces();
        self.signal(libc::SIGKILL);
        self.await_namespaces(NAMESPACE_END_WAIT);
    }

    /// KILL to every child of the first process that is the init of its own
    /// PID namespace. Only while the first process is unreaped: its children
    /// are then still its own, not adopted ones of a process that took the id.
    fn stop_namespaces(&self) {
        let released = self.released.lock().unwrap_or_else(PoisonError::into_inner);
        if *released || self.group <= 0 {
            return;
        }
        for pid in namespace_inits(self.group) {
            if let Some(fd) = kill_namespace_init(pid, self.group) {
                self.namespaces
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(fd);
            }
        }
    }

    /// Waits until every init sent KILL ended; a pidfd turns readable once
    /// its process exited, and an init exits only after its namespace is
    /// empty.
    fn await_namespaces(&self, limit: Duration) {
        let inits = std::mem::take(
            &mut *self
                .namespaces
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
        );
        let end = Instant::now() + limit;
        for init in inits {
            loop {
                let left = end.saturating_duration_since(Instant::now());
                let millis = libc::c_int::try_from(left.as_millis()).unwrap_or(libc::c_int::MAX);
                let mut poll = libc::pollfd {
                    fd: init.as_raw_fd(),
                    events: libc::POLLIN,
                    revents: 0,
                };
                // SAFETY: one valid pollfd for the duration of the call.
                let ready = unsafe { libc::poll(&mut poll, 1, millis) };
                if ready >= 0 || io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
                    break;
                }
            }
        }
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

/// Children of `parent` that are the init (PID 1) of their own PID
/// namespace, from `/proc/<pid>/status` (`PPid`, `NSpid`).
fn namespace_inits(parent: libc::pid_t) -> Vec<libc::pid_t> {
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|entry| entry.file_name().to_str()?.parse::<libc::pid_t>().ok())
        .filter(|&pid| is_namespace_init_of(pid, parent))
        .collect()
}

fn is_namespace_init_of(pid: libc::pid_t, parent: libc::pid_t) -> bool {
    let Ok(status) = std::fs::read_to_string(format!("/proc/{pid}/status")) else {
        return false;
    };
    let field = |name: &str| {
        status
            .lines()
            .find_map(|line| line.strip_prefix(name))
            .map(|rest| rest.split_whitespace().collect::<Vec<_>>())
    };
    let ppid = field("PPid:");
    let nspid = field("NSpid:");
    matches!(ppid.as_deref(), Some([ppid]) if ppid.parse::<libc::pid_t>().ok() == Some(parent))
        && matches!(nspid.as_deref(), Some([_, .., last]) if *last == "1")
}

/// KILL to the namespace init `pid` through a pidfd: opened first, then
/// checked to still be that child, so a reused id never gets the signal.
fn kill_namespace_init(pid: libc::pid_t, parent: libc::pid_t) -> Option<OwnedFd> {
    // SAFETY: pidfd_open takes a pid and flags and returns a new descriptor.
    let raw = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) };
    let raw = RawFd::try_from(raw).ok().filter(|fd| *fd >= 0)?;
    // SAFETY: `raw` is a freshly opened descriptor owned by nobody else.
    let fd = unsafe { OwnedFd::from_raw_fd(raw) };
    if !is_namespace_init_of(pid, parent) {
        return None;
    }
    // SAFETY: a valid pidfd, a signal number, no siginfo and no flags.
    let sent = unsafe {
        libc::syscall(
            libc::SYS_pidfd_send_signal,
            fd.as_raw_fd(),
            libc::SIGKILL,
            std::ptr::null::<libc::siginfo_t>(),
            0,
        )
    };
    (sent == 0).then_some(fd)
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
