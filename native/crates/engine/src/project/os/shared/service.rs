//! `list`, `status` and `wait` (plan D „Engine-Vertrag“, C4, C8, C9).
//! `status` stays local on the hub (own marks, pair lock probes, no member
//! state over Share, N7-03 Nr. 2); a member takes over the hub's reply and
//! writes its own state file again when it is missing or invalid.
use std::path::Path;

use serde::Serialize;

use super::env::{now_ms, Env};
use super::host_gate;
use super::jobs;
use super::member_reply;
use super::share_check::{self, ShareCheck};
use super::tick::{self, SILENT_HUB_MS};
use crate::project::core::files::{HubAnswer, RequestResult};
use crate::project::core::rules::{ProjectRules, AMBIGUOUS_BUILD_NAMES};
use crate::project::core::types::{ProjectRecord, Role};
use crate::project::core::work::{ConflictRecord, MemberSeen, PairFreeze, WorkFile, WorkState};

/// One line of `list`.
#[derive(Clone, Debug, Serialize)]
pub struct ProjectSummary {
    pub id: String,
    pub name: String,
    pub role: Role,
    pub folder: String,
    pub state: String,
    pub goal: Option<String>,
    pub work_folders: Vec<String>,
    pub devices: usize,
}

/// A device of the project as this device sees it.
#[derive(Clone, Debug, Serialize)]
pub struct DeviceStatus {
    pub device_id: String,
    pub label: String,
    pub hub: bool,
    /// `verbunden` or „nicht verbunden: <Grund>“ (C1, C2).
    pub connection: String,
    /// Hub: what it last validly read of the member.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seen: Option<MemberSeen>,
    /// Hub: its answer to the member's order.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answer: Option<HubAnswer>,
}

/// What `status` reports (D).
#[derive(Clone, Debug, Serialize)]
pub struct ProjectStatus {
    pub id: String,
    pub name: String,
    pub role: Role,
    pub folder: String,
    pub hub: String,
    pub work_folders: Vec<String>,
    pub rules: Vec<String>,
    pub cache_minutes: u32,
    pub state: WorkState,
    pub pairs: Vec<PairFreeze>,
    pub host_quiet: bool,
    pub devices: Vec<DeviceStatus>,
    /// Member: the hub's answer to this device's order.
    pub hub_answer: Option<HubAnswer>,
    pub results: Vec<RequestResult>,
    pub conflicts: Vec<ConflictRecord>,
    /// Safety stops of the project's setups: only the user confirms them.
    pub blocked: Vec<String>,
    pub shares: ShareCheck,
    /// Excluded folders with an ambiguous name (`build`, `bin`, …) per work
    /// folder (C3).
    pub ambiguous: Vec<String>,
    /// Setups without `project` whose local side lies in a work folder or
    /// contains one (C4 „Grenzen“).
    pub overlapping: Vec<String>,
    pub refused: Vec<String>,
    pub warnings: Vec<String>,
}

/// Every project of this device.
pub fn list() -> Result<Vec<ProjectSummary>, String> {
    list_in(&super::store::ProjectStore::open_default())
}

pub fn list_in(store: &super::store::ProjectStore) -> Result<Vec<ProjectSummary>, String> {
    let load = store
        .load()
        .map_err(|error| format!("Projektliste: {error}"))?;
    Ok(load
        .projects
        .iter()
        .map(|record| {
            let work = store.work_file(&record.id).unwrap_or_default();
            ProjectSummary {
                id: record.id.clone(),
                name: record.name.clone(),
                role: record.role,
                folder: record.root.clone(),
                state: work.state.name().into(),
                goal: work.state.goal().map(str::to_owned),
                work_folders: record.work_folders().to_vec(),
                devices: record
                    .shared
                    .as_ref()
                    .map(|shared| shared.members.len() + 1)
                    .unwrap_or(1),
            }
        })
        .collect())
}

/// `status` with the default project context.
pub fn status(project: &str) -> Result<ProjectStatus, String> {
    status_in(&Env::load()?, project)
}

/// `wait(question)`: the stop hook lets the asking session stop once (C6);
/// the action itself only returns the question for the user.
pub fn wait(project: &str, question: &str) -> Result<String, String> {
    let record = super::store::ProjectStore::open_default().find(project)?;
    let question = question.trim();
    if question.is_empty() {
        return Err("`question` fehlt – die Frage an den Nutzer angeben.".into());
    }
    Ok(format!(
        "Projekt {}: Frage an den Nutzer – {question}",
        record.name
    ))
}

