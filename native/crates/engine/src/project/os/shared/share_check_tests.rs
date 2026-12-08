//! Share checks of Project Sync (C8): missing exports and rights, further
//! writers on a member, further readers on the hub. The Share profiles are
//! built here; no profile file is read and no folder is created.
use super::*;
use crate::share::connection_rights::FolderChoice;
use crate::share::{
    DirectContact, ExecGrant, ExportAccess, RoomPolicy, ShareExportConfig, ShareStatus,
};

/// A path below the temporary directory that does not exist: exports and
/// project folders resolve the same way (`resolve_existing`) without files.
fn absent(name: &str) -> PathBuf {
    std::env::temp_dir()
        .join("se-project-share-check-absent")
        .join(name)
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// An export of `absent(name)`.
fn export(label: &str, name: &str, access: ExportAccess) -> SharedRoot {
    SharedRoot::new(label, text(&absent(name))).with_access(access)
}

fn grant(device_id: &str, name: &str, write: bool) -> DirectGrant {
    DirectGrant {
        device_id: device_id.into(),
        device_name: name.into(),
        public_key: format!("pk-{device_id}"),
        fingerprint: format!("fp-{device_id}"),
        node_id: format!("node-{device_id}"),
        state: DirectGrantState::Accepted,
        updated_at: 1,
        exec: ExecGrant::default(),
        write,
    }
}

fn contact(device_id: &str, name: &str) -> DirectContact {
    serde_json::from_value(serde_json::json!({
        "id": format!("contact-{device_id}"),
        "display_name": name,
        "lookup_id": format!("lookup-{device_id}"),
        "expected_fingerprint": format!("fp-{device_id}"),
        "remote_device_id": device_id,
        "remote_public_key": format!("pk-{device_id}"),
        "auto_connect": true,
        "auto_open": false,
        "last_seen": null,
    }))
    .expect("Direct contact")
}

fn room(name: &str, root: SharedRoot, members_may_write: bool) -> RoomProfile {
    let mut policy = RoomPolicy::new_room();
    policy.members_may_write = members_may_write;
    RoomProfile {
        id: format!("profile-{name}"),
        name: name.into(),
        room_id: format!("room-{name}"),
        auto_join: true,
        last_seen: None,
        status: ShareStatus::default(),
        members: Vec::new(),
        exports: ShareExportConfig {
            roots: vec![root],
            ..ShareExportConfig::default()
        },
        policy,
    }
}

fn profiles(roots: Vec<SharedRoot>, grants: Vec<DirectGrant>) -> ShareProfiles {
    let mut profiles = ShareProfiles::default();
    profiles.default_direct_exports.roots = roots;
    profiles.direct_grants = grants;
    profiles
}

#[test]
fn project_sync_task_member_without_matching_export_is_missing() {
    let folder = text(&absent("work/app"));
    let elsewhere = profiles(
        vec![export("Andere", "other", ExportAccess::ReadWrite)],
        vec![grant("hub", "Hauptgerät", true)],
    );
    let check = check_member_in(&elsewhere, &folder, "hub");
    assert_eq!(check.missing.len(), 1, "{check:?}");
    assert!(
        check.missing[0].contains("Freigabe mit Lesen und Schreiben"),
        "{check:?}"
    );
    assert!(check.other_writers.is_empty(), "{check:?}");
    assert_eq!(export_of(&elsewhere, &folder), None);

    // An export with the folder that only reads is missing too.
    let read_only = profiles(
        vec![export("Arbeit", "work", ExportAccess::ReadOnly)],
        vec![grant("hub", "Hauptgerät", true)],
    );
    let check = check_member_in(&read_only, &folder, "hub");
    assert_eq!(check.missing.len(), 1, "{check:?}");
    assert!(check.missing[0].contains("nur zum Lesen"), "{check:?}");
}

#[test]
fn project_sync_task_member_with_read_write_export_and_hub_write_is_complete() {
    let folder = text(&absent("work/app"));
    let mut share = profiles(
        vec![export("Arbeit", "work", ExportAccess::ReadWrite)],
        vec![grant("hub", "Hauptgerät", true)],
    );
    let complete = check_member_in(&share, &folder, "hub");
    assert!(complete.missing.is_empty(), "{complete:?}");
    assert!(complete.other_writers.is_empty(), "{complete:?}");
    assert!(complete.warnings.is_empty(), "{complete:?}");
    assert_eq!(
        export_of(&share, &folder),
        Some(("Arbeit".to_string(), "app".to_string()))
    );
    assert_eq!(
        export_of(&share, &text(&absent("work"))),
        Some(("Arbeit".to_string(), String::new()))
    );

    // Without „Darf schreiben“ the hub's write right is missing.
    share.direct_grants[0].write = false;
    let check = check_member_in(&share, &folder, "hub");
    assert_eq!(check.missing.len(), 1, "{check:?}");
    assert!(check.missing[0].contains("Darf schreiben"), "{check:?}");

    // A folder selection without the export hides it from the hub.
    share.direct_grants[0].write = true;
    share
        .default_direct_exports
        .set_device_folders("hub", "pk-hub", &FolderChoice::None)
        .expect("folder choice of the hub");
    let check = check_member_in(&share, &folder, "hub");
    assert_eq!(check.missing.len(), 1, "{check:?}");
    assert!(check.missing[0].contains("sieht die"), "{check:?}");

    // C9: the member's tick repeats the check; the log gets one line per
    // changed result, none for a first complete pass or a repeat.
    fn note(seen: &mut BTreeMap<String, Vec<String>>, check: &ShareCheck) -> Option<String> {
        changed_note(seen, "p1", "Demo", Ok(check.clone()))
    }
    let mut seen = BTreeMap::new();
    assert_eq!(note(&mut seen, &complete), None);
    let gap = note(&mut seen, &check).unwrap_or_default();
    assert!(gap.starts_with("Projekt Demo: Freigaben – "), "{gap}");
    assert!(gap.contains("sieht die"), "{gap}");
    assert_eq!(note(&mut seen, &check), None);
    let back = note(&mut seen, &complete).unwrap_or_default();
    assert!(back.contains("wieder vollständig"), "{back}");
    let failed = changed_note(&mut seen, "p1", "Demo", Err("kaputt".into()));
    assert!(failed.unwrap_or_default().contains("nicht prüfbar: kaputt"));
}

#[test]
fn project_sync_task_member_warns_about_second_direct_writer_by_name() {
    let folder = text(&absent("work/app"));
    let mut share = profiles(
        vec![export("Arbeit", "work", ExportAccess::ReadWrite)],
        vec![
            grant("hub", "Hauptgerät", true),
            grant("anna", "anna-laptop", true),
            grant("reader", "Leser", false),
            grant("hidden", "Versteckt", true),
        ],
    );
    share.direct_contacts.push(contact("anna", "Annas PC"));
    share
        .default_direct_exports
        .set_device_folders("hidden", "pk-hidden", &FolderChoice::None)
        .expect("folder choice of a Direct device");
    let check = check_member_in(&share, &folder, "hub");
    assert!(check.missing.is_empty(), "{check:?}");
    assert_eq!(check.other_writers, ["Annas PC (anna)"]);
    assert_eq!(check.warnings.len(), 1, "{check:?}");
    assert!(check.warnings[0].contains("Annas PC"), "{check:?}");
    assert!(
        check.warnings[0].contains("auch in `.git/hooks`, ändern"),
        "{check:?}"
    );
}

#[test]
fn project_sync_task_member_lists_room_whose_members_may_write() {
    let folder = text(&absent("work/app"));
    let mut share = profiles(
        vec![export("Arbeit", "work", ExportAccess::ReadWrite)],
        vec![grant("hub", "Hauptgerät", true)],
    );
    let team_export = export("Team", "work", ExportAccess::ReadWrite);
    share.rooms.push(room("Team", team_export.clone(), true));
    share.rooms.push(room("Lesend", team_export, false));
    let hooks_export = export("Haken", "work/app/.git/hooks", ExportAccess::ReadWrite);
    share.rooms.push(room("Haken", hooks_export, true));
    let check = check_member_in(&share, &folder, "hub");
    assert!(check.missing.is_empty(), "{check:?}");
    assert_eq!(check.other_writers.len(), 2, "{check:?}");
    assert!(check.other_writers[0].contains("Team"), "{check:?}");
    assert!(check.other_writers[1].contains("Haken"), "{check:?}");
    assert!(check.warnings[0].contains("Team"), "{check:?}");
}

#[test]
fn project_sync_task_hub_names_readers_that_are_not_members() {
    let folder = text(&absent("hub/app"));
    let mut share = profiles(
        vec![export("Projekte", "hub", ExportAccess::ReadOnly)],
        vec![
            grant("member", "Mitglied", false),
            grant("guest", "Gast", true),
            grant("blocked", "Gesperrt", false),
        ],
    );
    share.direct_grants[2].state = DirectGrantState::Ignored;
    let family_export = export("Fotos", "hub", ExportAccess::ReadOnly);
    share.rooms.push(room("Familie", family_export, false));
    let check = check_hub_in(&share, &folder, &["member".to_string()]);
    assert!(check.missing.is_empty(), "{check:?}");
    assert_eq!(
        check.other_readers,
        ["Gast (guest)", "Raum „Familie“ (alle Raummitglieder)"]
    );
    assert!(check.other_writers.is_empty(), "{check:?}");
    assert_eq!(check.warnings.len(), 1, "{check:?}");
    assert!(check.warnings[0].contains("`.env`"), "{check:?}");

    // Without a Direct export of the folder the hub misses it.
    let empty = profiles(Vec::new(), Vec::new());
    let check = check_hub_in(&empty, &folder, &[]);
    assert_eq!(check.missing.len(), 1, "{check:?}");
    assert!(check.other_readers.is_empty(), "{check:?}");
}

/// Tor 2 R1-N-06 (A-22, A-47): the hub names every member that lacks an
/// accepted grant or sight of an export containing the project folder,
/// with the next step and the consequence; a member with access is not
/// named, and without an export only the export is missing.
#[test]
fn project_sync_task_hub_warns_about_members_without_access() {
    let folder = text(&absent("hub/app"));
    let mut share = profiles(
        vec![export("Projekte", "hub", ExportAccess::ReadOnly)],
        vec![
            grant("ok", "Bereit", false),
            grant("blocked", "Gesperrt", false),
            grant("again", "Erneut", false),
            grant("hidden", "Verdeckt", false),
        ],
    );
    share.direct_grants[1].state = DirectGrantState::Ignored;
    share.direct_grants[2].state = DirectGrantState::Reconfirm;
    share
        .default_direct_exports
        .set_device_folders("hidden", "pk-hidden", &FolderChoice::None)
        .expect("folder choice of the hidden member");
    let members: Vec<String> = ["ok", "blocked", "again", "hidden", "unknown"]
        .into_iter()
        .map(String::from)
        .collect();
    let check = check_hub_in(&share, &folder, &members);
    assert!(check.missing.is_empty(), "{check:?}");
    let named = |part: &str| {
        check
            .warnings
            .iter()
            .filter(|warning| warning.contains(part))
            .count()
    };
    assert_eq!(named(MEMBER_EFFECT), 4, "{check:?}");
    assert_eq!(named("Mitglied Bereit"), 0, "{check:?}");
    assert_eq!(
        named("Mitglied Gesperrt (blocked) ist gesperrt"),
        1,
        "{check:?}"
    );
    assert_eq!(
        named("Mitglied Erneut (again) wartet auf neue Bestätigung"),
        1,
        "{check:?}"
    );
    assert_eq!(
        named("Mitglied Verdeckt (hidden) sieht die Freigabe „Projekte“"),
        1,
        "{check:?}"
    );
    assert_eq!(named("Mitglied unknown hat keinen Zugang"), 1, "{check:?}");

    // Without an export only the export is missing; no member is named.
    let empty = profiles(Vec::new(), share.direct_grants.clone());
    let check = check_hub_in(&empty, &folder, &members);
    assert_eq!(check.missing.len(), 1, "{check:?}");
    assert!(check.warnings.is_empty(), "{check:?}");
}
