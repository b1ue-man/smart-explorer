//! C7: shared request policy for the CLI and the worker's request inbox.
use std::collections::HashSet;
use std::path::Path;

use crate::partner::{
    run_requests, PartnerResult, RequestOutcome, RunAction, RunCauseWire, RunRequest, RUN_LOCAL,
};
use crate::syncjobs::{PendingKind, RunCause, SyncJob, Trigger};

use super::job_supervisor::{EnqueueStatus, JobSupervisor};
use super::state::{self, SchedulingControls};

#[derive(Clone, Copy)]
pub(super) struct Gates<'a> {
    pub(super) sync_enabled: bool,
    pub(super) controls: SchedulingControls,
    pub(super) device: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Operation {
    Cancel,
    EnqueueManual,
    Persist(PendingKind),
}

fn device_name() -> String {
    crate::support_dirs::host()
        .map(|host| host.device_name.trim())
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .or_else(|| std::env::var("COMPUTERNAME").ok())
        .or_else(|| std::env::var("HOSTNAME").ok())
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| "Lokalgerät".into())
}

pub(super) fn operation(
    job: &SyncJob,
    action: RunAction,
    cause: RunCauseWire,
    gates: Gates<'_>,
    held: impl FnOnce() -> Option<String>,
) -> Result<Operation, String> {
    let device = gates.device;
    if !gates.sync_enabled {
        return Err(format!(
            "Hintergrund-Sync auf {device} ausgeschaltet – Lauf nicht gestartet"
        ));
    }
    if gates.controls.defer_scheduling {
        return Err(format!(
            "{device} führt Syncs im periodischen Modus aus – Lauf dort starten oder Dauerbetrieb einschalten"
        ));
    }
    if !gates.controls.permit_mutation {
        return Err(format!(
            "Hintergrunddienst auf {device} darf gerade nichts ändern"
        ));
    }
    if let Some(reason) = held() {
        return Err(reason);
    }
    if action == RunAction::Cancel {
        return Ok(Operation::Cancel);
    }
    if !job.enabled {
        return Err(format!(
            "{} ist auf {device} pausiert – zuerst fortsetzen",
            job.name
        ));
    }
    match (cause, job.trigger) {
        (RunCauseWire::Manual, _) => Ok(Operation::EnqueueManual),
        (RunCauseWire::Startup, Trigger::OnStartup) => Ok(Operation::Persist(PendingKind::Startup)),
        (RunCauseWire::Connect, Trigger::OnConnect) => Ok(Operation::Persist(PendingKind::Connect)),
        _ => Err(format!("Auslöser passt nicht mehr zum Setup {}", job.name)),
    }
}

/// Request a run or cancellation from a live local worker without starting a
/// worker or mutating sync state in the caller's process.
pub fn request_local(job: &SyncJob, action: RunAction) -> Result<(), String> {
    request_local_at(
        &run_requests::default_dir(),
        job,
        action,
        state::is_running(),
        || {
            operation(
                job,
                action,
                RunCauseWire::Manual,
                Gates {
                    sync_enabled: super::run_start_reason::sync_enabled(),
                    controls: state::scheduling_controls(),
                    device: &device_name(),
                },
                || crate::partner::held_reason(job),
            )
            .map(|_| ())
        },
    )
}

pub(super) fn request_local_at(
    dir: &Path,
    job: &SyncJob,
    action: RunAction,
    has_heartbeat: bool,
    check: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    if !has_heartbeat {
        return Err("Hintergrunddienst läuft nicht – Lauf nicht angefordert".into());
    }
    check()?;
    // The inbox retains independent run/cancel requests in timestamp order.
    let mut id = [0; 8];
    getrandom::getrandom(&mut id).map_err(|error| error.to_string())?;
    run_requests::write(
        dir,
        &RunRequest {
            job_id: job.id.clone(),
            action,
            cause: RunCauseWire::Manual,
            from: RUN_LOCAL.into(),
            binding: String::new(),
            request_id: format!("{:016x}", u64::from_be_bytes(id)),
            at_ms: chrono::Utc::now().timestamp_millis(),
        },
    )
    .map_err(|error| error.to_string())
}

pub(super) fn poll(
    supervisor: &mut JobSupervisor,
    jobs: &[SyncJob],
    sync_enabled: bool,
    controls: SchedulingControls,
    now: i64,
    may_execute: impl Fn() -> bool,
) {
    let dir = run_requests::default_dir();
    let device = std::cell::OnceCell::new();
    process(&dir, |request| {
        if !may_execute() {
            return Err("Hintergrunddienst wird beendet – Lauf nicht gestartet".into());
        }
        let job = jobs
            .iter()
            .find(|job| job.id == request.job_id)
            .ok_or_else(|| "Setup nicht mehr vorhanden".to_string())?;
        if request.from != RUN_LOCAL
            && !crate::partner::is_current_peer(job, &request.from, &request.binding)
        {
            return Err("Das anfragende Gerät ist kein aktuelles Gegengerät dieses Setups".into());
        }
        let gates = Gates {
            sync_enabled,
            controls,
            device: device.get_or_init(device_name),
        };
        let operation = operation(job, request.action, request.cause, gates, || {
            crate::partner::held_reason(job)
        })?;
        dispatch(supervisor, job, operation, now)
    });
}

fn dispatch(
    supervisor: &mut JobSupervisor,
    job: &SyncJob,
    operation: Operation,
    now: i64,
) -> Result<String, String> {
    match operation {
        Operation::Cancel => {
            let active = supervisor.active_ids().contains(&job.id.as_str());
            supervisor.cancel_jobs(&HashSet::from([job.id.clone()]));
            if active {
                Ok("Abbruch angefordert".into())
            } else {
                Err("kein Lauf des Hintergrunddiensts aktiv".into())
            }
        }
        Operation::EnqueueManual => match supervisor
            .enqueue_cause(job, RunCause::Manual)
            .map_err(|_| "Lauf konnte nicht eingeplant werden")?
        {
            EnqueueStatus::Started | EnqueueStatus::Queued => Ok("Lauf angefordert".into()),
            EnqueueStatus::AlreadyScheduled => Err("Lauf bereits eingeplant oder aktiv".into()),
            EnqueueStatus::RecentlyAttempted => Err("Lauf wurde gerade erst versucht".into()),
        },
        Operation::Persist(kind) => {
            if super::job_triggers::persist(&job.id, kind, now, None) {
                Ok("Auslöser vorgemerkt".into())
            } else {
                Err("Auslöser konnte nicht gespeichert werden".into())
            }
        }
    }
}

pub(super) fn process(dir: &Path, mut execute: impl FnMut(&RunRequest) -> Result<String, String>) {
    for entry in run_requests::take_all(dir) {
        let request = match entry {
            Ok(request) => request,
            Err(error) => {
                state::log(&format!("run-requests: {error}"));
                continue;
            }
        };
        let (ok, message) = match execute(&request) {
            Ok(message) => (true, message),
            Err(message) => (false, message),
        };
        state::log(&format!(
            "run-requests '{}', {:?}/{}: {message}",
            request.job_id,
            request.action,
            request.cause.as_str(),
        ));
        if request.from == RUN_LOCAL {
            continue;
        }
        let outcome = RequestOutcome {
            job_id: request.job_id,
            from: request.from,
            result: PartnerResult {
                request_id: request.request_id,
                ok,
                message,
            },
        };
        if let Err(error) = run_requests::record_outcome(dir, &outcome) {
            state::log(&format!("run-requests result could not be stored: {error}"));
        }
    }
}

#[cfg(test)]
#[path = "partner_requests_tests.rs"]
mod tests;
