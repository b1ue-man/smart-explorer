//! Members, settings and leaving of a project (plan C1 „Beitritt“,
//! „Auflösen“, C3, C8, C9 „Abhängigkeit vom Dienst“): `create` on the hub,
//! the joining (`join` on a member, `add_member` with the user's explicit
//! consent on the hub, `adopt_shared` on a member; `members_join.rs`),
//! `remove_member`, `leave` (on the hub: dissolve) and the hub's settings.
//! Only accepted direct contacts take part; room devices are refused (C1
//! „Nur Direktkontakte“). Every file one device leaves for another is
//! signed (`shared_files`); records, work files and marks change under the
//! store lock, reads over Share happen before it (C4 „Reihenfolge“).
use std::path::{Component, Path};

use serde::Serialize;

use super::answers::{self, HubPlace};
use super::env::{now_ms, own_backend, Env};
use super::freeze;
use super::jobs::{self, WantedSetup, HUB_REASON};
use super::member_state::{self, OwnPlace};
use super::share_check::ShareCheck;
use super::shared_files;
use super::store::{new_project_id, relative_below, resolve_existing};
use crate::project::core::policy::validate_work_folders;
use crate::project::core::rules::ProjectRules;
use crate::project::core::types::{
    validate_cache_minutes, validate_name, Member, ProjectRecord, ProjectShared, Role,
};
use crate::project::core::work::WorkFile;
use crate::syncjobs::SyncJob;

#[path = "members_join.rs"]
mod joining;
pub use joining::{add_member, adopt_shared, join, Adopted, JoinReport, MemberReport};

/// C9: without the own background service nothing syncs.
const SERVICE_DOWN: &str =
    "Hintergrunddienst läuft nicht – ohne ihn gleicht das Projekt nicht ab; den Hintergrunddienst starten.";
/// Refusal of a setting change during an order (decision of assignment E:
/// a new pair or new rules would bypass the freeze of the running order).
const ORDER_SETTINGS: &str =
    "erst `project submit` – Arbeitsordner und Regeln nicht während eines Auftrags ändern";
const ORDER_MEMBERS: &str =
    "erst `project submit` – Mitglieder nicht während eines Auftrags hinzufügen";

/// What `leave` did; on the hub it dissolved the project.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LeaveReport {
    pub dissolved: bool,
    pub removed_setups: usize,
    pub hints: Vec<String>,
}

/// Hub: creates the project in `folder` (absolute; created when missing)
/// with the active `work_folders`, publishes the signed `project.json` and
/// saves the entry of this device.
pub fn create(
    env: &Env,
    name: &str,
    folder: &str,
    work_folders: Vec<String>,
) -> Result<ProjectRecord, String> {
    validate_name(name)?;
    let work_folders = validate_work_folders(&work_folders, super::platform::fold_case())?;
    let root = own_folder(folder)?;
    // Before `project.json` is written: never over a registered project.
    refuse_taken(env, name, &root)?;
    let id = new_project_id()?;
    let own_id = env.own_id().to_owned();
    let mut shared = ProjectShared::new(
        id.clone(),
        name.to_owned(),
        own_id.clone(),
        env.device_label.clone(),
    );
    shared.work_folders = work_folders;
    let record = ProjectRecord {
        id: id.clone(),
        name: name.to_owned(),
        root,
        role: Role::Hub,
        hub_device_id: own_id,
        members: Vec::new(),
        shared: Some(shared),
    };
    if let Err(error) = publish_shared(env, &record) {
        let _ = env.store.remove(&id);
        return Err(error);
    }
    if let Err(error) = env.store.save(&record) {
        // Nobody knows the new ID yet: its files go again.
        let _ = std::fs::remove_file(shared_files::shared_path(&record.root));
        let _ = env.store.remove(&id);
        return Err(error);
    }
    jobs::apply(&record).map_err(|error| {
        format!("Projekt {name} angelegt, Sync-Setups nicht angeglichen: {error} – die nächste Änderung am Projekt gleicht sie an.")
    })?;
    Ok(record)
}

