//! What a coordinator announces for one setup and one Share side (plan C3,
//! C4 `PartnerUpdate.record`): the settings with the sides as Share place
//! and display, the status as counts and kinds, the device's right on the
//! other side. Nothing of it names a physical path of the coordinator or a
//! credential (Tor 1 B-07, R2 B-07; P-26).
use super::display::announced_settings;
use super::invert::announced_status;
use super::sides::ShareSide;
use super::types::{OtherSide, PartnerAnnouncement, Rights};
use crate::syncjobs::{JobState, SyncJob};

/// What the coordinator knows besides the setup.
pub struct AnnounceFacts<'a> {
    /// The coordinator's own name.
    pub coordinator_label: &'a str,
    /// The display of the other side (`display_other`).
    pub other_display: String,
    /// The device of the other side when it is the coordinator or a third
    /// Share device.
    pub other_device_id: Option<String>,
    /// Digest of the other side as its owner computed it (C6).
    pub other_digest: Option<String>,
    pub state: &'a JobState,
    pub running: bool,
    /// The receiving device's right on the other side (`rights`, C5).
    pub rights: Rights,
}

/// The announcement of `job` to the device of `own`.
pub fn announcement(
    job: &SyncJob,
    own: &ShareSide,
    facts: &AnnounceFacts<'_>,
) -> PartnerAnnouncement {
    let (settings, has_commands) =
        announced_settings(job, own.side, &own.place, &facts.other_display);
    PartnerAnnouncement {
        coordinator_label: facts.coordinator_label.to_string(),
        relation: own.relation(),
        own_side: own.side,
        own_place: own.place.clone(),
        other: OtherSide {
            display: facts.other_display.clone(),
            device_id: facts.other_device_id.clone(),
            digest: facts.other_digest.clone(),
        },
        settings,
        has_commands,
        status: announced_status(job, facts.state, facts.running, own.side),
        project: job.project.clone(),
        rights: facts.rights,
    }
}
