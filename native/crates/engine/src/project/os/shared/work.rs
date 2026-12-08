//! The write rules of a project on this device (plan C4 „Schreibregeln“,
//! D `write_check`): only local facts – the own work state, the own marks
//! and pair lock probes (`try_acquire_ignoring_freeze`), the share host's
//! lock (`host_quiet`) and the service's gate file. Nothing is read over
//! Share (B6-03).
use std::path::Path;
use std::time::Duration;

use super::freeze;
use super::host_gate;
use super::store::ProjectStore;
use crate::project::core::policy::{self, Change, WriteDecision, WriteFacts};
use crate::project::core::types::ProjectRecord;
use crate::project::core::work::WorkState;
use crate::project::os::platform;

/// Longest wait for the store lock of a write check (hook and
/// `project_guard`, C4: 5 s).
pub const CHECK_WAIT: Duration = Duration::from_secs(5);

/// The write rules for `relative` (project path, `/`) in `project` (C4
/// „Schreibregeln“; only local facts).
pub fn write_check_in(
    project: &ProjectRecord,
    relative: &str,
    change: Change,
) -> Result<WriteDecision, String> {
    write_check_with(&ProjectStore::open_default(), project, relative, change)
}

/// The write rules for the local `path`; `None` outside every project.
/// With nested projects every containing project decides; the first
/// refusal wins, else the innermost decision.
pub fn write_check_local(path: &Path, change: Change) -> Result<Option<WriteDecision>, String> {
    write_check_local_in(&ProjectStore::open_default(), path, change)
}

/// [`write_check_local`] against one project list.
pub fn write_check_local_in(
    store: &ProjectStore,
    path: &Path,
    change: Change,
) -> Result<Option<WriteDecision>, String> {
    let mut first = None;
    for (record, relative) in store.containing_all(path) {
        let decision = write_check_with(store, &record, &relative, change)?;
        if !decision.allowed {
            return Ok(Some(decision));
        }
        first.get_or_insert(decision);
    }
    Ok(first)
}

/// [`write_check_in`] against one project list.
pub fn write_check_with(
    store: &ProjectStore,
    record: &ProjectRecord,
    relative: &str,
    change: Change,
) -> Result<WriteDecision, String> {
    let fold = platform::fold_case();
    let facts = policy::path_facts(relative, record.work_folders(), change, fold);
    let work = store.work_file(&record.id)?;
    let mut unconfirmed = Vec::new();
    let mut host_quiet = false;
    let mut stale_gate = false;
    if let WorkState::Active { seq, .. } = work.state {
        stale_gate = host_gate::stale_gate().unwrap_or(false);
        host_quiet = work.host_quiet_seq == Some(seq) || note_quiet(store, &record.id, seq)?;
        // A pair whose lock ID changed is confirmed again under the new
        // one, also without the tick (Tor 2 R2-B-01).
        if record.is_hub() && freeze::needs_confirm(&work, seq) {
            unconfirmed = confirm(store, &record.id)?;
        }
    }
    Ok(policy::decide(
        &record.name,
        &facts,
        &work.state,
        &WriteFacts {
            is_hub: record.is_hub(),
            host_quiet,
            unconfirmed: &unconfirmed,
            stale_gate,
        },
    ))
}

/// Tries the share host's lock once (C4 „Große Übertragung läuft noch“);
/// when it is free, `host_quiet` holds for the order `seq` from now on.
pub fn note_quiet(store: &ProjectStore, project_id: &str, seq: i64) -> Result<bool, String> {
    if !host_gate::try_quiet(store, project_id)? {
        return Ok(false);
    }
    let _guard = store.lock_within(Some(CHECK_WAIT))?;
    store.update_work_locked(project_id, |work| {
        let same = work.state.order_seq() == Some(seq);
        if same {
            work.host_quiet_seq = Some(seq);
        }
        Ok(same)
    })
}

/// Hub: confirms the pending pairs of the running order locally and
/// returns the work folders still unconfirmed with their cause.
pub fn confirm(store: &ProjectStore, project_id: &str) -> Result<Vec<(String, String)>, String> {
    let _guard = store.lock_within(Some(CHECK_WAIT))?;
    store.update_work_locked(project_id, |work| Ok(freeze::confirm_locked(work)))
}

#[cfg(test)]
#[path = "work_tests.rs"]
mod tests;