/// Hub: removes the member `device` (device ID or label), its setups, its
/// marks and what the hub kept of it (C1, C4 „Reihenfolge“: the setups go
/// before the marks).
pub fn remove_member(env: &Env, project: &str, device: &str) -> Result<ProjectRecord, String> {
    let record = hub_record(env, project)?;
    let device_id = pick_member(&record, device)?.device_id.clone();
    let before = jobs::stored(&record.id)?;
    let updated = {
        let _guard = env.store.lock()?;
        let mut current = env.store.read_record(&record.id)?;
        current
            .members
            .retain(|member| member.device_id != device_id);
        if let Some(shared) = current.shared.as_mut() {
            shared
                .members
                .retain(|member| member.device_id != device_id);
        }
        env.store.save_locked(&current)?;
        current
    };
    let wanted = apply_setups(&updated)?;
    // The member's setups: those the project no longer wants, and the IDs
    // of its pairs for every work folder.
    let gone: Vec<&SyncJob> = before
        .iter()
        .filter(|job| !wanted.iter().any(|setup| setup.job.id == job.id))
        .collect();
    let mut job_ids: Vec<String> = gone.iter().map(|job| job.id.clone()).collect();
    job_ids.extend(
        updated
            .work_folders()
            .iter()
            .map(|folder| jobs::managed_id(&updated.id, folder, &device_id)),
    );
    let resolved: Vec<String> = gone
        .iter()
        .filter_map(|job| jobs::lock_id(job).ok())
        .collect();
    {
        let _guard = env.store.lock()?;
        env.store.update_work_locked(&updated.id, |work| {
            let mut ids = resolved.clone();
            ids.extend(
                job_ids
                    .iter()
                    .filter_map(|job| work.lock_ids.get(job).cloned()),
            );
            for pair in work.pairs.iter().filter(|pair| pair.device_id == device_id) {
                ids.push(pair.lock_id.clone());
                ids.extend(pair.previous_lock_id.clone());
            }
            ids.sort();
            ids.dedup();
            freeze::clear_reason(
                ids.iter().map(String::as_str),
                &jobs::member_reason(&device_id),
            )?;
            freeze::clear_reason(ids.iter().map(String::as_str), HUB_REASON)?;
            work.pairs.retain(|pair| pair.device_id != device_id);
            for job in &job_ids {
                work.lock_ids.remove(job);
            }
            work.members.retain(|seen| seen.device_id != device_id);
            work.replies.remove(&device_id);
            Ok(())
        })?;
    }
    publish_shared(env, &updated)?;
    Ok(updated)
}

/// Member: writes `left: true` signed and removes this device's part. Hub:
/// dissolves the project (setups, marks, `dissolved: true`, own part). The
/// folders stay unchanged; the exports are the user's to remove (B-19).
pub fn leave(env: &Env, project: &str) -> Result<LeaveReport, String> {
    let record = env.find(project)?;
    if record.is_hub() {
        return dissolve(env, &record);
    }
    let mut hints = Vec::new();
    let backend = own_backend(&record);
    let place = OwnPlace {
        backend: &*backend,
        root: &record.root,
        project_id: &record.id,
        hub_id: &record.hub_device_id,
    };
    if let Err(error) =
        member_state::publish_own(&env.store, &place, &*env.keys, now_ms(), true, |_| Ok(()))
    {
        hints.push(format!(
            "`left` nicht geschrieben ({error}): das Hauptgerät erfährt den Austritt nicht – dort `project remove_member` mit diesem Gerät aufrufen."
        ));
    }
    env.store.remove(&record.id)?;
    hints.push(format!(
        "Freigaben entfernt der Nutzer selbst: die Direkt-Freigabe von {} für das Hauptgerät {} bei Bedarf in den Share-Einstellungen entfernen.",
        record.root,
        hub_label(&record)
    ));
    hints.push("Der Projektordner und seine Dateien bleiben unverändert.".into());
    Ok(LeaveReport {
        dissolved: false,
        removed_setups: 0,
        hints,
    })
}

/// Hub `leave` (C1 „Auflösen“, B2-08).
fn dissolve(env: &Env, record: &ProjectRecord) -> Result<LeaveReport, String> {
    let mut hints = Vec::new();
    // Lock IDs of the setups, resolved before they go (local, no connection).
    let resolved: Vec<String> = jobs::stored(&record.id)?
        .iter()
        .filter_map(|job| jobs::lock_id(job).ok())
        .collect();
    let removed_setups = jobs::remove_all(&record.id)?;
    {
        let _guard = env.store.lock()?;
        let work = env.store.work_file(&record.id).unwrap_or_else(|error| {
            hints.push(format!(
                "Arbeitszustand unlesbar ({error}): nur Marken mit Projektangabe entfernt."
            ));
            WorkFile::default()
        });
        if let Err(error) = clear_project_marks(record, &work, &resolved) {
            hints.push(format!(
                "Marken nicht vollständig entfernt: {error} – `project cleanup` aufrufen."
            ));
        }
    }
    let mut dissolved = record.clone();
    if let Some(shared) = dissolved.shared.as_mut() {
        shared.dissolved = true;
    }
    if let Err(error) = publish_shared(env, &dissolved) {
        hints.push(format!(
            "{error} Die Mitglieder erfahren die Auflösung nicht – auf jedem Mitglied `project leave` aufrufen."
        ));
    }
    env.store.remove(&record.id)?;
    hints.push("Die Mitglieder löschen ihren Geräteteil, sobald sie `project.json` lesen; alle Ordner bleiben unverändert.".into());
    hints.push("Freigaben entfernt der Nutzer selbst (Share-Einstellungen).".into());
    Ok(LeaveReport {
        dissolved: true,
        removed_setups,
        hints,
    })
}

