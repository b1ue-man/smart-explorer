//! Resolving one conflict of a project (plan C5 „Lösen“, „Unterbrochenes
//! both“, „Sonderfälle“): `keep` = `this` (this device's version wins),
//! `other` (the other side's version wins) or `both` (this device's version
//! keeps the name, the other one becomes a conflict copy). Always executed
//! on the hub under the project lock ([`resolve_on_hub`]); a member adds a
//! signed request to its state file and waits for the hub's result, which
//! the hub's run thread produces with [`member_request_result`]. Side A of
//! every pair is the hub's folder, side B the member's.
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;

use super::env::{now_ms, own_backend, Env};
use super::member_reply;
use super::member_state::{self, OwnPlace};
use super::pair_gate;
use super::resolve_both::{self, Sides};
use super::run_lock::{ProjectLockGuard, LONG_WAIT};
use crate::bisync::{Conflict, PendingMerge, RecordedMergeChoice, StateKey};
use crate::daemon::job_project::{
    run_project_job_in, with_project_lock, Heartbeat, ProjectRunContext, ProjectRunReport, RunKind,
};
use crate::project::core::files::{RequestKind, RequestResult};
use crate::project::core::policy;
use crate::project::core::types::ProjectRecord;
use crate::project::core::work::{ConflictRecord, Keep, WorkFile, WorkState};
use crate::syncjobs::{RunCause, Runner, SyncJob};

use course::{clean_path, find_conflict, managed_job, now_secs, Course};

#[path = "resolve_course.rs"]
mod course;

/// How often a member looks for the hub's result (C5).
const POLL_EVERY: Duration = Duration::from_secs(2);
/// The hub's answer to a member's resolve request while the hub's own order
/// runs (C5 „Sonderfälle“, B4-10); the request stays open.
pub const HUB_WORKING: &str = "Hauptgerät arbeitet – die Lösung läuft, sobald es abgibt";
/// A member's answer when the hub's result did not come within the wait.
pub const RESULT_FOLLOWS: &str = "Lösung angefragt, Ergebnis folgt (`project status`)";
/// A resolution the pair's frozen member refuses (Tor-1 N7-03 Nr. 9).
pub const REFUSED_FROZEN: &str = "abgelehnt: eingefroren";

/// What `resolve` returns (C5).
#[derive(Clone, Debug, Serialize)]
pub struct ResolveReport {
    pub project: String,
    /// The path as given, relative to the project folder.
    pub path: String,
    pub keep: Keep,
    pub device: Option<String>,
    /// The conflict is resolved, or there is none any more.
    pub ok: bool,
    pub text: String,
    /// This device's work state and known open conflicts afterwards.
    pub state: WorkState,
    pub conflicts: Vec<ConflictRecord>,
}

/// Who asks for a resolution: the hub itself, or a member (then `this` is
/// the member's version and the pair is the member's own).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Requester<'a> {
    Hub,
    Member(&'a str),
}

/// `resolve` with this device's Share identity (MCP, CLI): the hub waits at
/// most 600 s for the project lock, a member at most 600 s for the result.
pub fn resolve(
    project: &str,
    path: &str,
    keep: Keep,
    device: Option<&str>,
    cancel: &AtomicBool,
) -> Result<ResolveReport, String> {
    let env = Env::load()?;
    resolve_in(&env, project, path, keep, device, LONG_WAIT, cancel)
}

/// [`resolve`] of a window: the hub's fresh run carries `runner` (Tor 2
/// R4-N-05).
pub fn resolve_as(
    project: &str,
    path: &str,
    keep: Keep,
    device: Option<&str>,
    runner: Runner,
    cancel: &AtomicBool,
) -> Result<ResolveReport, String> {
    let env = Env::load()?.with_runner(runner);
    resolve_in(&env, project, path, keep, device, LONG_WAIT, cancel)
}

