//! The only writer of coordinator state. Reconcile from a complete job
//! listing; unreadable configurations never turn into tombstones.
use std::collections::{BTreeMap, HashSet};
use std::io;

use super::commands::{apply, names};
use super::link_store::{endpoints, epoch, fingerprint, ids, Links, Route};
use super::rights::{local_place, peer, rights, Peer};
use super::transport::{channel, Channels};
use crate::partner::{
    announcement, counterpart_sides, display_other, local_digest, locator, run_requests,
    AnnounceFacts, DeviceRef, PartnerAnnouncement, PartnerResult, ShareSide, MAX_PENDING,
};
use crate::project::{now_ms, ProjectStore};
use crate::share::{partner_commands, FsPartnerUpdate, ShareProfiles, ShareService};
use crate::syncjobs::{self, SyncJob};

// A watch normally carries commands; periodically renew the record even
// in the absence of edits so a connected counterpart never becomes stale.
const RENEW_MS: i64 = 6 * 60 * 60 * 1000;

#[derive(Default)]
pub(crate) struct Coordinator {
    channels: Channels,
    epoch: String,
    last_delivery: BTreeMap<String, i64>,
}

fn reconcile(links: &mut Links, job: Option<&SyncJob>, targets: &[(ShareSide, Peer)]) {
    let endpoints = job.map(endpoints).unwrap_or_default();
    if endpoints != links.endpoints {
        for route in &mut links.routes {
            route.first_seq = 0;
            route.sent.clear();
            route.other_digest = None;
            route.remote_hold = None;
        }
        links.endpoints = endpoints;
    }
    for route in &mut links.routes {
        // Do not infer a removal from an offline or missing identity.
        route.removed =
            !job.is_some_and(|job| counterpart_sides(job).contains(&route.share_side()));
    }
    // The host stores a single record per coordinator and job. Do not
    // oscillate between two share aliases of the same receiving device.
    let mut addressed = HashSet::new();
    for (side, p) in targets {
        if !addressed.insert(&p.device.device_id) {
            continue;
        }
        if let Some(route) = links
            .routes
            .iter_mut()
            .find(|r| r.matches(p) && r.target == side.target)
        {
            if route.share_side() != *side || route.removed {
                *route = Route::new(side, p);
            }
            route.device = p.device.clone();
        } else if !links
            .routes
            .iter()
            .any(|r| !r.removed && r.device.device_id == p.device.device_id)
        {
            links.routes.push(Route::new(side, p));
        }
    }
}

fn describe(
    job: &SyncJob,
    side: &ShareSide,
    partner: &Peer,
    profiles: &ShareProfiles,
    links: &Links,
) -> io::Result<PartnerAnnouncement> {
    let owner = &links.coordinator;
    let other = locator(job, side.side.other());
    let lookup = |target: &_| peer(profiles, target).map(|p| p.device.label);
    let (other_device_id, other_digest) = if let Some(path) = local_place(other) {
        (
            Some(owner.device_id.clone()),
            Some(local_digest(&owner.device_id, &path)),
        )
    } else {
        links
            .routes
            .iter()
            .find(|r| !r.removed && r.side != side.side)
            .map(|r| (Some(r.device.device_id.clone()), r.digest.clone()))
            .unwrap_or_default()
    };
    let state = syncjobs::load_job_state(&job.id)?;
    let mut record = announcement(
        job,
        side,
        &AnnounceFacts {
            coordinator_label: &owner.label,
            other_display: display_other(other, &names(&owner.label, &lookup)),
            other_device_id,
            other_digest,
            state: &state,
            running: state.running_now(now_ms() / 1000).is_some(),
            rights: rights(profiles, partner, other),
        },
    );
    // A saved endpoint may name our local room alias. Only the shared
    // room id is meaningful to the authenticated session on the host.
    record.relation = partner.relation.clone();
    if let Some(project) = &job.project {
        if let Ok(found) = ProjectStore::open_default().find(project) {
            if found.id == *project {
                record.project = Some(found.name);
            }
        }
    }
    Ok(record)
}

fn take_update(
    id: &str,
    epoch: &str,
    links: &mut Links,
    index: usize,
    record: Option<PartnerAnnouncement>,
    connected: bool,
) -> io::Result<Option<(FsPartnerUpdate, String)>> {
    let r = &mut links.routes[index];
    let checksum = fingerprint(&serde_json::to_vec(&record).map_err(io::Error::other)?);
    let renew = if record.as_ref().is_some_and(|a| {
        a.other
            .device_id
            .as_deref()
            .is_some_and(|other| other != links.coordinator.device_id)
    }) {
        60_000
    } else {
        RENEW_MS
    };
    if connected
        && r.sent == checksum
        && r.results.is_empty()
        && now_ms().saturating_sub(r.last_ms) < renew
        && r.error.is_none()
    {
        return Ok(None);
    }
    r.other_digest = record.as_ref().and_then(|a| a.other.digest.clone());
    links.seq = links.seq.saturating_add(1).max(now_ms().max(0) as u64);
    r.seq = links.seq;
    if r.first_seq == 0 {
        r.first_seq = r.seq;
    }
    Ok(Some((
        FsPartnerUpdate {
            path: r.place.clone(),
            job_id: id.into(),
            seq: r.seq,
            epoch: epoch.into(),
            record,
            results: r.results.clone(),
        },
        checksum,
    )))
}

