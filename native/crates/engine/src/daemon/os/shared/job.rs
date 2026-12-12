//! One daemon attempt, from preparation to its persisted outcome.
use crate::syncjobs::{
    AttemptOutcome, AttemptReport, FailureKind, JobError, JobResult, RunCause, RunMark, Runner,
    SyncJob,
};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::Arc;

use super::hooks::{run_job_hook, HookPhase};
use super::state::{log, now_secs};
use vault::vault_attempt;

#[path = "job_vault.rs"]
mod vault;

pub fn run_one(job: &SyncJob, cancel: &AtomicBool) {
    let _ = run_for(
        job,
        cancel,
        RunCause::Other,
        Arc::new(AtomicI64::new(now_secs())),
        now_secs(),
    );
}

pub(super) fn run_for(
    job: &SyncJob,
    cancel: &AtomicBool,
    cause: RunCause,
    progress: Arc<AtomicI64>,
    started: i64,
) -> AttemptOutcome {
    if let Some(reason) = crate::partner::held_reason(job) {
        log(&format!("job '{}': {reason}", job.id));
        return AttemptOutcome::Cancelled;
    }
    if job.project.is_some() {
        // Project setups run under their project lock (plan C5, B4-04).
        return super::job_project::run_from_daemon(job, started, cause, cancel, progress);
    }
    let _awake = crate::keep_awake::hold(crate::keep_awake::Reason::SyncRun);
    let state = match admit(job, Runner::Daemon, cause, started) {
        Ok(Some(state)) => state,
        Ok(None) => return AttemptOutcome::Cancelled,
        Err(error) => {
            log(&format!(
                "job '{}' not started: state cannot be stored: {error}",
                job.id
            ));
            return AttemptOutcome::Failed(JobError {
                kind: FailureKind::Internal,
                message: error,
            });
        }
    };
    crate::bisync::job_log_line(
        &job.id,
        "Auslöser",
        &format!("{cause:?}: Hintergrunddienst startet den Lauf"),
    );
    let cursor = super::job_triggers::host_cursor(job);
    let (mut outcome, result) = attempt(
        job,
        &state,
        cancel,
        cause,
        progress,
        AttemptWith::daemon(),
        &mut None,
    );
    if !persist(job, started, cause, outcome.clone(), result) {
        outcome = AttemptOutcome::Failed(JobError { kind: FailureKind::Internal,
            message: "Ergebnis konnte nicht sicher gespeichert werden; erledigte Dateien bleiben in der Sync-Basis.".into() });
    }
    if outcome == AttemptOutcome::Success {
        super::own_writes::succeeded(&job.id, started);
    }
    if outcome == AttemptOutcome::Success
        && matches!(
            cause,
            RunCause::Verify | RunCause::Startup | RunCause::CatchUp
        )
    {
        if let Err(error) = crate::syncjobs::update_job_state(&job.id, |state| {
            state.last_verify = Some(now_secs());
            state.verify_cursor = cursor;
        }) {
            log(&format!("verification state for {}: {error}", job.id));
        }
    }
    outcome
}

/// Writes the run mark of `runner` unless another run holds the job
/// (`Ok(None)`): the daemon yields only to other runners, every other
/// runner to any live mark (`running_now`).
pub(super) fn admit(
    job: &SyncJob,
    runner: Runner,
    cause: RunCause,
    started: i64,
) -> Result<Option<crate::syncjobs::JobState>, String> {
    let mut admitted = false;
    let state = crate::syncjobs::update_job_state(&job.id, |state| {
        if state
            .running_now(started)
            .is_some_and(|mark| runner != Runner::Daemon || mark.runner != Runner::Daemon)
        {
            return;
        }
        admitted = true;
        state.running = Some(RunMark {
            runner,
            cause,
            started,
            alive: started,
            stalled_since: None,
        });
        state.last_attempt = Some(started);
        state.last_runner = Some(runner);
        state.last_cause = Some(cause);
    })
    .map_err(|error| error.to_string())?;
    Ok(admitted.then_some(state))
}

/// How an attempt runs besides the job: its runner (only the daemon
/// observes its own writes) and a pair lock wait other than the job's.
#[derive(Clone, Copy, Debug)]
pub(super) struct AttemptWith {
    pub runner: Runner,
    pub lock_wait: Option<std::time::Duration>,
}

impl AttemptWith {
    fn daemon() -> Self {
        Self {
            runner: Runner::Daemon,
            lock_wait: None,
        }
    }
}

