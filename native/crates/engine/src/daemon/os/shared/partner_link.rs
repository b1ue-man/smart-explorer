//! Counterparts use the daemon's existing live Share service; no separate
//! dialer, no IPC loopback, and never a network wait under the host mutex.
use std::sync::mpsc::{channel, Sender};
use std::thread::JoinHandle;
use std::time::Duration;

use super::ipc::ShareHost;
use super::state::{log, scheduling_controls};
use crate::partner::{Coordinator, DeviceRef};

pub(super) struct Link(Sender<()>, Option<JoinHandle<()>>);

impl Drop for Link {
    fn drop(&mut self) {
        let _ = self.0.send(());
        if let Some(worker) = self.1.take() {
            let _ = worker.join();
        }
    }
}

pub(super) fn start(host: ShareHost) -> Link {
    let (stop, ending) = channel();
    let worker = std::thread::Builder::new()
        .name("se-partner-link".into())
        .spawn(move || {
            let mut coordinator = Coordinator::default();
            loop {
                let snapshot = host.state.lock().ok().and_then(|state| {
                    if state.suspended
                        || state.identity_error.is_some()
                        || state.profiles_error.is_some()
                    {
                        return None;
                    }
                    let identity = state.identity.as_ref()?;
                    let owner = DeviceRef {
                        device_id: identity.device_id.clone(),
                        label: identity.device_name.clone(),
                    };
                    Some((owner, state.profiles.clone(), state.service.clone()?))
                });
                if let Some((owner, profiles, service)) = snapshot {
                    let allowed = scheduling_controls().permit_mutation;
                    if let Err(e) = coordinator.tick(owner, &profiles, &service, allowed) {
                        log(&format!("Sync-Gegenstücke: {e}"));
                    }
                } else {
                    coordinator = Coordinator::default();
                }
                if ending.recv_timeout(Duration::from_secs(2)).is_ok() {
                    break;
                }
            }
        })
        .map_err(|e| log(&format!("Sync-Gegenstücke nicht gestartet: {e}")))
        .ok();
    Link(stop, worker)
}
