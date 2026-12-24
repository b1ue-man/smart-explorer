//! The long-lived worker parent and bounded process exit wait.
use std::io;
use std::process::{Child, Command, ExitStatus};
use std::sync::{mpsc, Mutex, PoisonError};
use std::time::{Duration, Instant};

struct SpawnJob {
    command: Command,
    started: mpsc::Sender<io::Result<Child>>,
}

static SPAWNER: Mutex<Option<mpsc::Sender<SpawnJob>>> = Mutex::new(None);

fn start_spawner() -> io::Result<mpsc::Sender<SpawnJob>> {
    let (jobs, queue) = mpsc::channel::<SpawnJob>();
    std::thread::Builder::new()
        .name("screen-host-spawner".into())
        .spawn(move || {
            for mut job in queue {
                if let Err(mpsc::SendError(Ok(mut child))) = job.started.send(job.command.spawn()) {
                    // The client went away before taking ownership.
                    let _ = child.kill();
                    let _ = child.wait();
                }
            }
        })?;
    Ok(jobs)
}

/// Starts `command` from the long-lived spawner thread.
pub(super) fn spawn(command: Command) -> io::Result<Child> {
    let (started, answer) = mpsc::channel();
    let mut job = SpawnJob { command, started };
    let mut slot = SPAWNER.lock().unwrap_or_else(PoisonError::into_inner);
    for _ in 0..2 {
        let sender = match slot.as_ref() {
            Some(sender) => sender.clone(),
            None => {
                let sender = start_spawner()?;
                *slot = Some(sender.clone());
                sender
            }
        };
        match sender.send(job) {
            Ok(()) => {
                drop(slot);
                return answer
                    .recv()
                    .map_err(|_| io::Error::other("the screen host spawner ended"))?;
            }
            Err(mpsc::SendError(returned)) => {
                job = returned;
                *slot = None;
            }
        }
    }
    Err(io::Error::other("the screen host spawner does not start"))
}

/// Waits up to `limit` for the exit of `child`.
pub(super) fn wait_for(child: &mut Child, limit: Duration) -> Option<ExitStatus> {
    let deadline = Instant::now() + limit;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
            _ => return None,
        }
    }
}