/// One attempt; `outcome` receives the engine's outcome when a sync ran.
pub(super) fn attempt(
    job: &SyncJob,
    state: &crate::syncjobs::JobState,
    cancel: &AtomicBool,
    cause: RunCause,
    progress: Arc<AtomicI64>,
    with: AttemptWith,
    outcome: &mut Option<crate::bisync::Outcome>,
) -> (AttemptOutcome, JobResult) {
    if (super::platform::requires_storage_access(&job.source)
        || super::platform::requires_storage_access(&job.target))
        && super::host_state::storage_access() != Some(true)
    {
        return failed(
            FailureKind::Access,
            "Dateizugriff fehlt: Zugriff auf alle Dateien erlauben.".into(),
        );
    }
    if cancel.load(Ordering::Acquire) {
        return cancelled();
    }
    let volume = state
        .pending_trigger
        .as_ref()
        .filter(|pending| pending.kind == crate::syncjobs::PendingKind::Connect)
        .and_then(|pending| pending.volume.as_deref())
        .or_else(|| {
            (job.trigger == crate::syncjobs::Trigger::OnConnect
                && matches!(
                    cause,
                    RunCause::Connect | RunCause::Retry | RunCause::Confirmed
                ))
            .then(|| state.last_connect.as_ref().map(|mark| mark.volume.as_str()))
            .flatten()
        });
    if let Some(volume) = volume {
        if !super::connect_triggers::still_present(job, volume) {
            return failed(
                FailureKind::Unreachable,
                "Das auslösende Laufwerk ist nicht mehr am gespeicherten Ort angeschlossen.".into(),
            );
        }
    }
    if job.is_vault() {
        return vault_attempt(job, state, cancel, cause, &crate::vault::run_vault_job);
    }
    let mut prepared = match PreparedJob::new(job, now_secs()) {
        Ok(prepared) => prepared,
        Err(error) => return failed(FailureKind::Config, error),
    };
    if let Err(error) = run_job_hook(job, HookPhase::Before, None, cancel) {
        let result = if cancel.load(Ordering::Acquire) {
            cancelled()
        } else {
            failed(FailureKind::Hook, error)
        };
        return cleanup(job, result, cancel);
    }
    let (a, root_a) = match crate::connect::resolve_endpoint(&job.source) {
        Ok(value) => value,
        Err(error) => {
            return cleanup(
                job,
                failed(
                    super::job_triggers::connect_failure(&error),
                    format!("Quelle: {error}"),
                ),
                cancel,
            )
        }
    };
    if cancel.load(Ordering::Acquire) {
        return cleanup(job, cancelled(), cancel);
    }
    let (b, root_b) = match crate::connect::resolve_endpoint(&job.target) {
        Ok(value) => value,
        Err(error) => {
            return cleanup(
                job,
                failed(
                    super::job_triggers::connect_failure(&error),
                    format!("Ziel: {error}"),
                ),
                cancel,
            )
        }
    };
    if cancel.load(Ordering::Acquire) {
        return cleanup(job, cancelled(), cancel);
    }
    // Syntax was checked before hooks; matching takes the engine's pair case policy.
    prepared.ignore = match job
        .checked_ignore_for(crate::bisync::pair_key_policy(&*a, &root_a, &*b, &root_b).fold_case)
    {
        Ok(ignore) => ignore,
        Err(error) => return cleanup(job, failed(FailureKind::Config, error), cancel),
    };
    let filter = prepared
        .ignore
        .walk_filter(job.include_hidden, prepared.bounds);
    let mut settings = match run_settings(job, state, cause) {
        Ok(settings) => settings,
        Err(error) => return cleanup(job, failed(FailureKind::Internal, error), cancel),
    };
    if let Some(wait) = with.lock_wait {
        settings.lock_wait = wait;
    }
    let observe = with.runner == Runner::Daemon;
    if observe {
        super::own_writes::forget(&job.id);
    }
    let observer = super::own_writes::Observer {
        job_id: job.id.clone(),
        a: a.clone(),
        b: b.clone(),
        root_a: root_a.clone(),
        root_b: root_b.clone(),
        source: job.source.clone(),
        target: job.target.clone(),
        generation: state.last_attempt.unwrap_or(0),
        progress,
    };
    let out = crate::bisync::run_with(crate::bisync::RunRequest {
        a: &*a,
        root_a: &root_a,
        b: &*b,
        root_b: &root_b,
        opts: prepared.opts,
        filter: &filter,
        cancel,
        settings,
        observer: if observe { Some(&observer) } else { None },
    });
    let result = crate::syncjobs::classify_run(&out, cancel.load(Ordering::Acquire), now_secs());
    log(&format!(
        "ran '{}' [{}]: {}→ {}← {}del {}conf {}err: {}",
        job.name,
        job.trigger.as_str(),
        result.1.a_to_b,
        result.1.b_to_a,
        result.1.deleted,
        result.1.conflicts,
        result.1.errors,
        result.1.note
    ));
    if let Some(summary) = out.omissions.summary() {
        log(&format!(
            "sync '{}' completed with omissions: {summary}",
            job.name
        ));
    }
    *outcome = Some(out);
    finish(job, result, cancel)
}

