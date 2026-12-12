//! Durable coordinator state. A route is bound to the peer's pinned key
//! and both endpoint locators. It is not a second runnable SyncJob.
use std::io;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::rights::Peer;
use crate::partner::{
    counterpart_sides, known_pair, parse_view, valid_epoch, valid_job_id, vault_on_share,
    DeviceRef, PartnerRecord, PartnerResult, PartnerStore, Relation, ShareSide, Side,
};
use crate::share::PeerOpenTarget;
use crate::support_dirs::{read_private_text, sync_data_dir, write_private_atomic};
use crate::syncjobs::SyncJob;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Route {
    pub device: DeviceRef,
    pub key: String,
    pub relation: Relation,
    pub target: PeerOpenTarget,
    pub place: String,
    pub side: Side,
    pub removed: bool,
    pub digest: Option<String>,
    pub other_digest: Option<String>,
    pub sent: String,
    pub seq: u64,
    #[serde(default)]
    pub first_seq: u64,
    pub waiting: std::collections::BTreeMap<String, i64>,
    pub last_ms: i64,
    pub error: Option<String>,
    #[serde(default)]
    pub remote_hold: Option<String>,
    pub recent: Vec<PartnerResult>,
    pub results: Vec<PartnerResult>,
}

impl Route {
    pub fn new(side: &ShareSide, peer: &Peer) -> Self {
        Self {
            device: peer.device.clone(),
            key: peer.key.clone(),
            relation: peer.relation.clone(),
            target: side.target.clone(),
            place: side.place.clone(),
            side: side.side,
            removed: false,
            digest: None,
            other_digest: None,
            sent: String::new(),
            seq: 0,
            first_seq: 0,
            waiting: Default::default(),
            last_ms: 0,
            error: None,
            recent: Vec::new(),
            results: Vec::new(),
            remote_hold: None,
        }
    }

    pub fn matches(&self, peer: &Peer) -> bool {
        self.device.device_id == peer.device.device_id
            && self.key == peer.key
            && self.relation == peer.relation
    }

    pub fn share_side(&self) -> ShareSide {
        ShareSide {
            side: self.side,
            target: self.target.clone(),
            place: self.place.clone(),
        }
    }

    pub fn finish(&mut self, result: PartnerResult) {
        self.recent.retain(|r| r.request_id != result.request_id);
        self.recent.push(result.clone());
        self.recent
            .drain(..self.recent.len().saturating_sub(crate::partner::RECENT_IDS));
        self.results.retain(|r| r.request_id != result.request_id);
        self.results.push(result);
    }
}

#[derive(Default, Debug, Serialize, Deserialize)]
pub(super) struct Links {
    pub coordinator: DeviceRef,
    pub endpoints: String,
    pub seq: u64,
    pub routes: Vec<Route>,
}

fn dir() -> PathBuf {
    sync_data_dir().join("partner-links")
}

pub(super) fn fingerprint(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub(super) fn endpoints(job: &SyncJob) -> String {
    fingerprint(format!("{}\0{}", job.source, job.target).as_bytes())
}

pub(super) fn epoch() -> io::Result<String> {
    let path = dir().join("epoch");
    match read_private_text(&path, 128) {
        Ok(value) if valid_epoch(&value) => Ok(value),
        Ok(_) => Err(io::Error::other("Ungültige Koordinator-Epoche")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let mut raw = [0; 16];
            getrandom::getrandom(&mut raw).map_err(|e| io::Error::other(e.to_string()))?;
            let value: String = raw.iter().map(|b| format!("{b:02x}")).collect();
            write_private_atomic(&path, value.as_bytes())?;
            Ok(value)
        }
        Err(e) => Err(e),
    }
}

pub(super) fn ids() -> Vec<String> {
    let Ok(files) = std::fs::read_dir(dir()) else {
        return vec![];
    };
    files
        .flatten()
        .filter_map(|file| {
            let path = file.path();
            let id = path.file_stem()?.to_str()?;
            (path.extension()?.to_str()? == "json" && valid_job_id(id)).then(|| id.to_owned())
        })
        .collect()
}

impl Links {
    pub fn load(id: &str) -> io::Result<Self> {
        if !valid_job_id(id) {
            return Err(io::Error::other("Ungültiges Setup"));
        }
        let path = dir().join(format!("{id}.json"));
        if !path.try_exists()? {
            return Ok(Self::default());
        }
        let text = read_private_text(&path, 8 * 1024 * 1024)?;
        serde_json::from_str(&text).map_err(io::Error::other)
    }

    pub fn save(&self, id: &str) -> io::Result<()> {
        if !valid_job_id(id) {
            return Err(io::Error::other("Ungültiges Setup"));
        }
        let path = dir().join(format!("{id}.json"));
        if self.routes.is_empty() {
            return match std::fs::remove_file(path) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
                other => other,
            };
        }
        write_private_atomic(&path, &serde_json::to_vec(self).map_err(io::Error::other)?)
    }
}

