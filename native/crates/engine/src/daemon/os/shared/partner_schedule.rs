//! Scheduler boundary for own jobs: held duplicate pairs never reach startup,
//! volume registration, watches, or scheduled admission.
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use crate::syncjobs::{PendingKind, RunCause, SyncJob};

use super::job_supervisor::{EnqueueStatus, JobSupervisor};
use super::state::{log, now_secs};

pub(super) fn runnable_jobs(
    jobs: &[SyncJob],
    held_reason: impl Fn(&SyncJob) -> Option<String>,
) -> (Cow<'_, [SyncJob]>, HashSet<String>) {
    let held: HashSet<_> = jobs
        .iter()
        .filter(|job| held_reason(job).is_some())
        .map(|job| job.id.clone())
        .collect();
    let runnable = if held.is_empty() {
        Cow::Borrowed(jobs)
    } else {
        Cow::Owned(
            jobs.iter()
                .filter(|job| !held.contains(&job.id))
                .cloned()
                .collect(),
        )
    };
    (runnable, held)
}

pub(super) fn schedule(
    job_supervisor: &mut JobSupervisor,
    jobs: &[SyncJob],
    events: &HashMap<String, RunCause>,
    now: i64,
    timer_since: Option<i64>,
    generation: &str,
) {
    let mut states = crate::syncjobs::load_job_states(jobs);
    let active: HashSet<String> = job_supervisor
        .active_ids()
        .into_iter()
        .map(str::to_string)
        .collect();
    if super::job_recheck::refresh(jobs, &states, now, &active) {
        states = crate::syncjobs::load_job_states(jobs);
    }
    for job in jobs {
        let Some(state) = states
            .get(&job.id)
            .filter(|state| state.load_error.is_none())
        else {
            continue;
        };
        let mut cause = super::due::due_now(job, state, now, timer_since);
        if cause.is_none()
            && state.blocked.is_none()
            && state.consecutive_failures == 0
            && job.enabled
            && job.active_now(now)
        {
            cause = events.get(&job.id).copied();
        }
        if cause.is_none()
            && state.blocked.is_none()
            && state.consecutive_failures == 0
            && job.enabled
            && job.active_now(now)
            && job.trigger == crate::syncjobs::Trigger::RealTime
            && job.verify_interval_secs > 0
            && state.last_verify.map_or(true, |at| {
                now.saturating_sub(at)
                    >= i64::try_from(job.verify_interval_secs).unwrap_or(i64::MAX)
            })
        {
            super::job_triggers::persist(&job.id, PendingKind::Verify, now, None);
            cause = Some(RunCause::Verify);
        }
        if let Some(cause) = cause {
            enqueue_job(job_supervisor, job, cause, generation);
        }
    }
}

fn enqueue_job(supervisor: &mut JobSupervisor, job: &SyncJob, cause: RunCause, generation: &str) {
    if super::run_loop::stop_requested(generation) {
        return;
    }
    if matches!(cause, RunCause::Interval | RunCause::Calendar) {
        super::job_triggers::persist(&job.id, PendingKind::Other, now_secs(), None);
    }
    match supervisor.enqueue_cause(job, cause) {
        Ok(EnqueueStatus::Started | EnqueueStatus::Queued) => {
            log(&format!("job queued '{}'", job.name));
        }
        Ok(EnqueueStatus::AlreadyScheduled | EnqueueStatus::RecentlyAttempted) => {}
        Err(error) => log(&error),
    }
}