/// [`resolve`] with an explicit project context. `wait` bounds the wait for
/// the project lock (hub) or for the hub's result (member, asked every 2 s).
/// A refusal is `Ok` with `ok: false`; `Err` is a failure to read or write
/// this device's project state. A member ignores `device`: its other side
/// is always the hub.
pub fn resolve_in(
    env: &Env,
    project: &str,
    path: &str,
    keep: Keep,
    device: Option<&str>,
    wait: Duration,
    cancel: &AtomicBool,
) -> Result<ResolveReport, String> {
    let record = env.find(project)?;
    let work = env.store.work_file(&record.id)?;
    let (ok, text) = if let Err(text) = policy::check_resolve(&work.state) {
        (false, text)
    } else if record.is_hub() {
        let outcome = with_project_lock(&record.id, wait, cancel, |guard| {
            resolve_on_hub(
                env,
                &record,
                path,
                keep,
                device,
                Requester::Hub,
                guard,
                cancel,
            )
        });
        match outcome {
            Ok(Ok(text)) => (true, text),
            Ok(Err(text)) => (false, text),
            // The lock's text names the project by its ID.
            Err(text) => (false, text.replace(&record.id, &record.name)),
        }
    } else {
        on_member(env, &record, path, keep, wait, cancel)?
    };
    let work = env.store.work_file(&record.id)?;
    Ok(ResolveReport {
        project: record.name.clone(),
        path: path.to_owned(),
        keep,
        device: device.map(str::to_owned),
        ok,
        text,
        state: work.state,
        conflicts: work.conflicts,
    })
}

/// Member (C5 „Mitglied X“): the signed request, then the hub's result.
fn on_member(
    env: &Env,
    record: &ProjectRecord,
    path: &str,
    keep: Keep,
    wait: Duration,
    cancel: &AtomicBool,
) -> Result<(bool, String), String> {
    let path = match clean_path(path) {
        Ok(path) => path,
        Err(text) => return Ok((false, text)),
    };
    let backend = own_backend(record);
    let place = OwnPlace {
        backend: &*backend,
        root: &record.root,
        project_id: &record.id,
        hub_id: &record.hub_device_id,
    };
    let kind = RequestKind::Resolve { path, keep };
    let id = member_state::add_request(&env.store, &place, &*env.keys, now_ms(), kind)?;
    let answered = |work: &WorkFile| work.results.iter().any(|result| result.request_id == id);
    let _ = member_reply::wait_for(env, record, wait, POLL_EVERY, cancel, answered)?;
    let work = env.store.work_file(&record.id)?;
    Ok(
        match work
            .results
            .iter()
            .rev()
            .find(|result| result.request_id == id)
        {
            Some(result) => (result.ok && !result.waiting, result.text.clone()),
            None => (false, RESULT_FOLLOWS.into()),
        },
    )
}

/// Hub, run thread, under the held project lock: the result for member
/// `member_id`'s resolve request `request_id` (C5). While the hub's own
/// order runs it waits (`waiting: true`, the request stays open); else it
/// carries the outcome of [`resolve_on_hub`]. The caller writes it into
/// the member's reply.
#[allow(clippy::too_many_arguments)]
pub fn member_request_result(
    env: &Env,
    record: &ProjectRecord,
    member_id: &str,
    request_id: &str,
    path: &str,
    keep: Keep,
    guard: &ProjectLockGuard,
    cancel: &AtomicBool,
) -> RequestResult {
    let requester = Requester::Member(member_id);
    let outcome = resolve_on_hub(env, record, path, keep, None, requester, guard, cancel);
    let waiting = matches!(&outcome, Err(text) if text == HUB_WORKING);
    let (ok, text) = match outcome {
        Ok(text) => (true, text),
        Err(text) => (false, text),
    };
    RequestResult {
        request_id: request_id.to_owned(),
        kind: "resolve".into(),
        ok,
        text,
        at_ms: now_ms(),
        waiting,
    }
}