pub fn status_in(env: &Env, project: &str) -> Result<ProjectStatus, String> {
    let record = env.find(project)?;
    let mut warnings = Vec::new();
    if !crate::daemon::is_running() {
        warnings.push(super::start::NO_SERVICE.to_owned());
    }
    if host_gate::stale_gate().unwrap_or(false) {
        warnings.push(super::start::STALE_GATE.to_owned());
    }
    if record.is_hub() {
        resume_submit(env, &record, &mut warnings);
    } else {
        if let Err(error) = member_reply::poll(env, &record) {
            warnings.push(format!("Antwort des Hauptgeräts: {error}"));
        }
        if let Ok(true) = tick::ensure_own_state(env, &record) {
            warnings
                .push("Eigene Zustandsdatei fehlte oder war ungültig – neu geschrieben.".into());
        }
    }
    let mut work = env.store.work_file(&record.id)?;
    let host_quiet = match work.state.order_seq() {
        Some(seq) if work.state.is_active() => {
            work.host_quiet_seq == Some(seq)
                || super::work::note_quiet(&env.store, &record.id, seq)?
        }
        _ => false,
    };
    if record.is_hub() && work.state.is_active() {
        super::work::confirm(&env.store, &record.id)?;
        work = env.store.work_file(&record.id)?;
    }
    if !record.is_hub()
        && work.hub_beat_seq != 0
        && now_ms() - work.hub_beat_since_ms > SILENT_HUB_MS
    {
        let minutes = (now_ms() - work.hub_beat_since_ms) / 60_000;
        warnings.push(format!(
            "Hauptgerät {}: Hintergrunddienst ohne Lebenszeichen seit {minutes} min – Abgaben warten.",
            hub_label(&record)
        ));
    }
    for mark in work.sessions.iter().filter(|mark| mark.released_ms != 0) {
        let minutes = (now_ms() - mark.released_ms).max(0) / 60_000;
        warnings.push(format!(
            "Sitzung {} ({}) wurde vor {minutes} min nach 8 Stopp-Blockaden ohne Projektaktion einmal freigegeben.",
            mark.session_id.chars().take(12).collect::<String>(),
            if mark.host.is_empty() { "?" } else { &mark.host },
        ));
    }
    let shares = shares_of(&record).unwrap_or_else(|error| ShareCheck {
        missing: vec![format!("Freigaben nicht prüfbar: {error}")],
        ..ShareCheck::default()
    });
    Ok(ProjectStatus {
        id: record.id.clone(),
        name: record.name.clone(),
        role: record.role,
        folder: record.root.clone(),
        hub: hub_label(&record),
        work_folders: record.work_folders().to_vec(),
        rules: record
            .shared
            .as_ref()
            .map(|s| s.rules.clone())
            .unwrap_or_default(),
        cache_minutes: record
            .shared
            .as_ref()
            .map(|s| s.cache_minutes)
            .unwrap_or_default(),
        pairs: work.pairs.clone(),
        host_quiet,
        devices: devices(env, &record, &work),
        hub_answer: work.hub_answer.clone(),
        results: work.results.clone(),
        conflicts: work.conflicts.clone(),
        blocked: blocked(&record),
        shares,
        ambiguous: ambiguous(&record),
        overlapping: overlapping(&record),
        refused: work.refused.clone(),
        state: work.state,
        warnings,
    })
}

fn hub_label(record: &ProjectRecord) -> String {
    record
        .shared
        .as_ref()
        .map(|shared| shared.hub_label.clone())
        .unwrap_or_else(|| record.hub_device_id.clone())
}

/// A `Submitting` whose process ended goes on (C4 „Arbeitszustände“).
fn resume_submit(env: &Env, record: &ProjectRecord, warnings: &mut Vec<String>) {
    let Ok(work) = env.store.work_file(&record.id) else {
        return;
    };
    if !matches!(work.state, WorkState::Submitting { .. }) {
        return;
    }
    match super::run_lock::try_lock(&record.id) {
        Ok(guard) => drop(guard),
        // Another process submits right now.
        Err(_) => return,
    }
    let cancel = std::sync::atomic::AtomicBool::new(false);
    match super::submit::submit_in(env, &record.id, super::submit::MEMBER_WAIT, &cancel) {
        Ok(_) => warnings.push("Unterbrochene Abgabe fortgesetzt.".into()),
        Err(error) => warnings.push(format!("Unterbrochene Abgabe: {error}")),
    }
}

