//! The hub executes the open requests of a member (plan C5 „Mitglied X“,
//! „Sonderfälle“, „Anfragen in der Zustandsdatei von X“): each request ID
//! at most once, in the member's order, under the held project lock; the
//! signed reply carries the result and acknowledges the ID.
use std::sync::atomic::{AtomicBool, AtomicI64};
use std::sync::Arc;
use std::time::Duration;

use super::answers::{self, HubPlace};
use super::env::{now_ms, own_backend, Env};
use super::jobs;
use super::resolve;
use super::run_lock::ProjectLockGuard;
use crate::daemon::{Heartbeat, ProjectRunContext, ProjectRunReport, RunKind};
use crate::project::core::files::{Request, RequestKind, RequestResult};
use crate::project::core::types::ProjectRecord;
use crate::project::core::work::{self, WorkState};
use crate::syncjobs::{RunCause, Runner};

/// Wait for the pair lock of a request's runs (C5: 600 s).
pub const RUN_WAIT: Duration = Duration::from_secs(600);
/// The text of a pair a cancelled submit did not reach (Tor 2 R2-B-07).
pub const NOT_REACHED: &str = "abgebrochen – nicht abgeglichen";
/// The result text of a member's submit the cancel cut short: the request
/// stays open and runs again (Tor 2 R2-B-07).
pub const SUBMIT_CUT: &str =
    "Abgabe abgebrochen – sie läuft erneut, sobald das Hauptgerät wieder abgleicht";

/// Runs every managed setup of `device_id` (or every setup with `None`)
/// once under `guard`. Once `cancel` is set, every setup not reached yet
/// is reported as [`NOT_REACHED`], so the runs are not `ok`.
pub fn run_pairs(
    env: &Env,
    record: &ProjectRecord,
    device_id: Option<&str>,
    runner: Runner,
    guard: &ProjectLockGuard,
    cancel: &AtomicBool,
) -> Result<Vec<ProjectRunReport>, String> {
    let setups = jobs::wanted(record, crate::masks::host_setting_tails())?;
    let mut reports = Vec::new();
    for setup in setups
        .iter()
        .filter(|setup| device_id.is_none_or(|id| setup.device_id == id))
    {
        if cancel.load(std::sync::atomic::Ordering::Acquire) {
            reports.push(not_reached(setup));
            continue;
        }
        let started = now_ms() / 1000;
        let context = ProjectRunContext {
            runner,
            cause: RunCause::Manual,
            started,
            heartbeat: Heartbeat::Own,
            confirmed: None,
            lock_wait: RUN_WAIT,
        };
        let progress = Arc::new(AtomicI64::new(started));
        reports.push(crate::daemon::job_project::run_project_job_in(
            env,
            &setup.job,
            context,
            cancel,
            progress,
            Some(guard),
        ));
    }
    Ok(reports)
}

/// The report of a setup a cancelled submit did not reach.
fn not_reached(setup: &jobs::WantedSetup) -> ProjectRunReport {
    ProjectRunReport {
        job_id: setup.job.id.clone(),
        device_id: setup.device_id.clone(),
        folder: setup.folder.clone(),
        kind: RunKind::Skipped,
        text: NOT_REACHED.to_owned(),
        to_member: 0,
        to_hub: 0,
        deleted: 0,
        errors: 0,
        blocked: None,
        conflicts: Vec::new(),
        outcome: None,
        engine_conflicts: Vec::new(),
        state_key: None,
        run: Default::default(),
    }
}

/// The result of a member's submit request from its runs (C5). A submit
/// the cancel cut short (`cancelled` and not every pair ran cleanly) is
/// never `ok` and not done: its result waits, so the request stays open
/// and runs again (Tor 2 R2-B-07).
pub fn submit_result(
    request_id: &str,
    reports: &[ProjectRunReport],
    cancelled: bool,
) -> RequestResult {
    let (ok, text) = runs_text(reports);
    let cut = cancelled && !ok;
    RequestResult {
        request_id: request_id.to_owned(),
        kind: "submit".into(),
        ok,
        text: if cut {
            format!("{SUBMIT_CUT}: {text}")
        } else {
            text
        },
        at_ms: now_ms(),
        waiting: cut,
    }
}

