//! Joining a project (plan C1 „Beitritt mit Zustimmung und belegter
//! Identität“, „Nur Direktkontakte“, „Folgenummern“, „Auflösen“; B-05,
//! B2-04, B2-12): `join` on member X reads the hub's signed `project.json`
//! through the hub's export and writes its own signed `member.json` and a
//! fresh state file into its own folder; `add_member` on the hub checks
//! that `member.json` against the direct contact the user names (explicit
//! consent) and adds the member and its setups; `adopt_shared` takes a new
//! `project.json` over on a member, or removes its part once the hub
//! dissolved the project. Nothing here writes into another device's folder.
use std::path::Path;

use serde::Serialize;

use super::{
    apply_setups, checked_shares, hub_record, no_shared, prepare_new_folder, publish_shared,
    refuse_during_order, ORDER_MEMBERS, SERVICE_DOWN,
};
use crate::project::core::files::{FileKind, MemberFile};
use crate::project::core::types::{
    is_project_id, Member, ProjectProtection, ProjectRecord, ProjectShared, Role, SharedMember,
    PROJECT_DIR,
};
use crate::project::core::work::WorkFile;
use crate::project::os::env::{now_ms, open_location, own_backend, Env};
use crate::project::os::member_state::{self, OwnPlace, READ_LIMIT};
use crate::project::os::share_check::{self, ShareCheck};
use crate::project::os::share_keys::ContactKey;
use crate::project::os::shared_files::{self, Checked};
use crate::vfs::Backend;

use place::{find_member_folder, no_direct_contact, read_member_file, spot, Spot};

#[path = "members_place.rs"]
mod place;

/// Why a device that is no accepted direct contact cannot take part (C1
/// „Nur Direktkontakte“, B2-04).
const DIRECT_ONLY: &str = "Project Sync verbindet nur Direktkontakte; in einem Raum dürfen alle \
Raummitglieder schreiben, sobald der Raum Schreiben erlaubt";
/// Prefix of a direct contact's Share location.
const DIRECT_PREFIX: &str = "share://direct/";
/// Most export roots and folders below one export `add_member` looks at.
const SEARCH_LIMIT: usize = 200;

/// What `join` reports (D „Engine-Vertrag“).
#[derive(Clone, Debug, Serialize)]
pub struct JoinReport {
    pub record: ProjectRecord,
    /// The member's exports of its project folder (C8).
    pub shares: ShareCheck,
    pub hints: Vec<String>,
}

/// What `add_member` reports (D „Engine-Vertrag“).
#[derive(Clone, Debug, Serialize)]
pub struct MemberReport {
    pub record: ProjectRecord,
    /// The hub's exports of the project folder (C8).
    pub shares: ShareCheck,
    pub hints: Vec<String>,
}

/// What `adopt_shared` found at the hub's `project.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Adopted {
    /// The last processed definition again.
    Unchanged,
    /// A newer definition, now this device's copy.
    Updated,
    /// The hub dissolved the project; this device's part is removed.
    Dissolved,
    /// Not validly read (missing, transfer, time limit, signature, smaller
    /// sequence number); the copy stays.
    Unreadable(String),
}

/// Member X (C1 „Beitritt“ Schritt 1): reads the hub's `project.json`
/// through `hub_folder` (`share://direct/<hub_contact>/<export>/<path>`),
/// checked with the key of the direct contact `hub_contact`, takes over or
/// creates `folder`, saves this device's part and writes the signed
/// `member.json` and a fresh state file into `folder`.
pub fn join(
    env: &Env,
    hub_contact: &str,
    hub_folder: &str,
    folder: &str,
) -> Result<JoinReport, String> {
    let contact = env
        .contact(hub_contact)
        .cloned()
        .ok_or_else(|| no_direct_contact(hub_contact))?;
    if contact.device_id == env.own_id() {
        return Err(format!(
            "Kontakt `{hub_contact}` ist dieses Gerät selbst – den Direktkontakt des Hauptgeräts angeben."
        ));
    }
    spot(hub_folder, hub_contact)?;
    let hub_id = contact.device_id.clone();
    let (shared, seq) = read_hub_project(env, hub_folder, &hub_id)?;
    if env.store.read_record(&shared.id).is_ok() {
        return Err(format!(
            "Projekt {} ist auf diesem Gerät schon eingetragen – `project status {}` zeigt es; neu beitreten erst nach `project leave`.",
            shared.name, shared.name
        ));
    }
    let root = prepare_new_folder(env, &shared.name, folder)?;
    let hub_label = if shared.hub_label.trim().is_empty() {
        contact.display_name.clone()
    } else {
        shared.hub_label.clone()
    };
    let record = ProjectRecord {
        id: shared.id.clone(),
        name: shared.name.clone(),
        root,
        role: Role::Member,
        hub_device_id: hub_id.clone(),
        members: vec![Member {
            device_id: hub_id.clone(),
            label: hub_label.clone(),
            location: hub_folder.to_owned(),
        }],
        shared: Some(shared),
        protection: ProjectProtection::Off,
    };
    let saved = (|| -> Result<(), String> {
        let _guard = env.store.lock()?;
        env.store.save_locked(&record)?;
        env.store.update_work_locked(&record.id, |work| {
            work.mark_processed(&hub_id, FileKind::Project.name(), seq);
            Ok(())
        })
    })();
    if let Err(error) = saved {
        let _ = env.store.remove(&record.id);
        return Err(error);
    }
    let backend = own_backend(&record);
    let place = OwnPlace {
        backend: &*backend,
        root: &record.root,
        project_id: &record.id,
        hub_id: &hub_id,
    };
    let member = MemberFile {
        label: env.device_label.clone(),
        se_version: env!("CARGO_PKG_VERSION").to_owned(),
    };
    if let Err(error) =
        member_state::write_join_files(&env.store, &place, &*env.keys, now_ms(), &member)
    {
        let _ = env.store.remove(&record.id);
        return Err(format!(
            "Beitrittsdateien nicht geschrieben: {error} – Schreibrecht im Ordner {} prüfen und erneut beitreten.",
            record.root
        ));
    }
    let shares = checked_shares(share_check::check_member(&record.root, &hub_id));
    let hints = vec![format!(
        "Auf dem Hauptgerät `add_member` mit diesem Gerät ausführen ({hub_label}: Direktkontakt von {}; ohne Ortsangabe sucht es `member.json` in dessen Freigaben).",
        env.device_label
    )];
    Ok(JoinReport {
        record,
        shares,
        hints,
    })
}

