//! Runs of project-managed setups (plan C4 „Eingefrorene Setups im
//! Hintergrund“, C5 „Projektsperre“ and „Lauf mit Konfliktliste und
//! Läuferkennung“). Every runner (service, run thread, `submit`/`resolve`,
//! desktop „Jetzt“, Android) goes through [`run_project_job`]: project lock
//! → own order → member gate → freeze marks → run mark of the runner →
//! the service's own attempt → conflict list. Only one runner writes the
//! run mark, after the project lock.
use std::collections::HashMap;
use std::io;
use std::sync::atomic::{AtomicBool, AtomicI64};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Serialize;

use super::state::{log, now_secs};
use crate::project::{ConflictRecord, Env, ProjectLockGuard, ProjectRecord, WorkState};
use crate::syncjobs::{
    AttemptOutcome, AttemptReport, BlockKind, FailureKind, JobError, RunCause, Runner, SyncJob,
};

/// Who renews the run mark's `alive` (B6-05 Nr. 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heartbeat {
    /// The service's supervisor renews it.
    Supervisor,
    /// A helper thread of the run renews it every 30 s.
    Own,
}

/// A safety stop the user confirmed for this run (desktop, C5).
#[derive(Clone, Debug)]
pub struct ProjectConfirmation {
    pub kind: BlockKind,
    pub source: String,
    pub target: String,
}

/// How a project run is started.
#[derive(Clone, Debug)]
pub struct ProjectRunContext {
    pub runner: Runner,
    pub cause: RunCause,
    pub started: i64,
    pub heartbeat: Heartbeat,
    pub confirmed: Option<ProjectConfirmation>,
    /// Wait for the project lock and the pair lock: 600 s for `submit`,
    /// `resolve` and the run thread, 0 s otherwise (C5).
    pub lock_wait: Duration,
}

/// How a project run ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RunKind {
    Ran,
    Frozen,
    Busy,
    Unreadable,
    Skipped,
    Failed,
}

/// What a project run reports (C5 `SubmitReport` per pair).
#[derive(Clone, Debug, Serialize)]
pub struct ProjectRunReport {
    pub job_id: String,
    pub device_id: String,
    pub folder: String,
    pub kind: RunKind,
    pub text: String,
    pub to_member: u64,
    pub to_hub: u64,
    pub deleted: u64,
    pub errors: u64,
    /// The safety stop of the run, with its message (C5 „Sicherheitsstopps“).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blocked: Option<String>,
    pub conflicts: Vec<ConflictRecord>,
    #[serde(skip)]
    pub outcome: Option<AttemptOutcome>,
    /// The engine's conflicts of the run, with their signatures (for
    /// `resolve`, C5 „Signaturregel“).
    #[serde(skip)]
    pub engine_conflicts: Vec<crate::bisync::Conflict>,
    /// The pair's state key after the run (for `resolve`).
    #[serde(skip)]
    pub state_key: Option<crate::bisync::StateKey>,
    /// The engine's outcome, for desktop and Android to show like their own runs.
    #[serde(skip)]
    pub run: RunHandle,
}

/// The engine's outcome of a project run, taken once by its surface.
#[derive(Clone, Debug, Default)]
pub struct RunHandle(Arc<Mutex<Option<crate::bisync::Outcome>>>);

impl RunHandle {
    pub(super) fn set(&self, out: crate::bisync::Outcome) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(out);
    }

    /// The outcome; `None` when the run did not start or it was taken.
    pub fn take(&self) -> Option<crate::bisync::Outcome> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).take()
    }
}

impl ProjectRunReport {
    pub(super) fn new(job: &SyncJob, kind: RunKind, text: impl Into<String>) -> Self {
        Self {
            job_id: job.id.clone(),
            device_id: String::new(),
            folder: String::new(),
            kind,
            text: text.into(),
            to_member: 0,
            to_hub: 0,
            deleted: 0,
            errors: 0,
            blocked: None,
            conflicts: Vec::new(),
            outcome: None,
            engine_conflicts: Vec::new(),
            state_key: None,
            run: RunHandle::default(),
        }
    }
}

/// Runs `f` under the project lock of `project_id`, waiting at most `wait`
/// (`resolve` keeps it over its whole course, C5).
pub fn with_project_lock<T>(
    project_id: &str,
    wait: Duration,
    cancel: &AtomicBool,
    f: impl FnOnce(&ProjectLockGuard) -> T,
) -> Result<T, String> {
    let guard =
        take_lock(project_id, wait, cancel).map_err(|error| lock_text(project_id, &error))?;
    Ok(f(&guard))
}

