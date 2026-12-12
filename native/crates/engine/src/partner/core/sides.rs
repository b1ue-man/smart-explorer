//! Which sides of a setup have a counterpart (plan C3): every
//! `share://direct/…` or `share://room/…` side of a general setup. Vault
//! jobs have none: the device of a vault site holds ciphertext only and the
//! keys stay with the coordinator (B-11). A general setup has no `vault://`
//! side: the endpoint check refuses it (`connect/core/location.rs`,
//! `VAULT_SIDE_REFUSED`).
use super::types::{Relation, Side};
use crate::share::PeerOpenTarget;
use crate::syncjobs::{JobKind, SyncJob};

/// One Share side of a setup: its side, device and Share place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShareSide {
    pub side: Side,
    pub target: PeerOpenTarget,
    pub place: String,
}

impl ShareSide {
    /// How the coordinator reaches the device of this side.
    pub fn relation(&self) -> Relation {
        match &self.target {
            PeerOpenTarget::Direct { .. } => Relation::Direct,
            PeerOpenTarget::RoomDevice { room_id, .. } => Relation::Room {
                room_id: room_id.clone(),
            },
        }
    }
}

/// The sides of `job` that get a counterpart.
pub fn counterpart_sides(job: &SyncJob) -> Vec<ShareSide> {
    if job.kind != JobKind::General {
        return Vec::new();
    }
    [(Side::A, &job.source), (Side::B, &job.target)]
        .into_iter()
        .filter_map(|(side, locator)| {
            PeerOpenTarget::from_endpoint(locator).map(|(target, place)| ShareSide {
                side,
                target,
                place,
            })
        })
        .collect()
}

/// The locator of `side` in `job`.
pub fn locator(job: &SyncJob, side: Side) -> &str {
    match side {
        Side::A => &job.source,
        Side::B => &job.target,
    }
}

/// Whether a site of the vault job `job` lies on a Share device (C3 note
/// „keines – Tresorinhalt auf <Gerät> ist verschlüsselt“); `vault_place`
/// names a vault site's location. `false` for a general setup.
pub fn vault_on_share(job: &SyncJob, vault_place: &dyn Fn(&str) -> Option<String>) -> bool {
    if job.kind != JobKind::Vault {
        return false;
    }
    [&job.vault_site_a, &job.vault_site_b]
        .into_iter()
        .filter_map(|site| vault_place(site))
        .any(|place| place.starts_with("share://"))
}
