//! No transport wait on the daemon tick or the command processor. Only
//! one update at a time per authenticated peer/relation, and one watch for
//! all its setups. Network workers cannot write local state.
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use super::link_store::Route;
use crate::share::{FsPartnerUpdate, PartnerEvent, PartnerReply, ShareService};
use crate::vfs::ChangeSubscription;
use crossbeam_channel::{bounded, Receiver, TryRecvError};

pub(super) fn channel(route: &Route) -> String {
    format!(
        "{}\0{}\0{}",
        route.device.device_id,
        route.key,
        route.target.endpoint_prefix()
    )
}

pub(super) struct Receipt {
    pub id: String,
    pub seq: u64,
    pub checksum: String,
    pub removed: bool,
    pub acknowledged: Vec<String>,
    pub result: Result<PartnerReply, String>,
}

struct Watch {
    _guard: ChangeSubscription,
    inbox: Receiver<PartnerEvent>,
}

type Answer = (Receipt, Option<Watch>);

#[derive(Default)]
pub(super) struct Channels {
    busy: HashMap<String, Receiver<Answer>>,
    watches: HashMap<String, Watch>,
    retry: HashMap<String, Instant>,
}

impl Channels {
    pub fn retain(&mut self, live: &HashSet<String>) {
        self.watches.retain(|key, _| live.contains(key));
        self.retry.retain(|key, _| live.contains(key));
    }

    pub fn connected(&self, key: &str) -> bool {
        self.watches.contains_key(key)
    }

    pub fn ready(&self, key: &str) -> bool {
        !self.busy.contains_key(key) && self.retry.get(key).is_none_or(|t| Instant::now() >= *t)
    }

    pub fn send(
        &mut self,
        route: &Route,
        service: &ShareService,
        update: FsPartnerUpdate,
        checksum: String,
    ) -> std::io::Result<()> {
        let key = channel(route);
        let target = route.target.clone();
        let device = route.device.device_id.clone();
        let public_key = route.key.clone();
        let subscribe = update.record.is_some() && !self.connected(&key);
        let (tx, rx) = bounded(1);
        let service = service.clone();
        std::thread::Builder::new()
            .name("se-partner-delivery".into())
            .spawn(move || {
                let id = update.job_id.clone();
                let seq = update.seq;
                let removed = update.record.is_none();
                let acknowledged = update
                    .results
                    .iter()
                    .map(|r| r.request_id.clone())
                    .collect();
                let result =
                    service.partner_update_for_target(&target, &device, &public_key, update);
                let watch = if subscribe && result.as_ref().is_ok_and(|r| r.refused.is_none()) {
                    let (events, inbox) = bounded(32);
                    service
                        .partner_watch_for_target(&target, &device, &public_key, events)
                        .ok()
                        .map(|guard| Watch {
                            _guard: guard,
                            inbox,
                        })
                } else {
                    None
                };
                let _ = tx.send((
                    Receipt {
                        id,
                        seq,
                        checksum,
                        removed,
                        acknowledged,
                        result,
                    },
                    watch,
                ));
            })?;
        self.busy.insert(key, rx);
        Ok(())
    }

    pub fn replies(&mut self) -> Vec<(String, Receipt)> {
        let mut replies = Vec::new();
        self.busy.retain(|key, rx| {
            match rx.try_recv() {
                Ok((receipt, watch)) => {
                    if let Some(watch) = watch {
                        self.watches.insert(key.clone(), watch);
                    }
                    if receipt.result.is_err()
                        || (!receipt.removed && !self.watches.contains_key(key))
                    {
                        self.retry
                            .insert(key.clone(), Instant::now() + Duration::from_secs(15));
                    }
                    replies.push((key.clone(), receipt));
                }
                Err(TryRecvError::Empty) => return true,
                Err(TryRecvError::Disconnected) => {}
            }
            false
        });
        replies
    }

    pub fn events(&mut self) -> Vec<(String, String, Vec<serde_json::Value>)> {
        let mut commands = Vec::new();
        self.watches.retain(|key, watch| {
            for _ in 0..32 {
                match watch.inbox.try_recv() {
                    Ok(PartnerEvent::Commands {
                        job_id,
                        commands: batch,
                    }) => {
                        commands.push((key.clone(), job_id, batch));
                    }
                    Ok(_) => {}
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => return false,
                }
            }
            true
        });
        commands
    }
}