fn take_lock(
    project_id: &str,
    wait: Duration,
    cancel: &AtomicBool,
) -> io::Result<ProjectLockGuard> {
    if wait.is_zero() {
        crate::project::run_lock::try_lock(project_id)
    } else {
        crate::project::run_lock::lock_wait(project_id, wait, cancel)
    }
}

fn lock_text(project: &str, error: &io::Error) -> String {
    match error.kind() {
        io::ErrorKind::WouldBlock => format!("Projekt {project} wird gerade abgeglichen"),
        io::ErrorKind::Interrupted => "abgebrochen".into(),
        _ => format!("Projektsperre: {error}"),
    }
}

/// The report of a run the project lock of `project` refused (Tor 2
/// R42-B-03): only a lock another run holds (`WouldBlock`) is busy; a
/// cancel and every other error (a lock file that cannot be opened) fail
/// and keep their text, so no surface shows them as „besetzt“.
fn lock_refused(job: &SyncJob, project: &str, error: &io::Error) -> ProjectRunReport {
    let kind = if error.kind() == io::ErrorKind::WouldBlock {
        RunKind::Busy
    } else {
        RunKind::Failed
    };
    ProjectRunReport::new(job, kind, lock_text(project, error))
}

/// Whether a freeze mark lies on the pair of `job` under the lock ID the
/// tick keeps in the work file (C4 „Ruhiges Überspringen“); the mark's
/// refusal text when it does. Local files only.
pub fn frozen_skip(job: &SyncJob) -> Option<String> {
    let project = job.project.as_deref()?;
    let store = crate::project::ProjectStore::open_default();
    let work = store.work_file(project).ok()?;
    let lock_id = work.lock_ids.get(&job.id)?;
    let marks = crate::bisync::freeze_marks::reasons(lock_id).ok()?;
    marks.first().map(|mark| mark.refusal().to_string())
}

static QUIET: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

/// Writes the status `text` of a run that did not start once per change
/// (no run mark, no log line, C4 B4-04).
fn note_once(job: &SyncJob, started: i64, cause: RunCause, text: Option<&str>) {
    let mut guard = QUIET.lock().unwrap_or_else(|e| e.into_inner());
    let map = guard.get_or_insert_with(HashMap::new);
    match text {
        None => {
            map.remove(&job.id);
        }
        Some(text) if map.get(&job.id).map(String::as_str) == Some(text) => {}
        Some(text) => {
            map.insert(job.id.clone(), text.to_owned());
            let result = crate::syncjobs::JobResult {
                when: now_secs(),
                note: text.to_owned(),
                ..Default::default()
            };
            let report = AttemptReport {
                runner: Runner::Daemon,
                cause,
                started,
                finished: now_secs(),
                outcome: AttemptOutcome::Cancelled,
                result: Some(result),
            };
            if let Err(error) = crate::syncjobs::record_quiet_attempt(&job.id, &report) {
                log(&format!("status of '{}' not stored: {error}", job.name));
            }
        }
    }
}

/// The service's branch for setups with `project` (`run_for`, before any
/// run mark): skips a frozen pair quietly, else one run without waiting.
pub(super) fn run_from_daemon(
    job: &SyncJob,
    started: i64,
    cause: RunCause,
    cancel: &AtomicBool,
    progress: Arc<AtomicI64>,
) -> AttemptOutcome {
    run_from_daemon_with(
        job,
        started,
        cause,
        cancel,
        progress,
        |context, cancel, progress| run_project_job(job, context, cancel, progress, None),
    )
}