/// The text of a set of runs for a result (C5 `SubmitReport` in short).
pub fn runs_text(reports: &[ProjectRunReport]) -> (bool, String) {
    let mut ok = true;
    let mut parts = Vec::new();
    for report in reports {
        let line = match report.kind {
            RunKind::Ran => {
                if report.errors > 0 {
                    ok = false;
                }
                format!(
                    "{}: {} zum Mitglied, {} zum Hauptgerät, {} gelöscht, {} Fehler, {} Konflikte",
                    report.folder,
                    report.to_member,
                    report.to_hub,
                    report.deleted,
                    report.errors,
                    report.conflicts.len()
                )
            }
            RunKind::Frozen => format!("{}: übersprungen – {}", report.folder, report.text),
            _ => {
                ok = false;
                format!("{}: {}", report.folder, report.text)
            }
        };
        parts.push(line);
        if let Some(blocked) = &report.blocked {
            ok = false;
            parts.push(blocked.clone());
        }
    }
    (ok, parts.join("; "))
}

/// Hub, under `guard`: executes the open requests of `device_id` from its
/// state file. While the hub's own order runs, or with the service paused,
/// it answers `waiting` and leaves them open.
#[allow(clippy::too_many_arguments)]
pub fn execute(
    env: &Env,
    record: &ProjectRecord,
    device_id: &str,
    requests: &[Request],
    paused: bool,
    runner: Runner,
    guard: &ProjectLockGuard,
    cancel: &AtomicBool,
) -> Result<usize, String> {
    let backend = own_backend(record);
    let place = HubPlace {
        backend: &*backend,
        root: &record.root,
        project_id: &record.id,
    };
    let mut done = 0;
    loop {
        let current = env.store.work_file(&record.id)?;
        let last = current
            .replies
            .get(device_id)
            .map(|reply| reply.last_request_id.clone())
            .unwrap_or_default();
        let Some(request) = work::open_requests(requests, &last).first().cloned() else {
            return Ok(done);
        };
        if cancel.load(std::sync::atomic::Ordering::Acquire) {
            return Ok(done);
        }
        let kind = match &request.kind {
            RequestKind::Submit => "submit",
            RequestKind::Resolve { .. } => "resolve",
        };
        let hold = if paused {
            Some("Dienst des Hauptgeräts pausiert – Abgabe wartet".to_owned())
        } else if let WorkState::Active { goal, .. } = &current.state {
            Some(match request.kind {
                RequestKind::Submit => {
                    format!(
                        "Hauptgerät arbeitet (Ziel {goal}) – die Abgabe läuft, sobald es abgibt"
                    )
                }
                RequestKind::Resolve { .. } => resolve::HUB_WORKING.to_owned(),
            })
        } else {
            None
        };
        if let Some(text) = hold {
            let id = request.id.clone();
            answers::update_reply(
                &env.store,
                &place,
                &*env.keys,
                device_id,
                now_ms(),
                |reply| {
                    let already = reply
                        .result
                        .as_ref()
                        .is_some_and(|r| r.request_id == id && r.waiting && r.text == text);
                    if !already {
                        reply.result = Some(RequestResult {
                            request_id: id,
                            kind: kind.into(),
                            ok: false,
                            text,
                            at_ms: now_ms(),
                            waiting: true,
                        });
                    }
                },
            )?;
            return Ok(done);
        }
        let result = match &request.kind {
            RequestKind::Submit => {
                let reports = run_pairs(env, record, Some(device_id), runner, guard, cancel)?;
                let cancelled = cancel.load(std::sync::atomic::Ordering::Acquire);
                submit_result(&request.id, &reports, cancelled)
            }
            RequestKind::Resolve { path, keep } => resolve::member_request_result(
                env,
                record,
                device_id,
                &request.id,
                path,
                *keep,
                guard,
                cancel,
            ),
        };
        let id = request.id.clone();
        let waiting = result.waiting;
        answers::update_reply(
            &env.store,
            &place,
            &*env.keys,
            device_id,
            now_ms(),
            |reply| {
                reply.result = Some(result);
                if waiting {
                    // The hub started an order meanwhile: the request stays open.
                    return;
                }
                reply.last_request_id = id;
            },
        )?;
        if waiting {
            return Ok(done);
        }
        done += 1;
    }
}