/// Removes `hub` and every member's mark under every lock ID the project
/// knows, and every mark that names the project.
fn clear_project_marks(
    record: &ProjectRecord,
    work: &WorkFile,
    resolved: &[String],
) -> Result<(), String> {
    let mut ids: Vec<&str> = resolved.iter().map(String::as_str).collect();
    ids.extend(work.lock_ids.values().map(String::as_str));
    for pair in &work.pairs {
        ids.push(&pair.lock_id);
        ids.extend(pair.previous_lock_id.as_deref());
    }
    ids.sort_unstable();
    ids.dedup();
    let mut devices: Vec<&str> = record
        .members
        .iter()
        .map(|member| member.device_id.as_str())
        .collect();
    devices.extend(work.members.iter().map(|seen| seen.device_id.as_str()));
    devices.extend(work.pairs.iter().map(|pair| pair.device_id.as_str()));
    devices.sort_unstable();
    devices.dedup();
    freeze::clear_reason(ids.iter().copied(), HUB_REASON)?;
    for device in devices {
        freeze::clear_reason(ids.iter().copied(), &jobs::member_reason(device))?;
    }
    let marks =
        crate::bisync::freeze_marks::all().map_err(|error| format!("Einfrier-Marken: {error}"))?;
    for (lock_id, mark) in &marks {
        if mark
            .info
            .as_ref()
            .is_some_and(|info| info.project_id == record.id)
        {
            crate::bisync::freeze_marks::clear(lock_id, &mark.reason)
                .map_err(|error| format!("Einfrier-Marke: {error}"))?;
        }
    }
    Ok(())
}

/// Hub: the active work folders (refused during an order).
pub fn set_work_folders(
    env: &Env,
    project: &str,
    folders: Vec<String>,
) -> Result<ProjectRecord, String> {
    let record = hub_record(env, project)?;
    let folders = validate_work_folders(&folders, super::platform::fold_case())?;
    change_shared(env, &record, Some(ORDER_SETTINGS), |shared| {
        shared.work_folders = folders
    })
}

/// Hub: the sync rules in gitignore form (refused during an order).
pub fn set_rules(env: &Env, project: &str, rules: Vec<String>) -> Result<ProjectRecord, String> {
    let record = hub_record(env, project)?;
    ProjectRules::compile(&rules, crate::masks::host_setting_tails())?;
    change_shared(env, &record, Some(ORDER_SETTINGS), |shared| {
        shared.rules = rules
    })
}

/// Hub: the lifetime of a fetched remote file in the read cache.
pub fn set_cache_minutes(env: &Env, project: &str, minutes: u32) -> Result<ProjectRecord, String> {
    let record = hub_record(env, project)?;
    validate_cache_minutes(minutes)?;
    change_shared(env, &record, None, |shared| shared.cache_minutes = minutes)
}

/// Changes the hub's definition under the store lock, then publishes it
/// and rewrites the setups.
fn change_shared(
    env: &Env,
    record: &ProjectRecord,
    refused_during_order: Option<&str>,
    change: impl FnOnce(&mut ProjectShared),
) -> Result<ProjectRecord, String> {
    let updated = {
        let _guard = env.store.lock()?;
        if let Some(text) = refused_during_order {
            refuse_during_order(env, &record.id, text)?;
        }
        let mut current = env.store.read_record(&record.id)?;
        let name = current.name.clone();
        change(current.shared.as_mut().ok_or_else(|| no_shared(&name))?);
        env.store.save_locked(&current)?;
        current
    };
    publish_shared(env, &updated)?;
    apply_setups(&updated)?;
    Ok(updated)
}

/// The project named `project`, on its hub only (C1, B-07).
fn hub_record(env: &Env, project: &str) -> Result<ProjectRecord, String> {
    let record = env.find(project)?;
    if !record.is_hub() {
        return Err(format!(
            "Nur auf dem Hauptgerät {} – die Aktion dort aufrufen.",
            hub_label(&record)
        ));
    }
    if record.shared.is_none() {
        return Err(no_shared(&record.name));
    }
    Ok(record)
}

fn hub_label(record: &ProjectRecord) -> String {
    match &record.shared {
        Some(shared) => shared.label_of(&record.hub_device_id),
        None => record.hub_device_id.chars().take(12).collect(),
    }
}

fn no_shared(name: &str) -> String {
    format!("Projekt {name} ohne gemeinsame Festlegung (`project.json`) – `project status {name}` prüfen.")
}

