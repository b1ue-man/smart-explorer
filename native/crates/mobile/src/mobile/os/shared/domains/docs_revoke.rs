//! Revocation of `SeDocumentsProvider` roots, engines, open descriptors and
//! cached listings when connections, Google Drive accounts, Share contacts,
//! Share rooms or pinned identities are removed or changed (`R2-4-005`,
//! `R2-4-006`).
use super::docs;
use super::docs_engines;
use super::docs_ids::RootId;
use super::docs_io;
use super::docs_vault;
use crate::connect::RemovedEndpointScope;
use crate::mount::{device_key_of, PeerMountTarget};

pub(super) fn withdraw_root(root: &RootId) {
    docs_vault::withdraw(root, &docs::root_changed);
}

pub(super) fn withdraw_connection(account: &str) {
    withdraw_root(&RootId::Conn(account.to_string()));
}

pub(super) fn withdraw_gdrive() {
    withdraw_root(&RootId::GDrive);
}

pub(super) fn withdraw_scope(scope: &RemovedEndpointScope) {
    let roots = docs_engines::matching_open_roots(&|root| match root {
        RootId::Conn(account) => scope.matches_key(account),
        RootId::GDrive => scope.matches_key("gdrive://"),
        RootId::Devices | RootId::Vault(_) => false,
    });
    for root in roots {
        withdraw_root(&root);
    }
}

pub(super) fn withdraw_device_keys(predicate: &dyn Fn(&str) -> bool) {
    docs_io::revoke_device_keys(predicate);
    let slots = docs_engines::close_device_keys(predicate);
    drop(slots);
    docs::forget_device_listings(predicate);
}

pub(super) fn withdraw_direct_contact(contact_id: &str) {
    let target = PeerMountTarget::Direct {
        contact_id: contact_id.to_string(),
    };
    let expected = device_key_of(&target);
    withdraw_device_keys(&|key| key == expected);
}

pub(super) fn withdraw_room_member(room_ids: &[&str], device_id: &str) {
    let keys: Vec<String> = room_ids
        .iter()
        .filter(|rid| !rid.is_empty())
        .map(|rid| {
            device_key_of(&PeerMountTarget::RoomDevice {
                room_id: (*rid).to_string(),
                device_id: device_id.to_string(),
            })
        })
        .collect();
    withdraw_device_keys(&|key| keys.iter().any(|candidate| candidate == key));
}

pub(super) fn withdraw_room(room_ids: &[&str], member_device_ids: &[String]) {
    let mut exact_keys = Vec::new();
    let mut prefixes = Vec::new();
    for rid in room_ids.iter().copied().filter(|rid| !rid.is_empty()) {
        for did in member_device_ids {
            exact_keys.push(device_key_of(&PeerMountTarget::RoomDevice {
                room_id: rid.to_string(),
                device_id: did.clone(),
            }));
        }
        let probe = device_key_of(&PeerMountTarget::RoomDevice {
            room_id: rid.to_string(),
            device_id: "x".to_string(),
        });
        if let Some(prefix) = probe.strip_suffix('x').filter(|p| !p.is_empty()) {
            prefixes.push(prefix.to_string());
        }
    }
    withdraw_device_keys(&|key| {
        exact_keys.iter().any(|candidate| candidate == key)
            || prefixes.iter().any(|prefix| key.starts_with(prefix))
    });
}