/// Hub, under the held project lock `guard`: one resolution (C5 „Lösen“).
/// `Ok(text)` = resolved (or no conflict any more); `Err(text)` = refused
/// or failed. The fresh run takes the requester's runner: `env.runner` for
/// the hub (CLI, MCP or a window), `Runner::Daemon` for a member (run thread).
#[allow(clippy::too_many_arguments)]
pub fn resolve_on_hub(
    env: &Env,
    record: &ProjectRecord,
    path: &str,
    keep: Keep,
    device: Option<&str>,
    requester: Requester<'_>,
    guard: &ProjectLockGuard,
    cancel: &AtomicBool,
) -> Result<String, String> {
    if !record.is_hub() || guard.project_id() != record.id {
        return Err("Konflikte löst das Hauptgerät unter der Sperre dieses Projekts.".into());
    }
    let path = clean_path(path)?;
    let work = env.store.work_file(&record.id)?;
    if matches!(requester, Requester::Member(_)) && work.state.is_frozen() {
        return Err(HUB_WORKING.into());
    }
    policy::check_resolve(&work.state)?;
    let stored = find_conflict(&work.conflicts, &path, device, requester)?;
    let job = managed_job(record, &stored)?;
    let runner = match requester {
        Requester::Hub => env.runner,
        Requester::Member(_) => Runner::Daemon,
    };
    let context = ProjectRunContext {
        runner,
        cause: RunCause::Manual,
        started: now_secs(),
        heartbeat: Heartbeat::Own,
        confirmed: None,
        lock_wait: LONG_WAIT,
    };
    let progress = Arc::new(AtomicI64::new(0));
    let report = run_project_job_in(env, &job, context, cancel, progress, Some(guard));
    if cancel.load(Ordering::Acquire) {
        return Err("abgebrochen".into());
    }
    let shown = stored.project_path();
    if report.kind == RunKind::Frozen {
        // Tor-1 N7-03 Nr. 9: the member of the pair began an order.
        let text = &report.text;
        let why = text.strip_prefix("eingefroren: ").unwrap_or(text);
        return Err(format!("{shown}: {REFUSED_FROZEN} – {why}"));
    }
    let Some(key) = report.state_key.clone() else {
        return Err(format!(
            "{shown}: frischer Lauf des Paars ohne Ergebnis ({}) – erneut versuchen",
            report.text
        ));
    };
    let (a, root_a) = crate::connect::resolve_endpoint(&job.source)
        .map_err(|error| format!("Quelle: {error}"))?;
    let (b, root_b) =
        crate::connect::resolve_endpoint(&job.target).map_err(|error| format!("Ziel: {error}"))?;
    let sides = Sides {
        a: &*a,
        root_a: &root_a,
        b: &*b,
        root_b: &root_b,
    };
    let keep_a = match keep {
        Keep::This | Keep::Both => requester == Requester::Hub,
        Keep::Other => requester != Requester::Hub,
    };
    let course = Course {
        env,
        record,
        stored: &stored,
        shown: &shown,
        report: &report,
        sides: &sides,
        key: &key,
        keep,
        keep_a,
        cancel,
    };
    course
        .execute()
        .map_err(|text| refused_if_frozen(env, record, &job, &stored.device_id, text))
}

/// Tor-1 N7-03 Nr. 9: a resolution that failed while the pair's member
/// began an order (its share host refuses the hub's writes) is refused as
/// frozen; any other failure keeps its text.
fn refused_if_frozen(
    env: &Env,
    record: &ProjectRecord,
    job: &SyncJob,
    device_id: &str,
    text: String,
) -> String {
    let frozen = pair_gate::setup_of(record, job)
        .and_then(|(setups, _, _)| {
            let reader = pair_gate::Reader::Run { remember: false };
            pair_gate::read_member(env, record, &setups, device_id, reader)
        })
        .is_ok_and(|read| read.seen.frozen);
    if frozen {
        format!("{text} – {REFUSED_FROZEN}")
    } else {
        text
    }
}

#[cfg(test)]
#[path = "resolve_flow_tests.rs"]
mod resolve_flow_tests;
#[cfg(test)]
#[path = "resolve_tests.rs"]
mod tests;
