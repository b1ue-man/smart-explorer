//! Resolve only stored, pinned peers. An outgoing connection alone is
//! never a grant on the coordinator's other endpoint.
use std::path::{Component, Path, PathBuf};

use crate::partner::{counterpart_sides, DeviceRef, Relation, Rights};
use crate::share::{
    DirectAccessState, DirectGrantState, PeerOpenTarget, ShareProfiles, SharedRoot,
};
use crate::syncjobs::SyncJob;

#[derive(Clone, Debug)]
pub(crate) struct Peer {
    pub device: DeviceRef,
    pub key: String,
    pub relation: Relation,
}

pub(crate) fn peer(profiles: &ShareProfiles, target: &PeerOpenTarget) -> Option<Peer> {
    let (id, name, key, relation) = match target {
        PeerOpenTarget::Direct { contact_id } => {
            let contact = profiles
                .direct_contacts
                .iter()
                .find(|c| c.id == *contact_id && c.access_state == DirectAccessState::Accepted)?;
            (
                contact.remote_device_id.as_ref()?,
                &contact.display_name,
                contact.remote_public_key.as_ref()?,
                Relation::Direct,
            )
        }
        PeerOpenTarget::RoomDevice { room_id, device_id } => {
            let room = profiles
                .rooms
                .iter()
                .find(|r| r.auto_join && (r.room_id == *room_id || r.id == *room_id))?;
            let member = room
                .members
                .iter()
                .find(|m| m.is_admitted() && m.device_id == *device_id)?;
            (
                &member.device_id,
                &member.device_name,
                &member.public_key,
                Relation::Room {
                    room_id: room.room_id.clone(),
                },
            )
        }
    };
    if id.is_empty() || id == super::run_requests::LOCAL || key.is_empty() {
        return None;
    }
    Some(Peer {
        device: DeviceRef {
            device_id: id.clone(),
            label: if name.trim().is_empty() { id } else { name }.clone(),
        },
        key: key.clone(),
        relation,
    })
}

pub fn is_current_peer(job: &SyncJob, device_id: &str) -> bool {
    ShareProfiles::load_checked(None).is_ok_and(|profiles| {
        counterpart_sides(job).iter().any(|side| {
            peer(&profiles, &side.target).is_some_and(|p| p.device.device_id == device_id)
        })
    })
}

pub(crate) fn related(profiles: &ShareProfiles, id: &str, relation: &Relation) -> bool {
    match relation {
        Relation::Direct => profiles
            .direct_grants
            .iter()
            .any(|g| g.device_id == id && g.state == DirectGrantState::Accepted),
        Relation::Room { room_id } => profiles.rooms.iter().any(|r| {
            r.auto_join
                && r.room_id == *room_id
                && r.members
                    .iter()
                    .any(|m| m.device_id == id && m.is_admitted())
        }),
    }
}

/// Do not treat a stored connection alias, UNC, a vault mount or an
/// unresolved parent escape as a folder exported by this device.
pub(crate) fn local_place(locator: &str) -> Option<PathBuf> {
    let path = crate::connect::local_endpoint_path(locator).ok()??;
    if crate::net::is_unc(&path) || !Path::new(&path).is_absolute() {
        return None;
    }
    let path = crate::project::resolve_existing(Path::new(&path));
    if path.components().any(|c| c == Component::ParentDir)
        || crate::vault::vault_mount_of(&path).is_some()
    {
        return None;
    }
    Some(path)
}

pub(crate) fn rights(profiles: &ShareProfiles, partner: &Peer, locator: &str) -> Rights {
    let Some(path) = local_place(locator) else {
        return Rights::None;
    };
    let Some(path) = path.to_str() else {
        return Rights::None;
    };
    let folder = crate::project::ProjectFolder::new(path);
    let at = |roots: &[SharedRoot], write: bool| {
        folder
            .containing(roots)
            .into_iter()
            .map(|root| {
                if write && root.access.allows_write() {
                    Rights::Write
                } else {
                    Rights::Read
                }
            })
            .max()
            .unwrap_or_default()
    };
    let id = &partner.device.device_id;
    let mut result = Rights::None;
    for grant in &profiles.direct_grants {
        if grant.state == DirectGrantState::Accepted
            && grant.device_id == *id
            && grant.public_key == partner.key
        {
            let visible = profiles.default_direct_exports.visible_to(id, &partner.key);
            result = result.max(at(&visible.roots, grant.write));
        }
    }
    for room in &profiles.rooms {
        if room.auto_join
            && room.members.iter().any(|member| {
                member.device_id == *id && member.public_key == partner.key && member.is_admitted()
            })
        {
            result = result.max(at(&room.exports.roots, room.policy.members_may_write));
        }
    }
    result
}

#[cfg(test)]
#[path = "rights_tests.rs"]
mod tests;
