use super::{cancelled, io, AsRawFd, AtomicBool, ChildStdout, R};
use std::time::{Duration, Instant};
pub(super) fn wait(stdout: &ChildStdout, cancel: &AtomicBool) -> R<()> {
    let start = Instant::now();
    let mut fd = libc::pollfd {
        fd: stdout.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    loop {
        // SAFETY: fd describes the live stdout pipe and is writable for one pollfd.
        let rc = unsafe { libc::poll(&mut fd, 1, 100) };
        if rc > 0 {
            break;
        }
        if rc < 0 {
            let e = io::Error::last_os_error();
            if e.kind() != io::ErrorKind::Interrupted {
                return Err(e);
            }
        }
        cancelled(cancel)?;
        if start.elapsed() > Duration::from_secs(30) {
            return Err(io::Error::from_raw_os_error(libc::ETIMEDOUT));
        }
    }
    Ok(())
}