fn current(job: &SyncJob) -> Option<Links> {
    if counterpart_sides(job).is_empty() {
        return None;
    }
    Links::load(&job.id)
        .ok()
        .filter(|l| l.endpoints == endpoints(job))
}

fn pair(record: &PartnerRecord) -> Option<(String, String)> {
    known_pair(
        record.own_digest.as_deref(),
        record.announced.other.digest.as_deref(),
    )
}

fn key(record: &PartnerRecord) -> (&str, &str) {
    (&record.coordinator.device_id, &record.job_id)
}

fn resting(winner: &PartnerRecord) -> String {
    let name = parse_view(&winner.announced.settings, winner.announced.own_side)
        .map(|job| job.name)
        .unwrap_or_else(|_| winner.job_id.clone());
    format!(
        "Ruht: dasselbe Ordnerpaar führt {} („{name}“)",
        winner.coordinator.label
    )
}

pub fn held_reason(job: &SyncJob) -> Option<String> {
    let links = current(job)?;
    let own = (links.coordinator.device_id.as_str(), job.id.as_str());
    for r in links.routes.iter().filter(|r| !r.removed) {
        let Some(want) = known_pair(r.digest.as_deref(), r.other_digest.as_deref()) else {
            continue;
        };
        if let Some(reason) = &r.remote_hold {
            return Some(reason.clone());
        }
        let load = PartnerStore::open_default().load_for(&r.device.device_id);
        if let Some(other) = load
            .records
            .iter()
            .filter(|record| key(record) < own && pair(record).as_ref() == Some(&want))
            .min_by_key(|r| key(r))
        {
            return Some(resting(other));
        }
    }
    None
}

pub fn record_hold(record: &PartnerRecord) -> Option<String> {
    let want = pair(record)?;
    if let Some(winner) = PartnerStore::open_default().winning_counterpart(record) {
        return Some(resting(&winner));
    }
    for id in ids() {
        let Ok(l) = Links::load(&id) else { continue };
        if (l.coordinator.device_id.as_str(), id.as_str()) < key(record)
            && l.routes.iter().any(|r| {
                !r.removed
                    && r.device.device_id == record.coordinator.device_id
                    && known_pair(r.digest.as_deref(), r.other_digest.as_deref()).as_ref()
                        == Some(&want)
            })
        {
            return Some(format!(
                "Ruht: dasselbe Ordnerpaar führt {} (Setup {id})",
                l.coordinator.label
            ));
        }
    }
    None
}

pub fn own_notes(job: &SyncJob) -> Vec<String> {
    if vault_on_share(job, &|site| {
        crate::vault::RegistryStore::open_default()
            .resolve(site)
            .ok()
            .map(|s| s.location)
    }) {
        return vec![
            "Gegenstück: keines – Tresorinhalt auf dem Share-Gerät ist verschlüsselt".into(),
        ];
    }
    let links = current(job);
    let mut notes = Vec::new();
    for side in counterpart_sides(job) {
        let route = links.as_ref().and_then(|l| {
            l.routes
                .iter()
                .find(|r| !r.removed && r.share_side() == side)
        });
        let Some(route) = route else {
            notes.push(format!(
                "Gegenstück auf {}: noch nicht bestätigt",
                side.target.endpoint_prefix()
            ));
            continue;
        };
        let status = route.error.clone().unwrap_or_else(|| {
            chrono::DateTime::from_timestamp_millis(route.last_ms)
                .filter(|_| route.last_ms > 0)
                .map(|t| {
                    format!(
                        "zuletzt {}",
                        t.with_timezone(&chrono::Local).format("%d.%m.%Y %H:%M")
                    )
                })
                .unwrap_or_else(|| "noch nicht bestätigt".into())
        });
        notes.push(format!(
            "Gegenstück auf {}: {} · {status}",
            route.device.label, route.place
        ));
        if route.last_ms > 0 && (route.digest.is_none() || route.other_digest.is_none()) {
            notes.push(
                "Doppelprüfung nicht möglich: kein eindeutiger lokaler Ordner für beide Seiten"
                    .into(),
            );
        }
    }
    if let Some(hold) = held_reason(job) {
        notes.push(hold)
    }
    notes
}