fn devices(env: &Env, record: &ProjectRecord, work: &WorkFile) -> Vec<DeviceStatus> {
    let Some(shared) = &record.shared else {
        return Vec::new();
    };
    let mut ids: Vec<(String, String, bool)> =
        vec![(shared.hub_device_id.clone(), shared.hub_label.clone(), true)];
    ids.extend(
        shared
            .members
            .iter()
            .map(|member| (member.device_id.clone(), member.label.clone(), false)),
    );
    ids.into_iter()
        .filter(|(id, _, _)| id != env.own_id())
        .map(|(device_id, label, hub)| {
            let reachable = record.members.iter().any(|m| m.device_id == device_id)
                || !env.contacts_of(&device_id).is_empty();
            let connection = if reachable {
                "verbunden".to_owned()
            } else {
                format!("nicht verbunden: kein angenommener Direktkontakt zu {label}")
            };
            DeviceStatus {
                seen: work
                    .members
                    .iter()
                    .find(|seen| seen.device_id == device_id)
                    .cloned(),
                answer: work
                    .replies
                    .get(&device_id)
                    .and_then(|reply| reply.answer.clone()),
                device_id,
                label,
                hub,
                connection,
            }
        })
        .collect()
}

fn shares_of(record: &ProjectRecord) -> Result<ShareCheck, String> {
    if record.is_hub() {
        let members: Vec<String> = record.members.iter().map(|m| m.device_id.clone()).collect();
        share_check::check_hub(&record.root, &members)
    } else {
        share_check::check_member(&record.root, &record.hub_device_id)
    }
}

/// Safety stops of the project's stored setups.
fn blocked(record: &ProjectRecord) -> Vec<String> {
    let Ok(stored) = jobs::stored(&record.id) else {
        return Vec::new();
    };
    stored
        .iter()
        .filter_map(|job| {
            let state = crate::syncjobs::load_job_state(&job.id).ok()?;
            let block = state.blocked?;
            Some(format!(
                "{}: Sicherheitsstopp ({:?}) – den Nutzer bitten (`project wait`), ihn im Fenster „Sync-Setups“ zu bestätigen",
                job.name, block.kind
            ))
        })
        .collect()
}

/// Excluded folders with an ambiguous build name below each work folder
/// (at most four levels deep).
fn ambiguous(record: &ProjectRecord) -> Vec<String> {
    let Some(shared) = &record.shared else {
        return Vec::new();
    };
    let Ok(rules) = ProjectRules::compile(&shared.rules, crate::masks::host_setting_tails()) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for folder in &shared.work_folders {
        let base = jobs::folder_location(&record.root, folder);
        let mut stack = vec![(Path::new(&base).to_path_buf(), String::new(), 0usize)];
        while let Some((dir, relative, depth)) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                if !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().into_owned();
                let rel = if relative.is_empty() {
                    name.clone()
                } else {
                    format!("{relative}/{name}")
                };
                let project_rel = if folder == "." {
                    rel.clone()
                } else {
                    format!("{folder}/{rel}")
                };
                if rules.excludes(&project_rel, true) {
                    if AMBIGUOUS_BUILD_NAMES.contains(&name.as_str()) {
                        found.push(project_rel);
                    }
                } else if depth < 3 {
                    stack.push((entry.path(), rel, depth + 1));
                }
            }
        }
    }
    found.sort();
    found
}

/// Setups without `project` whose local side touches a work folder.
fn overlapping(record: &ProjectRecord) -> Vec<String> {
    let Ok(jobs) = crate::syncjobs::load() else {
        return Vec::new();
    };
    let fold = crate::project::os::platform::fold_case();
    let root = super::store::resolve_existing(Path::new(&record.root));
    let folders = record.work_folders();
    jobs.iter()
        .filter(|job| job.project.is_none())
        .filter(|job| {
            [&job.source, &job.target].iter().any(|side| {
                let side = super::store::resolve_existing(Path::new(side.as_str()));
                match super::store::relative_below(&root, &side) {
                    Some(rel) => folders.iter().any(|folder| {
                        crate::project::core::policy::within(&rel, folder, fold)
                            || crate::project::core::policy::within(folder, &rel, fold)
                    }),
                    None => super::store::relative_below(&side, &root).is_some(),
                }
            })
        })
        .map(|job| job.name.clone())
        .collect()
}
