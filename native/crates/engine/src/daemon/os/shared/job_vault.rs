//! The service's attempt of a vault job (split from `job.rs`).
use std::sync::atomic::{AtomicBool, Ordering};

use super::super::hooks::{run_job_hook, HookPhase};
use super::super::state::{log, now_secs};
use super::{cancelled, cleanup, failed, finish, run_settings};
use crate::syncjobs::{AttemptOutcome, FailureKind, JobResult, RunCause, SyncJob};

/// The vault sync (`vault::run_vault_job`; tests pass their own).
pub(super) type VaultRunner<'a> =
    &'a dyn Fn(crate::vault::VaultRunRequest<'_>) -> crate::vault::VaultRunOutcome;

/// A vault job (`vault-jobs/`, `kind=vault`, C5.8) runs only through the
/// vault sync with its rules R1–R11 (`vault::run_vault_job`): always a full
/// scan over the encrypted storage, strict conflicts, no automatic conflict
/// resolution. Hooks and confirmed stops behave as for every job.
pub(super) fn vault_attempt(
    job: &SyncJob,
    state: &crate::syncjobs::JobState,
    cancel: &AtomicBool,
    cause: RunCause,
    run_vault: VaultRunner<'_>,
) -> (AttemptOutcome, JobResult) {
    if let Err(error) = job.validate() {
        return failed(FailureKind::Config, error);
    }
    if let Err(error) = run_job_hook(job, HookPhase::Before, None, cancel) {
        let result = if cancel.load(Ordering::Acquire) {
            cancelled()
        } else {
            failed(FailureKind::Hook, error)
        };
        return cleanup(job, result, cancel);
    }
    let settings = match run_settings(job, state, cause) {
        Ok(settings) => settings,
        Err(error) => return cleanup(job, failed(FailureKind::Internal, error), cancel),
    };
    let run = run_vault(crate::vault::VaultRunRequest {
        job,
        dry_run: false,
        cancel,
        settings,
        observer: None,
    });
    let result = match run.unavailable {
        // R7/R1: the run did not start; nothing changed on either side.
        Some(reason) => failed(FailureKind::Unreachable, reason),
        None => {
            crate::syncjobs::classify_run(&run.outcome, cancel.load(Ordering::Acquire), now_secs())
        }
    };
    log(&format!("ran vault job '{}': {}", job.id, result.1.note));
    if let Some(site) = run.seeded {
        log(&format!("vault job '{}': copy {site} is complete", job.id));
    }
    finish(job, result, cancel)
}
