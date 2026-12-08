//! Desktop „Jetzt“ for project-managed setups (Project Sync plan C5): the
//! run goes through `daemon::run_project_job` without waiting. That run
//! takes the project lock, writes the run mark (`Runner::Desktop`, renewed
//! by its own helper thread) and records the attempt itself, so the desktop
//! worker records nothing (its `claimed` flag stays unset).
use super::sync_run_state::{JobConfirmation, RunMailbox};
use super::BisyncCtx;
use crate::daemon::{Heartbeat, ProjectConfirmation, ProjectRunContext, ProjectRunReport, RunKind};
use crate::syncjobs::{RunCause, Runner, SyncJob};
use std::sync::atomic::{AtomicBool, AtomicI64};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// One desktop run of the project setup `job`.
pub(super) fn run(
    job: &SyncJob,
    started: i64,
    confirmed: Option<JobConfirmation>,
    cancel: &AtomicBool,
    mailbox: &Arc<Mutex<RunMailbox>>,
) -> crate::bisync::Outcome {
    let progress = Arc::new(AtomicI64::new(0));
    let report =
        crate::daemon::run_project_job(job, context(started, confirmed), cancel, progress, None);
    outcome_of(job, &report, mailbox)
}

/// [`run`] with an explicit project context instead of the Share identity
/// (tests of the desktop branch, Tor 2 R4-B-01).
#[cfg(test)]
pub(super) fn run_with(
    env: &crate::project::Env,
    job: &SyncJob,
    started: i64,
    confirmed: Option<JobConfirmation>,
    cancel: &AtomicBool,
    mailbox: &Arc<Mutex<RunMailbox>>,
) -> crate::bisync::Outcome {
    let progress = Arc::new(AtomicI64::new(0));
    let report = crate::daemon::job_project::run_project_job_in(
        env,
        job,
        context(started, confirmed),
        cancel,
        progress,
        None,
    );
    outcome_of(job, &report, mailbox)
}

/// How the desktop starts a project run: its own run mark renewed by the
/// run's helper thread, no wait for the project lock, and the safety stop
/// the user confirmed, if any.
fn context(started: i64, confirmed: Option<JobConfirmation>) -> ProjectRunContext {
    ProjectRunContext {
        runner: Runner::Desktop,
        cause: if confirmed.is_some() {
            RunCause::Confirmed
        } else {
            RunCause::Manual
        },
        started,
        heartbeat: Heartbeat::Own,
        confirmed: confirmed.map(|confirmation| ProjectConfirmation {
            kind: confirmation.kind,
            source: confirmation.source,
            target: confirmation.target,
        }),
        lock_wait: Duration::ZERO,
    }
}

/// The desktop outcome of `report`: the engine's outcome when the run
/// started, else the outcome of its refusal.
fn outcome_of(
    job: &SyncJob,
    report: &ProjectRunReport,
    mailbox: &Arc<Mutex<RunMailbox>>,
) -> crate::bisync::Outcome {
    let Some(out) = report.run.take() else {
        // The run did not start (project lock held, setup already running,
        // own order, member frozen or unreadable, orphaned setup).
        return not_run(report.kind, &report.text);
    };
    if out.state.is_some() {
        remember_context(job, mailbox);
    }
    out
}

/// The outcome of a run that did not start (A-20): a frozen pair is a hint,
/// a held project lock or a setup that already runs is the busy hint of
/// ordinary setups (Tor 2 R4-N-04), every other refusal an error with the
/// engine's text. The engine reports only a held lock (`WouldBlock`) as
/// `Busy`; a lock that fails otherwise is `Failed` and named (Tor 2 R42-B-03).
fn not_run(kind: RunKind, text: &str) -> crate::bisync::Outcome {
    match kind {
        RunKind::Frozen => crate::bisync::Outcome {
            frozen: Some(text.to_owned()),
            ..Default::default()
        },
        RunKind::Busy => crate::bisync::Outcome {
            busy: true,
            ..Default::default()
        },
        _ => not_started(text.to_owned()),
    }
}

fn not_started(text: String) -> crate::bisync::Outcome {
    let mut out = crate::bisync::Outcome::default();
    out.stats.errors = 1;
    out.errors.push(("Sync nicht gestartet".into(), text));
    out
}

/// The pair context the desktop's conflict resolution and merge list need
/// (as `execute` keeps it for ordinary setups); none when a side does not
/// open now.
fn remember_context(job: &SyncJob, mailbox: &Arc<Mutex<RunMailbox>>) {
    let Ok((a, root_a)) = crate::connect::resolve_endpoint(&job.source) else {
        return;
    };
    let Ok((b, root_b)) = crate::connect::resolve_endpoint(&job.target) else {
        return;
    };
    let a = crate::vfs::sync_backend(a);
    let b = crate::vfs::sync_backend(b);
    let pair = crate::bisync::pair_id_for(&*a, &root_a, &*b, &root_b);
    mailbox.lock().unwrap_or_else(|e| e.into_inner()).context = Some(BisyncCtx {
        a,
        root_a,
        b,
        root_b,
        pair,
        state: None,
        job_id: Some(job.id.clone()),
        baseline: Default::default(),
    });
}

#[cfg(test)]
#[path = "sync_manual_project_tests.rs"]
mod tests;