/// Engine settings: own state, verify depth, a confirmed stop (consumed).
fn run_settings(
    job: &SyncJob,
    state: &crate::syncjobs::JobState,
    cause: RunCause,
) -> Result<crate::bisync::RunSettings, String> {
    let mut settings = crate::bisync::RunSettings::for_job(&job.id);
    if matches!(
        cause,
        RunCause::Verify | RunCause::Startup | RunCause::CatchUp
    ) {
        settings.depth = crate::bisync::ScanDepth::VerifySources;
    }
    if let Some(block) = state.blocked.as_ref().filter(|block| block.confirmed) {
        if let Some(confirmation) = crate::syncjobs::block_confirmation(&block.kind) {
            settings.confirmed.push(confirmation);
        }
        crate::syncjobs::update_job_state(&job.id, |state| {
            if let Some(current) = state
                .blocked
                .as_mut()
                .filter(|current| current.kind == block.kind && current.since == block.since)
            {
                current.confirmed = false;
            }
            if state.pending_trigger.as_ref().is_some_and(|p| {
                p.kind == crate::syncjobs::PendingKind::Confirmed
                    && p.since <= state.running.as_ref().map_or(i64::MIN, |mark| mark.started)
            }) {
                state.pending_trigger = None;
            }
        })
        .map_err(|error| error.to_string())?;
    }
    Ok(settings)
}

/// The after hook of a finished attempt, the cleanup hook of a cancelled one.
fn finish(
    job: &SyncJob,
    result: (AttemptOutcome, JobResult),
    cancel: &AtomicBool,
) -> (AttemptOutcome, JobResult) {
    if matches!(result.0, AttemptOutcome::Cancelled) {
        cleanup(job, result, cancel)
    } else {
        let mut result = result;
        if let Err(error) = run_job_hook(job, HookPhase::After, Some(&result.0), cancel) {
            add_hook_failure(&mut result, error);
            if cancel.load(Ordering::Acquire) {
                result.0 = AttemptOutcome::Cancelled;
                return cleanup(job, result, cancel);
            }
        }
        result
    }
}

fn cleanup(
    job: &SyncJob,
    mut result: (AttemptOutcome, JobResult),
    cancel: &AtomicBool,
) -> (AttemptOutcome, JobResult) {
    if let Err(error) = run_job_hook(job, HookPhase::Cleanup, Some(&result.0), cancel) {
        add_hook_failure(&mut result, error);
    }
    result
}

fn add_hook_failure(result: &mut (AttemptOutcome, JobResult), error: String) {
    result.1.errors = result.1.errors.saturating_add(1);
    result.1.note = format!("{}; {error}", result.1.note);
    if matches!(result.0, AttemptOutcome::Success) {
        result.0 = AttemptOutcome::Failed(JobError {
            kind: FailureKind::Hook,
            message: error,
        });
    }
}

fn failed(kind: FailureKind, message: String) -> (AttemptOutcome, JobResult) {
    (
        AttemptOutcome::Failed(JobError {
            kind,
            message: message.clone(),
        }),
        JobResult {
            when: now_secs(),
            errors: 1,
            note: message,
            ..Default::default()
        },
    )
}

fn cancelled() -> (AttemptOutcome, JobResult) {
    (
        AttemptOutcome::Cancelled,
        JobResult {
            when: now_secs(),
            note: "abgebrochen".into(),
            ..Default::default()
        },
    )
}

pub(super) fn persist(
    job: &SyncJob,
    started: i64,
    cause: RunCause,
    outcome: AttemptOutcome,
    result: JobResult,
) -> bool {
    persist_as(job, Runner::Daemon, started, cause, outcome, result)
}

pub(super) fn persist_as(
    job: &SyncJob,
    runner: Runner,
    started: i64,
    cause: RunCause,
    outcome: AttemptOutcome,
    result: JobResult,
) -> bool {
    let finished = now_secs();
    let report = AttemptReport {
        runner,
        cause,
        started,
        finished,
        outcome,
        result: Some(result),
    };
    if let Err(error) = crate::syncjobs::record_attempt(&job.id, &report) {
        log(&format!(
            "could not persist attempt for '{}': {error}",
            job.name
        ));
        return false;
    }
    true
}

struct PreparedJob {
    opts: crate::bisync::BisyncOptions,
    ignore: crate::syncjobs::JobIgnore,
    bounds: (u64, u64, i64, i64),
}

impl PreparedJob {
    fn new(job: &SyncJob, now: i64) -> Result<Self, String> {
        job.validate()?;
        Ok(Self {
            opts: job.checked_opts(false)?,
            ignore: job.checked_ignore()?,
            bounds: job.checked_filter_bounds(now)?,
        })
    }
}

#[cfg(test)]
#[path = "job_tests.rs"]
mod tests;