/// The hub's `project.json` at `hub_folder`, checked as a file of the hub
/// `hub_id` (signature with its contact key), with its sequence number.
fn read_hub_project(
    env: &Env,
    hub_folder: &str,
    hub_id: &str,
) -> Result<(ProjectShared, i64), String> {
    let place = shared_files::shared_path(hub_folder);
    let (backend, root) = open_location(hub_folder).map_err(|error| {
        format!("Ort des Hauptgeräts {hub_folder} nicht erreichbar: {error} – Freigabe und Verbindung prüfen.")
    })?;
    let file =
        shared_files::read_signed_within(backend, &shared_files::shared_path(&root), READ_LIMIT)
            .map_err(|error| {
                format!(
            "{place} nicht lesbar: {error} – Verbindung zum Hauptgerät prüfen und erneut aufrufen."
        )
            })?
            .ok_or_else(|| format!("{place} fehlt – den Projektordner des Hauptgeräts angeben."))?;
    let project_id = file.project_id.clone();
    if !is_project_id(&project_id) {
        return Err(format!(
            "ungültige Projektdatei {place}: keine Projekt-ID – abgelehnt."
        ));
    }
    let checked = shared_files::check::<ProjectShared>(
        &*env.keys,
        Some(file),
        &project_id,
        FileKind::Project,
        hub_id,
        &WorkFile::default(),
    );
    let (seq, shared) = match checked {
        Checked::New { seq, value } | Checked::Unchanged { seq, value } => (seq, value),
        Checked::Refused(reason) => {
            return Err(format!(
                "ungültige Projektdatei {place}: {reason} – der Kontakt ist nicht das Hauptgerät dieses Projekts oder die Datei ist gefälscht."
            ))
        }
        Checked::Missing => return Err(format!("{place} fehlt – den Projektordner des Hauptgeräts angeben.")),
    };
    if shared.id != project_id || shared.hub_device_id != hub_id {
        return Err(format!(
            "ungültige Projektdatei {place}: Projekt-ID oder Hauptgerät im Inhalt weicht ab – abgelehnt."
        ));
    }
    if shared.dissolved {
        return Err(format!(
            "Projekt {} ist aufgelöst – kein Beitritt möglich.",
            shared.name
        ));
    }
    Ok((shared, seq))
}

