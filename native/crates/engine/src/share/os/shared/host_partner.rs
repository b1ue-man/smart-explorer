//! Counterpart storage belongs to the authenticated coordinator. Its
//! relationship and our label for it come from the session, not the wire.
use crate::{
    partner::{self, DeviceRef, PartnerRecord, PartnerStore, Relation},
    share::{
        blocking,
        fs_access::FsAccess,
        fs_response::ALIVE_SECS,
        host_requests::{partner_batches, partner_notice},
        relation_rights::{
            PrincipalKey, RelationScope, RestrictionReason, RestrictionSet, RightsRestriction,
        },
        session::PeerPrincipal,
        storage_roots,
        types::{DirectGrantState, ShareAuthState},
        wire::{FsPartnerUpdate, PartnerEvent, PartnerReply},
    },
};
use iroh::endpoint::SendStream;
use std::{
    collections::{HashMap, HashSet},
    io,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

fn denied() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "Gegenstück nicht freigegeben",
    )
}

// Use the principal's own scope matcher. This also recognizes Direct
// sessions with a still valid, retiring lookup ID after code renewal.
fn matches_scope(principal: &PeerPrincipal, relation: RelationScope, node_id: &str) -> bool {
    let mut scope = RestrictionSet::default();
    scope.push(RightsRestriction {
        relation,
        // PrincipalKey matches key OR node. Compare the public key in
        // authorized() and require the node separately here.
        principal: Some(PrincipalKey {
            public_key: String::new(),
            node_id: node_id.into(),
        }),
        reason: RestrictionReason::RelationInactive,
    });
    principal.affected_by(&scope)
}

#[derive(Clone)]
pub(in crate::share) struct PartnerSession {
    coordinator: DeviceRef,
    host: DeviceRef,
    relation: Relation,
}

impl PartnerSession {
    /// Called only after stream admission and FsAccess::check_read (proof,
    /// grant, node and key pins); live rights are checked again on every send.
    pub(in crate::share) fn authorized(
        principal: &PeerPrincipal,
        auth: &Arc<Mutex<ShareAuthState>>,
    ) -> io::Result<Self> {
        let state = auth.lock().map_err(|_| denied())?;
        let id = principal.device_id();
        let key = principal.public_key();
        if id.is_empty() || id.len() > 256 || key.is_empty() || id == state.identity.device_id {
            return Err(denied());
        }
        let direct = state.direct_grants.iter().find(|grant| {
            let node = if grant.node_id.is_empty() {
                key
            } else {
                &grant.node_id
            };
            state.direct_online
                && grant.device_id == id
                && grant.public_key == key
                && grant.state == DirectGrantState::Accepted
                && matches_scope(principal, RelationScope::Direct, node)
        });
        let (relation, label) = if let Some(grant) = direct {
            (Relation::Direct, &grant.device_name)
        } else {
            state
                .rooms
                .iter()
                .filter(|room| room.auto_join)
                .find_map(|room| {
                    let member = room.members.iter().find(|member| {
                        member.device_id == id && member.public_key == key && member.is_admitted()
                    })?;
                    let room_id = room.room_id.clone();
                    let scope = RelationScope::Room {
                        room_id: room_id.clone(),
                    };
                    matches_scope(principal, scope, &member.node_id)
                        .then_some((Relation::Room { room_id }, &member.device_name))
                })
                .ok_or_else(denied)?
        };
        Ok(Self {
            coordinator: DeviceRef {
                device_id: id.into(),
                label: label.clone(),
            },
            host: DeviceRef {
                device_id: state.identity.device_id.clone(),
                label: state.identity.device_name.clone(),
            },
            relation,
        })
    }

    fn owns(&self, job: &str, record: &PartnerRecord) -> bool {
        self.coordinator.device_id == record.coordinator.device_id
            && record.job_id == job
            && record.announced.relation == self.relation
    }
}

