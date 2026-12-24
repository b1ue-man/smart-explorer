//! Android `sync.run` of a project-managed setup (Project Sync plan C5): the
//! run goes through `daemon::run_project_job` without waiting. That run takes
//! the project lock, writes the run mark (`Runner::Android`, renewed by its
//! own helper thread), runs the setup's hooks, consumes a confirmed safety
//! stop and records the attempt, so this path records nothing itself.
use crate::daemon::{Heartbeat, ProjectRunContext, RunKind};
use crate::mobile::{ApiError, TaskCtx};
use crate::syncjobs::{RunCause, Runner, SyncJob};
use std::sync::atomic::AtomicI64;
use std::sync::Arc;
use std::time::Duration;

/// The context of an Android project run: its own run mark as `Android`
/// (`Heartbeat::Own`, the lease wrote none), no wait for the project lock;
/// a safety stop confirmed with `sync.confirmBlock` makes it `Confirmed`
/// and is consumed by the attempt (Tor 2 R4-B-01 Nr. 3).
pub(super) fn context(state: &crate::syncjobs::JobState, started: i64) -> ProjectRunContext {
    let cause = if state.blocked.as_ref().is_some_and(|block| block.confirmed) {
        RunCause::Confirmed
    } else {
        RunCause::Manual
    };
    ProjectRunContext {
        runner: Runner::Android,
        cause,
        started,
        heartbeat: Heartbeat::Own,
        confirmed: None,
        lock_wait: Duration::ZERO,
    }
}

/// One Android run of the project setup `job` (after the storage lease).
pub(super) fn run(ctx: &TaskCtx, job: &SyncJob) -> Result<serde_json::Value, ApiError> {
    let state = crate::syncjobs::load_job_state(&job.id)
        .map_err(|e| ApiError::new("internal", e.to_string()))?;
    let context = context(&state, super::super::super::args::now_secs());
    ctx.message("Synchronisiere…");
    let cancel = ctx.cancel_flag();
    let report =
        crate::daemon::run_project_job(job, context, &cancel, Arc::new(AtomicI64::new(0)), None);
    let summary = match report.run.take() {
        Some(out) if report.kind == RunKind::Ran => {
            super::super::report_errors(ctx, &out.errors);
            let omitted = out.omissions.summary();
            let summary = match &out.blocked {
                Some(block) => block.message(),
                None => super::super::run_summary(&out, omitted.as_deref(), false),
            };
            if out.state.is_some() && !out.conflicts.is_empty() {
                // The conflict list of the app, as for ordinary setups.
                if let Ok(pair) = super::super::open_pair_for(ctx, job) {
                    super::super::sync_conflicts::store_recorded_run_for_job(
                        job,
                        &pair,
                        out.conflicts,
                        out.state,
                    );
                }
            } else {
                super::super::sync_conflicts::forget(&job.id);
            }
            summary
        }
        _ => report.text.clone(),
    };
    let value = serde_json::json!({ "summary": summary, "aToB": report.to_member,
        "bToA": report.to_hub, "deleted": report.deleted, "conflicts": report.conflicts.len(),
        "errors": report.errors, "blocked": report.blocked.is_some() });
    ctx.message(&summary);
    ctx.set_failure_result(value.clone());
    match report.kind {
        RunKind::Ran => Ok(value),
        RunKind::Frozen | RunKind::Busy => Err(ApiError::new("busy", summary)),
        RunKind::Skipped if ctx.cancelled() => Err(ApiError::new(
            "canceled",
            "Abgebrochen; erledigte Dateien bleiben gespeichert.",
        )),
        RunKind::Skipped | RunKind::Unreadable | RunKind::Failed => {
            Err(ApiError::new("sync_failed", summary))
        }
    }
}
