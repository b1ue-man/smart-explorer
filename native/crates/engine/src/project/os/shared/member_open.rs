//! Opening a member's location within the time limit of one read (plan C9
//! „Zeitgrenze 3 s je Mitglied“, C4 Schritt 1, B2-13; Tor 2 R23-B-01). The
//! open runs on a thread of its own: a Share location goes through the
//! background worker, which tries an unreachable device for up to 45 s, and
//! the hub's tick must not wait that long. An open that outlives the limit
//! goes on in the background; while it runs, the device is not opened a
//! second time.
use std::collections::HashSet;
use std::sync::{mpsc, Mutex, PoisonError};
use std::time::Duration;

use super::env::open_location;
use crate::vfs::BackendHandle;

/// The answer while an earlier open of the same device still runs.
pub const STILL_OPENING: &str = "Verbindungsaufbau läuft noch";

static OPENING: Mutex<Option<HashSet<String>>> = Mutex::new(None);

/// Opens `location` of member `device_id` like [`open_location`], waiting
/// at most `limit`.
pub fn open_within(
    device_id: &str,
    location: &str,
    limit: Duration,
) -> Result<(BackendHandle, String), String> {
    let location = location.to_owned();
    within(device_id, limit, move || open_location(&location))
}

/// Runs `open` for `device_id` on its own thread and waits at most
/// `limit`; [`STILL_OPENING`] while an earlier one for the device runs.
pub(crate) fn within<T: Send + 'static>(
    device_id: &str,
    limit: Duration,
    open: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let Some(claim) = Claim::take(device_id) else {
        return Err(STILL_OPENING.into());
    };
    let (sender, receiver) = mpsc::channel();
    std::thread::Builder::new()
        .name("se-project-open".into())
        .spawn(move || {
            let result = open();
            // The device may be opened again before the answer is read.
            drop(claim);
            let _ = sender.send(result);
        })
        .map_err(|error| format!("Öffnen nicht gestartet: {error}"))?;
    match receiver.recv_timeout(limit) {
        Ok(result) => result,
        Err(mpsc::RecvTimeoutError::Timeout) => {
            Err(format!("keine Antwort binnen {} ms", limit.as_millis()))
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => Err("Öffnen abgebrochen".into()),
    }
}

/// A device whose open runs; released when the open ends, also by a panic.
struct Claim(String);

impl Claim {
    fn take(device_id: &str) -> Option<Self> {
        let mut guard = OPENING.lock().unwrap_or_else(PoisonError::into_inner);
        guard
            .get_or_insert_with(HashSet::new)
            .insert(device_id.to_owned())
            .then(|| Self(device_id.to_owned()))
    }
}

impl Drop for Claim {
    fn drop(&mut self) {
        let mut guard = OPENING.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(set) = guard.as_mut() {
            set.remove(&self.0);
        }
    }
}

#[cfg(test)]
#[path = "member_open_tests.rs"]
mod tests;