/// Never derive an OS path from the request string or a re-exported
/// connection. Synthetic roots do not identify a single physical folder.
fn local_place(access: &FsAccess, path: &str) -> io::Result<Option<std::path::PathBuf>> {
    if !path.starts_with('/') {
        return Err(denied());
    }
    let progress = crate::analytics::Progress::default();
    access.register_cancel(&progress.cancel)?;
    let resolved = storage_roots::resolve(path, access, &progress)?;
    if resolved.plan.first_failure_kind().is_some() || resolved.roots.is_empty() {
        return Err(denied());
    }
    let storage_roots::Plan::Leaf(index) = resolved.plan else {
        return Ok(None);
    };
    let root = &resolved.roots[index];
    if root.physical.is_some() {
        // Check the route from the export's directory handle, as for a
        // watch. A not-yet-created sync destination is a valid location.
        if let Err(error) = storage_roots::open_local(&root.target) {
            if error.kind() != io::ErrorKind::NotFound {
                return Err(error);
            }
        }
    }
    Ok(root.physical.clone())
}

pub(in crate::share) fn apply_default(
    access: &FsAccess,
    session: &PartnerSession,
    update: FsPartnerUpdate,
) -> io::Result<PartnerReply> {
    apply(&PartnerStore::open_default(), access, session, update)
}

fn apply(
    store: &PartnerStore,
    access: &FsAccess,
    session: &PartnerSession,
    mut update: FsPartnerUpdate,
) -> io::Result<PartnerReply> {
    access.check_read()?;
    let device = &session.coordinator.device_id;
    let job = &update.job_id;
    if !partner::valid_job_id(job) || !partner::valid_epoch(&update.epoch) {
        return Err(denied());
    }
    if let Some(record) = &mut update.record {
        if record.relation != session.relation || record.own_place != update.path {
            return Err(denied());
        }
        record
            .coordinator_label
            .clone_from(&session.coordinator.label);
    }
    let physical = local_place(access, &update.path)?;
    let digest = physical
        .as_deref()
        .map(|p| partner::local_digest(&session.host.device_id, p));
    // Two streams for the same device but different relations must not
    // both bind an absent job. The store additionally locks across processes.
    static UPDATES: Mutex<()> = Mutex::new(());
    let _guard = UPDATES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(old) = store.get(device, job).map_err(io::Error::other)? {
        if !session.owns(job, &old)
            || (update.record.is_none() && old.announced.own_place != update.path)
        {
            return Err(denied());
        }
    }
    access.check_read()?;
    let removing = update.record.is_none();
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let applied = store.apply(partner::Update {
        coordinator: &session.coordinator,
        job_id: job,
        epoch: &update.epoch,
        seq: update.seq,
        announced: update.record,
        own_physical: physical.map(|p| p.to_string_lossy().into_owned()),
        own_digest: digest.clone(),
        now_ms: now_ms as i64,
    });
    match applied {
        Err(reason) => {
            return Ok(PartnerReply {
                refused: Some(reason.text(&session.host.label)),
                ..Default::default()
            })
        }
        Ok(_) if removing => return Ok(PartnerReply::default()),
        Ok(_) => {}
    }
    // Idempotent retransmission may still carry acknowledgements. Accept
    // only results of commands actually queued for this exact counterpart.
    if !update.results.is_empty() {
        let mut pending: HashSet<_> = partner::pending(store, device, job)?
            .into_iter()
            .map(|command| command.request_id)
            .collect();
        update
            .results
            .retain(|result| pending.remove(&result.request_id));
        // Even if every character needs JSON escaping, 32 retained
        // messages fit in the outbox's 1 MiB results file.
        for result in &mut update.results {
            if let Some((at, _)) = result.message.char_indices().nth(4096) {
                result.message.truncate(at);
                result.message.push('…');
            }
        }
        access.check_read()?;
        partner::settle(store, device, job, &update.results)?;
    }
    Ok(PartnerReply {
        held: store
            .get(device, job)
            .map_err(io::Error::other)?
            .is_some_and(|r| store.winning_counterpart(&r).is_some()),
        digest,
        commands: partner::pending_values(store, device, job)?,
        refused: None,
    })
}