/// [`run_from_daemon`] with the project run it starts (tests pass one with
/// their own project context).
pub(super) fn run_from_daemon_with(
    job: &SyncJob,
    started: i64,
    cause: RunCause,
    cancel: &AtomicBool,
    progress: Arc<AtomicI64>,
    run: impl FnOnce(ProjectRunContext, &AtomicBool, Arc<AtomicI64>) -> ProjectRunReport,
) -> AttemptOutcome {
    if let Some(text) = frozen_skip(job) {
        note_once(job, started, cause, Some(&text));
        return AttemptOutcome::Cancelled;
    }
    let cursor = super::job_triggers::host_cursor(job);
    let context = ProjectRunContext {
        runner: Runner::Daemon,
        cause,
        started,
        heartbeat: Heartbeat::Supervisor,
        confirmed: None,
        lock_wait: Duration::ZERO,
    };
    let report = run(context, cancel, progress);
    match report.kind {
        RunKind::Frozen | RunKind::Unreadable | RunKind::Skipped => {
            note_once(job, started, cause, Some(&report.text));
        }
        RunKind::Busy => {}
        RunKind::Ran | RunKind::Failed => note_once(job, started, cause, None),
    }
    let outcome = report.outcome.unwrap_or(match report.kind {
        RunKind::Failed => AttemptOutcome::Failed(JobError {
            kind: FailureKind::Internal,
            message: report.text.clone(),
        }),
        _ => AttemptOutcome::Cancelled,
    });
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

/// One run of a project setup by any runner (C5). `held` is the project
/// lock the caller already holds (`resolve`, `submit`), else it is taken
/// with `context.lock_wait`.
pub fn run_project_job(
    job: &SyncJob,
    context: ProjectRunContext,
    cancel: &AtomicBool,
    progress: Arc<AtomicI64>,
    held: Option<&ProjectLockGuard>,
) -> ProjectRunReport {
    match Env::load() {
        Ok(env) => run_project_job_in(&env, job, context, cancel, progress, held),
        Err(error) => {
            ProjectRunReport::new(job, RunKind::Failed, format!("Share-Identität: {error}"))
        }
    }
}

/// [`run_project_job`] with an explicit project context (tests).
pub fn run_project_job_in(
    env: &Env,
    job: &SyncJob,
    context: ProjectRunContext,
    cancel: &AtomicBool,
    progress: Arc<AtomicI64>,
    held: Option<&ProjectLockGuard>,
) -> ProjectRunReport {
    let _awake = crate::keep_awake::hold(crate::keep_awake::Reason::SyncRun);
    let Some(project_id) = job.project.clone() else {
        return ProjectRunReport::new(job, RunKind::Failed, "kein Projekt-Setup");
    };
    let record = match env.store.read_record(&project_id) {
        Ok(record) => record,
        // An entry that is there but unreadable is no orphan: `project
        // cleanup` would remove the setups of a project that may stay (A-44,
        // Tor 2 R13-N-03).
        Err(error) if env.store.has_record_file(&project_id) => {
            let file = crate::project::ProjectStore::record_file_name(&project_id);
            let text = crate::project::unreadable_entry(&file, &error);
            return ProjectRunReport::new(job, RunKind::Skipped, text);
        }
        Err(_) => {
            return ProjectRunReport::new(
                job,
                RunKind::Skipped,
                "Projekt nicht mehr auf diesem Gerät – Setup verwaist (`project cleanup`)",
            )
        }
    };
    let own;
    let _lock = match held.filter(|guard| guard.project_id() == project_id) {
        Some(guard) => guard,
        None => match take_lock(&project_id, context.lock_wait, cancel) {
            Ok(guard) => {
                own = guard;
                &own
            }
            Err(error) => return lock_refused(job, &record.name, &error),
        },
    };
    super::job_project_run::run_locked(env, &record, job, context, cancel, progress)
}

/// Whether `state` of the hub holds every pair (C4: no run while the own
/// order is active).
pub(super) fn own_order_text(state: &WorkState) -> Option<String> {
    match state {
        WorkState::Active { goal, .. } => {
            Some(format!("eingefroren: eigener Auftrag läuft (Ziel {goal})"))
        }
        _ => None,
    }
}

/// `record`'s display name of `device_id`.
pub(super) fn label_of(record: &ProjectRecord, device_id: &str) -> String {
    record
        .shared
        .as_ref()
        .map(|shared| shared.label_of(device_id))
        .unwrap_or_else(|| device_id.to_owned())
}

/// Renews `alive` of the run mark every 30 s while held (Heartbeat::Own,
/// like the desktop's renewal).
pub(super) struct OwnHeartbeat {
    stop: Option<crossbeam_channel::Sender<()>>,
    worker: Option<std::thread::JoinHandle<()>>,
}

impl OwnHeartbeat {
    pub(super) fn start(job_id: &str, runner: Runner, started: i64) -> Self {
        Self::start_every(job_id, runner, started, Duration::from_secs(30))
    }

    /// `start` renewing every `every` (tests shorten the 30 s).
    fn start_every(job_id: &str, runner: Runner, started: i64, every: Duration) -> Self {
        let (stop, rx) = crossbeam_channel::bounded::<()>(1);
        let id = job_id.to_owned();
        let worker = std::thread::Builder::new()
            .name("se-project-alive".into())
            .spawn(move || {
                while matches!(
                    rx.recv_timeout(every),
                    Err(crossbeam_channel::RecvTimeoutError::Timeout)
                ) {
                    let renewed = crate::syncjobs::update_job_state(&id, |state| {
                        if let Some(mark) = state
                            .running
                            .as_mut()
                            .filter(|mark| mark.runner == runner && mark.started == started)
                        {
                            mark.alive = now_secs();
                        }
                    });
                    if let Err(error) = renewed {
                        log(&format!("run mark of {id} not renewed: {error}"));
                        break;
                    }
                }
            })
            .ok();
        Self {
            stop: Some(stop),
            worker,
        }
    }
}

impl Drop for OwnHeartbeat {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.try_send(());
        }
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
#[path = "job_project_tests.rs"]
pub(super) mod tests;
