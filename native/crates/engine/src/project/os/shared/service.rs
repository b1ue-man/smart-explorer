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
use crate::project::core::policy;
use crate::project::core::types::{ProjectProtection, ProjectRecord, Role};
use crate::project::core::work::{ConflictRecord, MemberSeen, PairFreeze, WorkState};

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
    #[serde(default, skip_serializing_if = "ProjectProtection::is_off")]
    pub protection: ProjectProtection,
    #[serde(default, skip_serializing_if = "ProjectProtection::is_off")]
    pub system_protection: ProjectProtection,
    #[serde(default, skip_serializing_if = "ProjectProtection::is_off")]
    pub effective_protection: ProjectProtection,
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
    /// Received setups of this project's hub; never runnable local jobs.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hub_setups: Vec<String>,
    pub shares: ShareCheck,
    /// Excluded folders with an ambiguous name (`build`, `bin`, …) per work
    /// folder, each „<Pfad> – mit `!<Regel>` einschließen“ (C3; a search
    /// stopped at its limit is named in `warnings`).
    pub ambiguous: Vec<String>,
    /// Setups without `project` whose local side lies in a work folder or
    /// contains one (C4 „Grenzen“).
    pub overlapping: Vec<String>,
    pub refused: Vec<String>,
    /// Hub, [`status_view`] only: the state is `Submitting` and no process
    /// submits; „Abgeben“ resumes it (Tor 2 R4-B-02).
    pub submit_interrupted: bool,
    pub warnings: Vec<String>,
    #[serde(default, skip_serializing_if = "ProjectProtection::is_off")]
    pub protection: ProjectProtection,
    #[serde(default, skip_serializing_if = "ProjectProtection::is_off")]
    pub system_protection: ProjectProtection,
    #[serde(default, skip_serializing_if = "ProjectProtection::is_off")]
    pub effective_protection: ProjectProtection,
}

/// Every project of this device.
pub fn list() -> Result<Vec<ProjectSummary>, String> {
    list_in(&super::store::ProjectStore::open_default())
}

