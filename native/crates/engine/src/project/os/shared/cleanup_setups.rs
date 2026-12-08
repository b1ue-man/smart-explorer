//! The setup side of `cleanup` (plan C3 „Aufräumen“, B3-16): the managed
//! setups whose project this device does not have or cannot read, and the
//! job states of managed setup IDs that have no setup (Tor 2 R22-N-02).
//! `Mode::Report` only names them.
use std::collections::{BTreeMap, BTreeSet};

use super::{CleanupReport, Mode};
use crate::project::core::types::ProjectRecord;
use crate::project::os::jobs::MANAGED_PREFIX;
use crate::syncjobs::{JobLoadReport, SyncJob};

/// Hex digits of the folder and device part of a managed setup ID
/// (`jobs::managed_id`).
const SHORT_LEN: usize = 8;

/// The projects of this device as the setup side judges them.
pub(super) struct Projects<'a> {
    pub registered: &'a BTreeMap<&'a str, &'a ProjectRecord>,
    /// Project IDs whose entry is unreadable.
    pub broken: &'a BTreeSet<String>,
}

/// Removes the orphaned setups and the job states without a setup of the
/// projects `scope` accepts (`Mode::Report`: names them). Returns
/// „<Setup-ID> (<Projekt>)“ of each such job state removed (`Mode::Report`:
/// that would go); the setups go to `report.removed_setups`.
pub(super) fn sweep_setups(
    projects: &Projects<'_>,
    scope: &dyn Fn(&str) -> bool,
    mode: Mode,
    report: &mut CleanupReport,
) -> Vec<String> {
    // The states before the setups: a setup stored in between is in the
    // list read second and keeps its state.
    let states = crate::syncjobs::load_results();
    let stored = match crate::syncjobs::load_report() {
        Ok(stored) => stored,
        Err(error) => {
            report.notes.push(format!(
                "Sync-Setups nicht lesbar: {error} – verwaiste Setups und Job-Zustände nicht geprüft; erneut `project cleanup` aufrufen."
            ));
            return Vec::new();
        }
    };
    remove_orphaned_setups(projects, &stored.jobs, scope, mode, report);
    remove_orphaned_states(states.into_keys(), &stored, projects, scope, mode, report)
}

/// Removes every setup that names a project this device does not have (or
/// cannot read); `Mode::Report` only names them. `remove_managed` takes the
/// setup's job state with it.
fn remove_orphaned_setups(
    projects: &Projects<'_>,
    jobs: &[SyncJob],
    scope: &dyn Fn(&str) -> bool,
    mode: Mode,
    report: &mut CleanupReport,
) {
    for job in jobs {
        let Some(project) = job.project.as_deref() else {
            continue;
        };
        if projects.registered.contains_key(project) || !scope(project) {
            continue;
        }
        // A setup of an unreadable entry says so (Tor 2 R12-N-03): the
        // project keeps it when the entry is repaired before `cleanup`.
        let unreadable = if projects.broken.contains(project) {
            ", Projekteintrag unlesbar"
        } else {
            ""
        };
        let named = format!("{} ({}, Projekt {project}{unreadable})", job.name, job.id);
        if mode == Mode::Report {
            report.removed_setups.push(named);
            continue;
        }
        match crate::syncjobs::remove_managed(&job.id) {
            Ok(()) => report.removed_setups.push(named),
            Err(error) => report.notes.push(format!(
                "Setup {} nicht entfernt: {error} – erneut `project cleanup` aufrufen.",
                job.id
            )),
        }
    }
}

/// Removes the job states of managed setup IDs without a setup (Tor 2
/// R22-N-02): a run that ends after its setup went (the tick removed its
/// member meanwhile) stores one, and a setup made again under the same ID
/// (the member added again) would take over its last result, failure
/// series, retry time and a stored safety stop. `ids` are the jobs with a
/// stored result (`syncjobs::load_results`); a state without one is not
/// listed there and stays. A state whose setup is stored after `stored`
/// was read loses the result of that setup's first run; its next run
/// records one again.
fn remove_orphaned_states(
    ids: impl IntoIterator<Item = String>,
    stored: &JobLoadReport,
    projects: &Projects<'_>,
    scope: &dyn Fn(&str) -> bool,
    mode: Mode,
    report: &mut CleanupReport,
) -> Vec<String> {
    // An unreadable setup file without an ID may be the setup of any state.
    if stored.broken.iter().any(|job| job.id.is_empty()) {
        if mode == Mode::Remove {
            let note = "Sync-Setups teilweise unlesbar – Job-Zustände ohne Setup nicht geprüft.";
            report.notes.push(note.into());
        }
        return Vec::new();
    }
    let setups: BTreeSet<&str> = stored
        .jobs
        .iter()
        .map(|job| job.id.as_str())
        .chain(stored.broken.iter().map(|job| job.id.as_str()))
        .collect();
    let mut found = Vec::new();
    for id in ids {
        let Some(head) = managed_head(&id) else {
            continue;
        };
        if setups.contains(id.as_str()) {
            continue;
        }
        let Some(label) = owner_in_scope(head, projects, scope) else {
            continue;
        };
        let named = format!("{id} ({label})");
        if mode == Mode::Remove {
            if let Err(error) = crate::syncjobs::remove_job_state(&id) {
                report.notes.push(format!(
                    "Job-Zustand {named} nicht entfernt: {error} – erneut `project cleanup` aufrufen."
                ));
                continue;
            }
        }
        found.push(named);
    }
    found
}

/// The project part of a managed setup ID `prj-<head>-<8 hex>`
/// (`jobs::managed_id`: the first 12 characters of the project ID); `None`
/// for any other ID.
fn managed_head(id: &str) -> Option<&str> {
    let (head, short) = id.strip_prefix(MANAGED_PREFIX)?.rsplit_once('-')?;
    let hex = short.len() == SHORT_LEN && short.bytes().all(|byte| byte.is_ascii_hexdigit());
    (hex && !head.is_empty()).then_some(head)
}

/// The project a managed setup ID with `head` belongs to, as a label, when
/// `scope` accepts it; a project this device does not know is asked with
/// an empty ID, like the marks of an unknown project.
fn owner_in_scope(
    head: &str,
    projects: &Projects<'_>,
    scope: &dyn Fn(&str) -> bool,
) -> Option<String> {
    let registered = projects.registered.iter().find(|(id, _)| owns(id, head));
    if let Some((id, record)) = registered {
        return scope(*id).then(|| format!("Projekt {}", record.name));
    }
    if let Some(id) = projects.broken.iter().find(|id| owns(id, head)) {
        return scope(id.as_str()).then(|| format!("Projekt {id}, Projekteintrag unlesbar"));
    }
    scope("").then(|| "Projekt fehlt auf diesem Gerät".to_owned())
}

/// Whether the managed setup IDs with `head` belong to the project
/// `project` (`jobs::managed_id` keeps its first 12 characters).
fn owns(project: &str, head: &str) -> bool {
    project.get(..12).unwrap_or(project) == head
}