/// `Err` with `text` while an order of this device runs.
fn refuse_during_order(env: &Env, id: &str, text: &str) -> Result<(), String> {
    let work = env.store.work_file(id)?;
    if work.state.is_frozen() {
        return Err(format!("Auftrag läuft ({}): {text}.", work.state.name()));
    }
    Ok(())
}

/// Publishes the record's definition as the signed `project.json`.
fn publish_shared(env: &Env, record: &ProjectRecord) -> Result<(), String> {
    let shared = record
        .shared
        .as_ref()
        .ok_or_else(|| no_shared(&record.name))?;
    let backend = own_backend(record);
    let place = HubPlace {
        backend: &*backend,
        root: &record.root,
        project_id: &record.id,
    };
    answers::publish_project(&env.store, &place, &*env.keys, now_ms(), shared).map_err(|error| {
        format!(
            "project.json nicht geschrieben: {error} – Schreibrecht im Projektordner {} prüfen und die Aktion wiederholen.",
            record.root
        )
    })
}

fn apply_setups(record: &ProjectRecord) -> Result<Vec<WantedSetup>, String> {
    jobs::apply(record).map_err(|error| {
        format!(
            "Sync-Setups von Projekt {} nicht angeglichen: {error} – die Aktion wiederholen.",
            record.name
        )
    })
}

/// A share check that could not run becomes the missing part to look at.
fn checked_shares(result: Result<ShareCheck, String>) -> ShareCheck {
    result.unwrap_or_else(|error| ShareCheck {
        missing: vec![format!(
            "Freigaben nicht prüfbar: {error} – die Share-Einstellungen öffnen und erneut prüfen."
        )],
        ..ShareCheck::default()
    })
}

/// This device's project folder: absolute, without `..`, created when
/// missing; trailing separators dropped.
fn own_folder(folder: &str) -> Result<String, String> {
    let trimmed = folder.trim();
    let path = Path::new(trimmed);
    if trimmed.is_empty() || !path.is_absolute() {
        return Err(format!(
            "Der Projektordner `{folder}` ist kein absoluter Pfad – den vollständigen Pfad angeben."
        ));
    }
    if path.components().any(|part| part == Component::ParentDir) {
        return Err(format!(
            "Der Projektordner `{folder}` enthält `..` – den Pfad ohne `..` angeben."
        ));
    }
    std::fs::create_dir_all(path).map_err(|error| {
        format!("Projektordner {trimmed} nicht anlegbar: {error} – Pfad und Rechte prüfen.")
    })?;
    if !path.is_dir() {
        return Err(format!("{trimmed} ist kein Ordner – einen Ordner angeben."));
    }
    let shown = trimmed.trim_end_matches(['/', '\\']);
    Ok(if shown.is_empty() || shown.ends_with(':') {
        trimmed.to_owned()
    } else {
        shown.to_owned()
    })
}

/// Refuses a project name or folder this device already uses.
fn refuse_taken(env: &Env, name: &str, root: &str) -> Result<(), String> {
    let load = env
        .store
        .load()
        .map_err(|error| format!("Projektliste: {error}"))?;
    let wanted = resolve_existing(Path::new(root));
    for other in &load.projects {
        if other.name.to_lowercase() == name.to_lowercase() {
            return Err(format!("Ein Projekt `{}` gibt es auf diesem Gerät schon – einen anderen Namen wählen oder `project leave {}`.", other.name, other.name));
        }
        let other_root = resolve_existing(Path::new(&other.root));
        if relative_below(&other_root, &wanted).is_some_and(|rest| rest.is_empty()) {
            return Err(format!(
                "Der Ordner {root} gehört schon zu Projekt `{}` – einen anderen Ordner angeben.",
                other.name
            ));
        }
    }
    Ok(())
}

/// The member with this device ID, or the one member with this label.
fn pick_member<'a>(record: &'a ProjectRecord, device: &str) -> Result<&'a Member, String> {
    if let Some(member) = record
        .members
        .iter()
        .find(|member| member.device_id == device)
    {
        return Ok(member);
    }
    let lower = device.to_lowercase();
    let named: Vec<&Member> = record
        .members
        .iter()
        .filter(|member| member.label.to_lowercase() == lower)
        .collect();
    match named.as_slice() {
        [member] => Ok(*member),
        [] => Err(format!(
            "Kein Mitglied `{device}` in Projekt {} – `project status {}` nennt Geräte-IDs und Bezeichnungen.",
            record.name, record.name
        )),
        _ => Err(format!("Mehr als ein Mitglied heißt `{device}` – die Geräte-ID angeben.")),
    }
}

#[cfg(test)]
#[path = "members_tests.rs"]
pub(crate) mod tests;