impl Coordinator {
    pub fn tick(
        &mut self,
        owner: DeviceRef,
        profiles: &ShareProfiles,
        service: &ShareService,
        permitted: bool,
    ) -> io::Result<()> {
        let mut incoming = self.channels.events();
        for (key, receipt) in self.channels.replies() {
            self.last_delivery.insert(receipt.id.clone(), now_ms());
            let mut l = Links::load(&receipt.id)?;
            let Some(i) = l
                .routes
                .iter()
                .position(|r| r.seq == receipt.seq && channel(r) == key)
            else {
                continue;
            };
            let route = &mut l.routes[i];
            match receipt.result {
                Err(error) => route.error = Some(error),
                Ok(reply) if reply.refused.is_some() => route.error = reply.refused,
                Ok(_) if receipt.removed => {
                    l.routes.remove(i);
                }
                Ok(reply) => {
                    route.error = None;
                    route.digest = reply.digest;
                    route.remote_hold = reply
                        .held
                        .then(|| "Ruht: dasselbe Ordnerpaar führt ein anderes Gerät".into());
                    route.last_ms = now_ms();
                    route.sent = receipt.checksum;
                    route
                        .results
                        .retain(|r| !receipt.acknowledged.contains(&r.request_id));
                    incoming.push((key, receipt.id.clone(), reply.commands));
                }
            }
            l.save(&receipt.id)?;
        }
        let requests = run_requests::default_dir();
        for outcome in run_requests::take_outcomes(&requests) {
            let mut links = Links::load(&outcome.job_id)?;
            if let Some(route) = links.routes.iter_mut().find(|r| {
                r.device.device_id == outcome.from
                    && r.waiting.contains_key(&outcome.result.request_id)
            }) {
                route.waiting.remove(&outcome.result.request_id);
                route.finish(outcome.result.clone());
                links.save(&outcome.job_id)?;
            } else if !links.routes.iter().any(|route| {
                route.device.device_id == outcome.from
                    && (route.recent.contains(&outcome.result) || route.results.contains(&outcome.result))
            }) {
                // A missing route is not proof of delivery.
                continue;
            }
            run_requests::ack_outcome(&requests, &outcome)?;
        }
        for (key, id, values) in incoming {
            if values.is_empty() || !crate::partner::valid_job_id(&id) {
                continue;
            }
            if let Err(e) = accept(&owner, &key, &id, &self.epoch, values, permitted) {
                crate::worker_log::log(&format!("Gegenstück {id}: {e}"));
            }
        }
        // An accepted command can change or remove a setup. Never announce
        // a pre-command snapshot alongside its success acknowledgement.
        let report = syncjobs::load_report()?;
        let mut jobs = BTreeMap::new();
        for job in &report.jobs {
            if !counterpart_sides(job).is_empty() {
                jobs.insert(job.id.clone(), Some(job));
            }
        }
        let incomplete = report.broken.iter().any(|b| b.id.is_empty());
        for id in ids() {
            if !incomplete && !report.broken.iter().any(|b| b.id == id) {
                jobs.entry(id).or_insert(None);
            }
        }
        if jobs.is_empty() {
            self.channels = Channels::default();
            return Ok(());
        }
        if self.epoch.is_empty() {
            self.epoch = epoch()?;
        }
        // A refused or continuously changing setup must not monopolize
        // a shared channel when there are other pending announcements.
        self.last_delivery.retain(|id, _| jobs.contains_key(id));
        let mut jobs: Vec<_> = jobs.into_iter().collect();
        jobs.sort_by_key(|(id, _)| self.last_delivery.get(id).copied());
        let mut live = HashSet::new();
        for (id, job) in jobs {
            if let Err(e) = self.sync(&id, job, &owner, profiles, service, &mut live) {
                crate::worker_log::log(&format!("Gegenstück {id}: {e}"));
            }
        }
        self.channels.retain(&live);
        Ok(())
    }