/// Inspect only outboxes below the authenticated key. In particular do
/// not re-read all the (potentially large) records every two seconds.
fn outboxes(store: &PartnerStore, device: &str) -> io::Result<Vec<String>> {
    let entries = match std::fs::read_dir(store.outbox_dir(device, "")) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut jobs = Vec::new();
    for entry in entries {
        let entry = entry?;
        let Ok(job) = entry.file_name().into_string() else {
            continue;
        };
        if !partner::valid_job_id(&job) || !entry.file_type()?.is_dir() {
            continue;
        }
        let mut commands = match std::fs::read_dir(entry.path()) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        if commands.next().transpose()?.is_some() {
            jobs.push(job);
        }
    }
    jobs.sort();
    Ok(jobs)
}

fn unsent(
    store: &PartnerStore,
    session: &PartnerSession,
    job: &str,
    sent: &mut HashSet<String>,
) -> io::Result<Vec<serde_json::Value>> {
    let device = &session.coordinator.device_id;
    let _guard = store.lock()?;
    if !store
        .get(device, job)
        .map_err(io::Error::other)?
        .is_some_and(|record| session.owns(job, &record))
    {
        sent.clear();
        return Ok(Vec::new());
    }
    let mut current = HashSet::new();
    let mut commands = Vec::new();
    for command in partner::pending(store, device, job)? {
        if !sent.contains(&command.request_id) {
            commands.push(serde_json::to_value(&command).map_err(io::Error::other)?);
        }
        current.insert(command.request_id);
    }
    *sent = current;
    Ok(commands)
}

/// A bounded queue between disk and wire: even if many setups are pending,
/// only read one job ahead. Dropping the stream drops this future too.
async fn events(
    store: PartnerStore,
    session: PartnerSession,
    access: FsAccess,
    tx: tokio::sync::mpsc::Sender<PartnerEvent>,
) -> io::Result<()> {
    let closed = |_| io::Error::from(io::ErrorKind::Interrupted);
    access.check_read()?;
    tx.send(PartnerEvent::Ready).await.map_err(closed)?;
    let mut sent: HashMap<String, HashSet<String>> = HashMap::new();
    let mut poll = tokio::time::interval(Duration::from_secs(2));
    poll.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        poll.tick().await;
        access.check_read()?;
        let disk = store.clone();
        let device = session.coordinator.device_id.clone();
        let jobs =
            blocking::run("Share partner outboxes", move || outboxes(&disk, &device)).await?;
        sent.retain(|job, _| jobs.binary_search(job).is_ok());
        for job_id in jobs {
            access.check_read()?;
            let (disk, owner, job) = (store.clone(), session.clone(), job_id.clone());
            let mut ids = sent.remove(&job_id).unwrap_or_default();
            let (ids, batches) = blocking::run("Share partner commands", move || {
                let new = unsent(&disk, &owner, &job, &mut ids)?;
                Ok((ids, partner_batches(new)?))
            })
            .await?;
            sent.insert(job_id.clone(), ids);
            for commands in batches {
                let event = PartnerEvent::Commands {
                    job_id: job_id.clone(),
                    commands,
                };
                tx.send(event).await.map_err(closed)?;
            }
        }
    }
}

pub(in crate::share) async fn watch(
    mut send: SendStream,
    access: FsAccess,
    session: PartnerSession,
) -> io::Result<()> {
    let (tx, mut rx) = tokio::sync::mpsc::channel(1);
    let reader = events(PartnerStore::open_default(), session, access.clone(), tx);
    tokio::pin!(reader);
    let stopped = send.stopped();
    tokio::pin!(stopped);
    let mut alive = tokio::time::interval(Duration::from_secs(ALIVE_SECS));
    alive.tick().await;
    loop {
        let event = tokio::select! {
            _ = &mut stopped => return Ok(()),
            result = &mut reader => return result,
            next = rx.recv() => next.ok_or_else(|| io::Error::from(io::ErrorKind::Interrupted))?,
            _ = alive.tick() => PartnerEvent::Alive,
        };
        partner_notice(&mut send, &access, event).await?;
    }
}

#[cfg(test)]
#[path = "host_partner_tests.rs"]
mod tests;