pub fn list_in(store: &super::store::ProjectStore) -> Result<Vec<ProjectSummary>, String> {
    let load = store
        .load()
        .map_err(|error| format!("Projektliste: {error}"))?;
    let snapshot =
        super::protect::load_snapshot_with(store, super::protect::load_system_protection());
    Ok(load
        .projects
        .iter()
        .map(|record| {
            let work = store.work_file(&record.id).unwrap_or_default();
            let (sys_p, eff_p) = protection_levels(&snapshot, record);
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
                protection: record.protection,
                system_protection: sys_p,
                effective_protection: eff_p,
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

/// The warning of [`status_view`] for a hub's submit whose process ended.
pub const SUBMIT_INTERRUPTED: &str = "Abgabe unterbrochen – „Abgabe fortsetzen“ setzt sie fort.";

/// `status` in `env`; on the hub it resumes a submit whose process ended
/// (C4 „Arbeitszustände“; CLI and MCP).
pub fn status_in(env: &Env, project: &str) -> Result<ProjectStatus, String> {
    status_with(env, project, true)
}

/// `status` for the windows' polls (Tor 2 R4-B-02): a hub's interrupted
/// submit is reported (`submit_interrupted`, [`SUBMIT_INTERRUPTED`]) and
/// left to the user's „Abgeben“, a cancellable action, instead of running
/// inside the poll.
pub fn status_view(project: &str) -> Result<ProjectStatus, String> {
    status_view_in(&Env::load()?, project)
}

/// [`status_view`] in `env`.
pub fn status_view_in(env: &Env, project: &str) -> Result<ProjectStatus, String> {
    status_with(env, project, false)
}

fn status_with(env: &Env, project: &str, resume: bool) -> Result<ProjectStatus, String> {
    let record = env.find(project)?;
    let mut warnings = Vec::new();
    if !crate::daemon::is_running() {
        warnings.push(super::start::NO_SERVICE.to_owned());
    }
    if host_gate::stale_gate().unwrap_or(false) {
        warnings.push(super::start::STALE_GATE.to_owned());
    }
    let mut submit_interrupted = false;
    if record.is_hub() {
        if resume {
            resume_submit(env, &record, &mut warnings);
        } else if interrupted(env, &record) {
            submit_interrupted = true;
            warnings.push(SUBMIT_INTERRUPTED.to_owned());
        }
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
    let checked = shares_of(&record);
    let devices = super::connection::devices(
        &record,
        env.own_id(),
        &env.contacts,
        &work,
        checked.as_ref().ok(),
    );
    warnings.extend(super::connection::duplicate_contacts(
        &record,
        env.own_id(),
        &env.contacts,
    ));
    warnings.extend(super::connection::local_locations(&record));
    let shares = checked.unwrap_or_else(|error| ShareCheck {
        missing: vec![format!("Freigaben nicht prüfbar: {error}")],
        ..ShareCheck::default()
    });
    let ambiguous = super::ambiguous::ambiguous(&record);
    warnings.extend(ambiguous.stopped);
    // C3 „Aufräumen“: what `project cleanup` would remove for this project
    // or for no project (orphaned setups, marks without a reason).
    match super::cleanup::orphans(env, &record.id) {
        Ok(orphans) => warnings.extend(orphans),
        Err(error) => warnings.push(format!("Aufräumen nicht prüfbar: {error}")),
    }
    let snapshot =
        super::protect::load_snapshot_with(&env.store, super::protect::load_system_protection());
    let (sys_p, eff_p) = protection_levels(&snapshot, &record);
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
        devices,
        hub_answer: work.hub_answer.clone(),
        results: work.results.clone(),
        conflicts: work.conflicts.clone(),
        blocked: blocked(&record),
        hub_setups: hub_setups(&record),
        shares,
        ambiguous: ambiguous.folders,
        overlapping: overlapping(&record),
        refused: work.refused.clone(),
        state: work.state,
        submit_interrupted,
        warnings,
        protection: record.protection,
        system_protection: sys_p,
        effective_protection: eff_p,
    })
}

fn protection_levels(
    snapshot: &super::protect::ProtectionSnapshot,
    record: &ProjectRecord,
) -> (ProjectProtection, ProjectProtection) {
    let forms = match super::path_id::resolve_absolute(Path::new(&record.root)) {
        super::path_id::ResolveOutcome::Resolved(r) => r.forms(),
        super::path_id::ResolveOutcome::Unresolved { lexical, .. } => {
            vec![lexical.to_string_lossy().into_owned()]
        }
    };
    let mut sys = ProjectProtection::Off;
    let mut eff = record.protection;
    for area in snapshot.matching_areas(
        &forms,
        crate::project::core::protect::AccessReach::Entry,
        None,
    ) {
        sys = sys.max(area.system_mode);
        eff = eff.max(area.mode);
    }
    (sys, eff)
}

fn hub_setups(record: &ProjectRecord) -> Vec<String> {
    if record.is_hub() {
        return Vec::new();
    }
    let mut setups: Vec<_> = crate::partner::PartnerStore::open_default()
        .load_for(&record.hub_device_id)
        .records
        .into_iter()
        .filter_map(|r| {
            let a = r.announced;
            let job = crate::partner::parse_view(&a.settings, a.own_side).ok()?;
            if job.project.as_deref() != Some(record.id.as_str()) {
                return None;
            }
            let state = if !job.enabled {
                "pausiert"
            } else if a.status.running {
                "läuft"
            } else {
                "aktiv"
            };
            Some(format!(
                "{} · {} · {} · @{}/{}",
                job.name, a.own_place, state, record.hub_device_id, r.job_id
            ))
        })
        .collect();
    setups.sort();
    setups
}

fn hub_label(record: &ProjectRecord) -> String {
    record
        .shared
        .as_ref()
        .map(|shared| shared.hub_label.clone())
        .unwrap_or_else(|| record.hub_device_id.clone())
}

/// The hub is `Submitting` and no process holds the project lock: the
/// process of that submit ended.
fn interrupted(env: &Env, record: &ProjectRecord) -> bool {
    let Ok(work) = env.store.work_file(&record.id) else {
        return false;
    };
    if !matches!(work.state, WorkState::Submitting { .. }) {
        return false;
    }
    // `Err`: another process submits right now.
    super::run_lock::try_lock(&record.id).is_ok()
}

/// A `Submitting` whose process ended goes on (C4 „Arbeitszustände“).
fn resume_submit(env: &Env, record: &ProjectRecord, warnings: &mut Vec<String>) {
    if !interrupted(env, record) {
        return;
    }
    let cancel = std::sync::atomic::AtomicBool::new(false);
    match super::submit::submit_in(env, &record.id, super::submit::MEMBER_WAIT, &cancel) {
        Ok(_) => warnings.push("Unterbrochene Abgabe fortgesetzt.".into()),
        Err(error) => warnings.push(format!("Unterbrochene Abgabe: {error}")),
    }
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
                side_touches(&root, &side, folders, fold)
            })
        })
        .map(|job| job.name.clone())
        .collect()
}

/// Whether the local side `side` of a setup lies in a work folder of the
/// project folder `root` or contains one (both resolved). Work folders are
/// compared in their normalized form, so `.` is the whole project folder
/// (R1-B-02), as `policy::path_facts` compares them.
fn side_touches(root: &Path, side: &Path, folders: &[String], fold: bool) -> bool {
    match super::store::relative_below(root, side) {
        Some(rel) => folders.iter().any(|folder| {
            let folder = policy::normalize(folder).unwrap_or_default();
            policy::within(&rel, &folder, fold) || policy::within(&folder, &rel, fold)
        }),
        None => super::store::relative_below(side, root).is_some(),
    }
}

#[cfg(test)]
#[path = "service_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "service_status_tests.rs"]
mod service_status_tests;
