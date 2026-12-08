//! Plan C1 „Orte der anderen Mitglieder“ (B3-14): `status` names a device
//! „nicht verbunden: <Grund>“ when this device has no accepted direct
//! contact with it or the share its pair needs is missing. Records,
//! contacts and share checks are built here; nothing is read or written.
use super::*;
use crate::project::core::types::{Member, ProjectShared, Role, SharedMember};

fn contact(contact_id: &str, device_id: &str, name: &str) -> ContactKey {
    ContactKey {
        contact_id: contact_id.into(),
        display_name: name.into(),
        device_id: device_id.into(),
        public_key: format!("pk-{device_id}"),
    }
}

fn member(device_id: &str, label: &str, location: &str) -> Member {
    Member {
        device_id: device_id.into(),
        label: label.into(),
        location: location.into(),
    }
}

/// `Demo` with the hub `dev-hub` and the members `dev-x`, `dev-y`, `dev-z`.
fn record(role: Role, members: Vec<Member>) -> ProjectRecord {
    let mut shared = ProjectShared::new(
        "0123456789abcdef0123456789abcdef".into(),
        "Demo".into(),
        "dev-hub".into(),
        "PC".into(),
    );
    shared.members = [("dev-x", "Laptop"), ("dev-y", "Tablet"), ("dev-z", "Alt")]
        .iter()
        .map(|(device_id, label)| SharedMember {
            device_id: (*device_id).into(),
            label: (*label).into(),
            export: "proj".into(),
            path: String::new(),
        })
        .collect();
    ProjectRecord {
        id: shared.id.clone(),
        name: "Demo".into(),
        root: "/p".into(),
        role,
        hub_device_id: "dev-hub".into(),
        members,
        shared: Some(shared),
    }
}

fn gap(text: &str) -> ShareCheck {
    ShareCheck {
        missing: vec![text.to_string()],
        ..ShareCheck::default()
    }
}

#[test]
fn project_sync_task_status_names_unconnected_devices() {
    let complete = ShareCheck::default();
    // Hub: each member by its stored Direct location.
    let hub = record(
        Role::Hub,
        vec![
            member("dev-x", "Laptop", "share://direct/c-x/proj"),
            member("dev-y", "Tablet", "share://direct/c-gone/proj"),
            member("dev-z", "Alt", "share://direct/c-y/proj"),
        ],
    );
    let contacts = vec![
        contact("c-x", "dev-x", "Laptop"),
        contact("c-y", "dev-y", "Tablet"),
    ];
    let ok = Some(&complete);
    assert_eq!(connection(&hub, "dev-x", &contacts, ok), CONNECTED);
    assert_eq!(connection(&hub, "dev-y", &contacts, ok), NO_CONTACT);
    let other = connection(&hub, "dev-z", &contacts, ok);
    assert!(other.contains("„Tablet“ eines anderen Geräts"), "{other}");
    // Without an export of the hub's folder no member reads it.
    let missing = gap("Keine Direkt-Freigabe enthält den Projektordner /p.");
    assert_eq!(
        connection(&hub, "dev-x", &contacts, Some(&missing)),
        "nicht verbunden: Keine Direkt-Freigabe enthält den Projektordner /p."
    );
    // Shares not checkable: the contact decides.
    assert_eq!(connection(&hub, "dev-x", &contacts, None), CONNECTED);
    // `devices` lists every other device with its connection.
    let listed = devices(&hub, "dev-hub", &contacts, &WorkFile::default(), ok);
    let named: Vec<(&str, &str)> = listed
        .iter()
        .map(|device| (device.device_id.as_str(), device.connection.as_str()))
        .collect();
    assert_eq!(&named[..2], &[("dev-x", CONNECTED), ("dev-y", NO_CONTACT)]);
    assert_eq!(listed.len(), 3);

    // Member `dev-x`: the hub by its location, another member by an own
    // direct contact.
    let own = record(
        Role::Member,
        vec![member("dev-hub", "PC", "share://direct/c-hub/proj")],
    );
    let to_hub = vec![contact("c-hub", "dev-hub", "PC")];
    assert_eq!(connection(&own, "dev-hub", &to_hub, ok), CONNECTED);
    // The hub does not see this device's export: the pair stops.
    let hidden = gap("Das Hauptgerät PC sieht die Freigabe „Arbeit“ nicht.");
    assert_eq!(
        connection(&own, "dev-hub", &to_hub, Some(&hidden)),
        "nicht verbunden: Das Hauptgerät PC sieht die Freigabe „Arbeit“ nicht."
    );
    // This device's shares do not concern the pair of another member.
    assert_eq!(
        connection(&own, "dev-y", &to_hub, Some(&hidden)),
        NO_CONTACT
    );
    let with_y = vec![
        contact("c-hub", "dev-hub", "PC"),
        contact("c-y", "dev-y", "Tablet"),
    ];
    assert_eq!(connection(&own, "dev-y", &with_y, Some(&hidden)), CONNECTED);
    // Without the hub's location.
    let lost = record(Role::Member, Vec::new());
    let text = connection(&lost, "dev-hub", &to_hub, ok);
    assert!(text.contains("keinen Ort des Hauptgeräts"), "{text}");
    let listed = devices(&own, "dev-x", &with_y, &WorkFile::default(), ok);
    assert!(listed[0].hub && listed[0].connection == CONNECTED);
    assert!(listed.iter().all(|device| device.device_id != "dev-x"));
}