    fn sync(
        &mut self,
        id: &str,
        job: Option<&SyncJob>,
        owner: &DeviceRef,
        profiles: &ShareProfiles,
        service: &ShareService,
        live: &mut HashSet<String>,
    ) -> io::Result<()> {
        let mut links = Links::load(id)?;
        let before = serde_json::to_vec(&links)?;
        if links.coordinator.device_id != owner.device_id {
            links = Links::default();
        }
        links.coordinator = owner.clone();
        let targets = job
            .map(counterpart_sides)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|s| peer(profiles, &s.target).map(|p| (s, p)))
            .collect::<Vec<_>>();
        reconcile(&mut links, job, &targets);
        // A crash between dispatch and acknowledgement must neither replay
        // the run nor leave a permanent "pending" indication.
        for r in &mut links.routes {
            let orphaned: Vec<_> = r
                .waiting
                .iter()
                .filter(|(request, at)| {
                    now_ms().saturating_sub(**at) > 300_000
                        && !run_requests::queued(id, &r.device.device_id, request)
                })
                .map(|(request, _)| request.clone())
                .collect();
            for request_id in orphaned {
                r.waiting.remove(&request_id);
                r.finish(PartnerResult {
                    request_id,
                    ok: false,
                    message: "Laufantwort fehlt – vor erneutem Auftrag Stand prüfen".into(),
                });
            }
        }
        for i in 0..links.routes.len() {
            let r = &links.routes[i];
            let Some(p) = peer(profiles, &r.target).filter(|p| r.matches(p)) else {
                links.routes[i].error = Some("Beziehung nicht mehr aktiv".into());
                continue;
            };
            let key = channel(r);
            live.insert(key.clone());
            if !self.channels.ready(&key) {
                continue;
            }
            let record = if r.removed {
                None
            } else if let Some(job) = job {
                Some(describe(job, &r.share_side(), &p, profiles, &links)?)
            } else {
                continue;
            };
            if let Some((update, checksum)) = take_update(
                id,
                &self.epoch,
                &mut links,
                i,
                record,
                self.channels.connected(&key),
            )? {
                // Commit the sequence before a request can reach its host.
                links.save(id)?;
                self.channels
                    .send(&links.routes[i], service, update, checksum)?;
            }
        }
        if before != serde_json::to_vec(&links)? {
            links.save(id)?;
        }
        Ok(())
    }
}

fn accept(
    owner: &DeviceRef,
    key: &str,
    id: &str,
    epoch: &str,
    values: Vec<serde_json::Value>,
    permitted: bool,
) -> io::Result<()> {
    let mut links = Links::load(id)?;
    if links.coordinator.device_id != owner.device_id {
        return Ok(());
    }
    let Some(i) = links
        .routes
        .iter()
        .position(|r| !r.removed && channel(r) == key)
    else {
        return Ok(());
    };
    for decoded in partner_commands(values, &owner.label).take(MAX_PENDING) {
        let r = &mut links.routes[i];
        let request_id = match &decoded {
            Ok(c) => &c.request_id,
            Err(e) => &e.request_id,
        }
        .clone();
        if r.waiting.contains_key(&request_id)
            || r.results
                .iter()
                .any(|result| result.request_id == request_id)
        {
            continue;
        }
        if r.results.len() >= MAX_PENDING || r.waiting.len() >= MAX_PENDING {
            break;
        }
        if let Some(previous) = r
            .recent
            .iter()
            .find(|result| result.request_id == request_id)
        {
            r.results.push(previous.clone());
            continue;
        }
        let command = match decoded {
            Ok(c) => c,
            Err(e) => {
                r.finish(e);
                continue;
            }
        };
        if command.basis.0 != epoch
            || r.first_seq == 0
            || !(r.first_seq..=r.seq).contains(&command.basis.1)
        {
            r.finish(PartnerResult {
                request_id,
                ok: false,
                message: "Setup oder Ordnerpaar inzwischen ersetzt – bitte neu öffnen".into(),
            });
            continue;
        }
        let expected = Peer {
            device: r.device.clone(),
            key: r.key.clone(),
            relation: r.relation.clone(),
        };
        let side = r.share_side();
        // A crash in the mutation window must never repeat an irreversible
        // action. On retry surface the uncertain result, not a false success.
        r.recent.push(PartnerResult {
            request_id: request_id.clone(),
            ok: false,
            message: "Ausführung unterbrochen – Stand vor erneutem Auftrag prüfen".into(),
        });
        links.save(id)?;
        let done = if !permitted {
            Err("Hintergrunddienst darf gerade nichts ändern".into())
        } else {
            apply(
                &owner.label,
                &expected,
                &side,
                id,
                &links.endpoints,
                &command,
            )
        };
        let route = &mut links.routes[i];
        match done {
            Ok(None) => {
                route.waiting.insert(request_id, now_ms());
            }
            Ok(Some(message)) => route.finish(PartnerResult {
                request_id,
                ok: true,
                message,
            }),
            Err(message) => route.finish(PartnerResult {
                request_id,
                ok: false,
                message: message.chars().take(512).collect(),
            }),
        }
        links.save(id)?;
    }
    links.save(id)
}

#[cfg(test)]
#[path = "coordinator_tests.rs"]
mod tests;
