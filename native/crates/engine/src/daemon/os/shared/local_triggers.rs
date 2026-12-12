//! C2: the counterpart's own boot/logon and volume arrivals become outbox
//! commands. No local SyncJob is created, watched or executed for a record.
use std::collections::{BTreeSet, HashSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::partner::{self, PartnerAction, PartnerRecord, PartnerStore, RunCauseWire};
use crate::syncjobs::{SyncJob, Trigger};

use super::{connect_triggers, schedule, state};

const MARKER: &str = "partner-startup-marker";
const MAX_MARKER_BYTES: u64 = 2 * 1024 * 1024;
type RecordKey = (String, String);

#[derive(Default, Deserialize, Serialize)]
struct Startup {
    session: Option<String>,
    complete: bool,
    sent: BTreeSet<RecordKey>,
}

#[derive(Default)]
pub(super) struct LocalTriggers {
    startup: Option<Startup>,
    marker_dirty: bool,
    seen: HashSet<String>,
    owed_connections: HashSet<(RecordKey, String)>,
}

impl LocalTriggers {
    pub(super) fn poll(&mut self, drives: Option<HashSet<String>>, now_ms: i64) {
        let marker = crate::support_dirs::sync_data_dir().join(MARKER);
        let session = super::platform::session_marker();
        self.poll_at(
            &PartnerStore::open_default(),
            &marker,
            session.as_deref(),
            drives,
            now_ms,
            |record| partner::record_hold(record).is_some(),
        );
    }

    pub(super) fn poll_at(
        &mut self,
        store: &PartnerStore,
        marker: &Path,
        session: Option<&str>,
        drives: Option<HashSet<String>>,
        now_ms: i64,
        is_held: impl Fn(&PartnerRecord) -> bool,
    ) {
        let session = session.map(str::trim).filter(|session| !session.is_empty());
        if self
            .startup
            .as_ref()
            .is_none_or(|pass| pass.session.as_deref() != session)
        {
            // As for own setups, lack of a platform marker falls back to one
            // pass in this worker instance, not a pass every tick.
            let stored = session.map_or(Ok(None), |_| read_marker(marker));
            self.startup = match stored {
                Ok(stored) => Some(
                    stored
                        .filter(|pass| pass.session.as_deref() == session)
                        .unwrap_or_else(|| Startup {
                            session: session.map(str::to_owned),
                            ..Startup::default()
                        }),
                ),
                Err(error) => {
                    // Unknown startup progress is not a new session. Keep
                    // retrying the marker without replaying successful work.
                    state::log(&format!("partner startup marker unreadable: {error}"));
                    None
                }
            };
            self.marker_dirty = false;
        }
        let mut no_startup = Startup {
            complete: true,
            ..Startup::default()
        };
        let pass = self.startup.as_mut().unwrap_or(&mut no_startup);
        let (arrived, owed) = match drives {
            Some(drives) => {
                let mut owed = std::mem::take(&mut self.owed_connections);
                owed.retain(|(_, drive)| drives.contains(drive));
                let arrived = drives.difference(&self.seen).cloned().collect::<HashSet<_>>();
                self.seen = drives;
                (arrived, owed)
            }
            // An unavailable snapshot is not all drives removed.
            None => (HashSet::new(), HashSet::new()),
        };
        if !pass.complete || !arrived.is_empty() || !owed.is_empty() {
            let load = store.load();
            let startup_due = !pass.complete;
            let mut startup_owed = false;
            for (file, error) in load.broken {
                state::log(&format!("partner trigger: {file}: {error}"));
            }
            for record in load.records {
                let Some(job) = trigger_settings(&record) else {
                    continue;
                };
                let key = (record.coordinator.device_id.clone(), record.job_id.clone());
                match job.trigger {
                    Trigger::OnStartup if startup_due => {
                        if pass.sent.contains(&key) || is_held(&record) {
                            continue;
                        }
                        if send(store, &record, RunCauseWire::Startup, now_ms) {
                            pass.sent.insert(key);
                            self.marker_dirty = true;
                        } else {
                            startup_owed = true;
                        }
                    }
                    Trigger::OnConnect if !arrived.is_empty() || !owed.is_empty() => {
                        let matched: HashSet<_> = arrived
                            .iter()
                            .chain(
                                owed.iter().filter_map(|(id, drive)| (id == &key).then_some(drive)),
                            )
                            .filter(|drive| on_volume(&record, &job.connect_match, drive))
                            .cloned()
                            .collect();
                        if !matched.is_empty()
                            && !is_held(&record)
                            && !send(store, &record, RunCauseWire::Connect, now_ms)
                        {
                            self.owed_connections
                                .extend(matched.into_iter().map(|drive| (key.clone(), drive)));
                        }
                    }
                    _ => {}
                }
            }
            if startup_due && !startup_owed {
                pass.complete = true;
                pass.sent.clear();
                self.marker_dirty = true;
            }
        }
        if self.marker_dirty && session.is_some() {
            // The marker follows successful writes, and records partial
            // progress so an outbox refusal on one record does not replay
            // the others in the next pass.
            match serde_json::to_vec(pass)
                .map_err(std::io::Error::other)
                .and_then(|bytes| crate::support_dirs::write_private_atomic(marker, &bytes))
            {
                Ok(()) => self.marker_dirty = false,
                Err(error) => state::log(&format!("partner startup marker write: {error}")),
            }
        }
    }
}

fn read_marker(path: &Path) -> std::io::Result<Option<Startup>> {
    match crate::support_dirs::read_private_text(path, MAX_MARKER_BYTES) {
        Ok(text) => serde_json::from_str(&text)
            .map(Some)
            .map_err(std::io::Error::other),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn trigger_settings(record: &PartnerRecord) -> Option<SyncJob> {
    if !record.announced.status.enabled {
        return None;
    }
    match partner::parse_view(&record.announced.settings, record.announced.own_side) {
        Ok(job) if job.enabled => Some(job),
        Ok(_) => None,
        Err(error) => {
            state::log(&format!("partner trigger '{}': {error}", record.job_id));
            None
        }
    }
}

fn on_volume(record: &PartnerRecord, filter: &str, descriptor: &str) -> bool {
    schedule::drive_matches(filter, descriptor)
        && record
            .own_physical
            .as_deref()
            .filter(|path| !path.is_empty())
            .is_some_and(|path| connect_triggers::contains_local_path(path, descriptor))
}

fn send(store: &PartnerStore, record: &PartnerRecord, cause: RunCauseWire, now_ms: i64) -> bool {
    match partner::enqueue_at(
        store,
        &record.coordinator.device_id,
        &record.job_id,
        PartnerAction::Run { cause },
        now_ms,
        Some((&record.epoch, record.seq)),
    ) {
        Ok(_) => true,
        Err(error) => {
            state::log(&format!("partner trigger '{}': {error}", record.job_id));
            false
        }
    }
}