/// Hub: takes the member behind the direct contact `contact` into the
/// project after checking its signed `member.json` (C1 „Beitritt“ Schritt
/// 2); `member_folder` is its project folder as a Share location, found in
/// the contact's exports when omitted.
pub fn add_member(
    env: &Env,
    project: &str,
    contact: &str,
    member_folder: Option<&str>,
) -> Result<MemberReport, String> {
    let record = hub_record(env, project)?;
    let contact = env
        .contact(contact)
        .cloned()
        .ok_or_else(|| no_direct_contact(contact))?;
    if contact.device_id == env.own_id() {
        return Err(format!(
            "Kontakt `{}` ist dieses Gerät selbst – den Direktkontakt des Mitglieds angeben.",
            contact.contact_id
        ));
    }
    refuse_during_order(env, &record.id, ORDER_MEMBERS)?;
    let location = match member_folder.map(str::trim).filter(|text| !text.is_empty()) {
        Some(location) => location.to_owned(),
        None => find_member_folder(&record, &contact)?,
    };
    let place = spot(&location, &contact.contact_id)?;
    let (label, member_seq) = read_member_file(env, &record, &contact, &location)?;
    let (export, path) = match place {
        Spot::Share { export, path } => (export, path),
        Spot::Local => (String::new(), location.clone()),
    };
    let device_id = contact.device_id.clone();
    let updated = {
        let _guard = env.store.lock()?;
        refuse_during_order(env, &record.id, ORDER_MEMBERS)?;
        let mut current = env.store.read_record(&record.id)?;
        let name = current.name.clone();
        let shared = current.shared.as_mut().ok_or_else(|| no_shared(&name))?;
        shared
            .members
            .retain(|member| member.device_id != device_id);
        shared.members.push(SharedMember {
            device_id: device_id.clone(),
            label: label.clone(),
            export,
            path,
        });
        current
            .members
            .retain(|member| member.device_id != device_id);
        current.members.push(Member {
            device_id: device_id.clone(),
            label,
            location,
        });
        env.store.save_locked(&current)?;
        env.store.update_work_locked(&current.id, |work| {
            member_state::adopt_member(work, &device_id, member_seq);
            Ok(())
        })?;
        current
    };
    publish_shared(env, &updated)?;
    apply_setups(&updated)?;
    let members: Vec<String> = updated
        .members
        .iter()
        .map(|member| member.device_id.clone())
        .collect();
    let shares = checked_shares(share_check::check_hub(&updated.root, &members));
    let mut hints = Vec::new();
    if !crate::daemon::is_running() {
        hints.push(SERVICE_DOWN.to_owned());
    }
    Ok(MemberReport {
        record: updated,
        shares,
        hints,
    })
}

/// Member: reads the hub's `project.json` through the hub's location
/// (time limit [`READ_LIMIT`], without the store lock), then under the
/// lock compares its sequence number with the last processed one (C1:
/// greater = new and taken over, equal = unchanged, smaller = refused and
/// noted). `dissolved` removes this device's part. On the hub nothing
/// changes.
pub fn adopt_shared(env: &Env, record: &ProjectRecord) -> Result<Adopted, String> {
    if record.is_hub() {
        return Ok(Adopted::Unchanged);
    }
    let Some(location) = record.hub_location() else {
        return Ok(Adopted::Unreadable(
            "Ort des Hauptgeräts fehlt im Projekteintrag".into(),
        ));
    };
    let place = shared_files::shared_path(location);
    let read = open_location(location).and_then(|(backend, root)| {
        shared_files::read_signed_within(backend, &shared_files::shared_path(&root), READ_LIMIT)
    });
    let file = match read {
        Ok(Some(file)) => file,
        Ok(None) => return Ok(Adopted::Unreadable(format!("{place} fehlt"))),
        Err(error) => return Ok(Adopted::Unreadable(format!("{place}: {error}"))),
    };
    let hub_id = record.hub_device_id.as_str();
    let guard = env.store.lock()?;
    let mut work = env.store.work_file(&record.id)?;
    let checked = shared_files::check::<ProjectShared>(
        &*env.keys,
        Some(file),
        &record.id,
        FileKind::Project,
        hub_id,
        &work,
    );
    let (seq, shared) = match checked {
        Checked::New { seq, value } => (seq, value),
        Checked::Unchanged { .. } => return Ok(Adopted::Unchanged),
        Checked::Missing => return Ok(Adopted::Unreadable(format!("{place} fehlt"))),
        Checked::Refused(reason) => {
            work.push_refused(format!("ungültige Projektdatei {place}: {reason}"));
            env.store.set_work_file_locked(&record.id, &work)?;
            return Ok(Adopted::Unreadable(reason));
        }
    };
    if shared.id != record.id || shared.hub_device_id != record.hub_device_id {
        let reason = "Projekt-ID oder Hauptgerät im Inhalt weicht ab".to_owned();
        work.push_refused(format!("ungültige Projektdatei {place}: {reason}"));
        env.store.set_work_file_locked(&record.id, &work)?;
        return Ok(Adopted::Unreadable(reason));
    }
    if shared.dissolved {
        // `remove` takes the store lock itself.
        drop(guard);
        env.store.remove(&record.id)?;
        return Ok(Adopted::Dissolved);
    }
    work.mark_processed(hub_id, FileKind::Project.name(), seq);
    let mut current = env.store.read_record(&record.id)?;
    if !shared.hub_label.trim().is_empty() {
        for member in current
            .members
            .iter_mut()
            .filter(|member| member.device_id == hub_id)
        {
            member.label = shared.hub_label.clone();
        }
    }
    current.shared = Some(shared);
    env.store.save_locked(&current)?;
    env.store.set_work_file_locked(&record.id, &work)?;
    Ok(Adopted::Updated)
}
