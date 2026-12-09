//! The two project threads of the service (plan C9): `se-project-tick`
//! runs `project::tick::background_tick` every 5 s (the 60 s steps every
//! twelfth pass) and never waits for a sync; `se-project-runs` executes
//! the members' queued requests one after another under the project lock
//! (600 s), so heartbeat and state reads never wait behind a sync.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use super::state::log;
use crate::project::tick::QueuedRequests;
use crate::project::Env;
use crate::syncjobs::Runner;

const TICK: Duration = Duration::from_secs(5);
const SLOW_EVERY: u32 = 12;

static RUNS_ACTIVE: AtomicBool = AtomicBool::new(false);
static PERMITTED: AtomicBool = AtomicBool::new(false);
/// The cancel flag of the request the run thread executes; an `Arc` so
/// the shared-storage registration can cancel it (Tor 2 R4-B-03).
static CANCEL_RUN: LazyLock<Arc<AtomicBool>> = LazyLock::new(|| Arc::new(AtomicBool::new(false)));

/// A run of the run thread is going on (auto-update idle check, B4-11).
pub fn runs_active() -> bool {
    RUNS_ACTIVE.load(Ordering::Acquire)
}

/// The run loop's flag „Projektläufe erlaubt“ (`sync_enabled &&
/// permit_mutation`); clearing it cancels a running request. `SeqCst`
/// pairs with `begin_run`.
pub fn set_permitted(permitted: bool) {
    PERMITTED.store(permitted, Ordering::SeqCst);
    if !permitted {
        CANCEL_RUN.store(true, Ordering::SeqCst);
    }
}

static THREADS: Mutex<Option<ProjectThreads>> = Mutex::new(None);

/// Starts the project threads of this service (once; `run_loop`).
pub fn start_threads() {
    let mut threads = THREADS.lock().unwrap_or_else(|e| e.into_inner());
    if threads.is_none() {
        *threads = Some(ProjectThreads::start());
    }
}

/// Cancels and joins the project threads (`stop_daemon`).
pub fn stop_threads() {
    let taken = THREADS.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(mut threads) = taken {
        threads.stop_and_join();
    }
}

/// The running project threads.
pub struct ProjectThreads {
    stop: Arc<AtomicBool>,
    tick: Option<JoinHandle<()>>,
    runs: Option<JoinHandle<()>>,
}

impl ProjectThreads {
    /// Starts both threads (from `run_loop` after the share host exists).
    pub fn start() -> Self {
        Self::start_with(tick_loop, run_loop)
    }

    /// Starts both threads with the loops they run (tests inject them).
    fn start_with(
        tick_fn: impl FnOnce(&AtomicBool, &Mutex<Vec<QueuedRequests>>) + Send + 'static,
        runs_fn: impl FnOnce(&AtomicBool, &Mutex<Vec<QueuedRequests>>) + Send + 'static,
    ) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let queue: Arc<Mutex<Vec<QueuedRequests>>> = Arc::new(Mutex::new(Vec::new()));
        let tick = {
            let (stop, queue) = (stop.clone(), queue.clone());
            std::thread::Builder::new()
                .name("se-project-tick".into())
                .spawn(move || tick_fn(&stop, &queue))
                .map_err(|error| log(&format!("project tick not started: {error}")))
                .ok()
        };
        let runs = {
            let (stop, queue) = (stop.clone(), queue.clone());
            std::thread::Builder::new()
                .name("se-project-runs".into())
                .spawn(move || runs_fn(&stop, &queue))
                .map_err(|error| log(&format!("project runs not started: {error}")))
                .ok()
        };
        Self { stop, tick, runs }
    }

    /// Cancels a running request and joins both threads (`stop_daemon`).
    /// `stop` is set before the cancel flag, both `SeqCst` like
    /// `begin_run`, so a request the run thread is just starting is
    /// either not started or cancelled (R2-B-03).
    pub fn stop_and_join(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        CANCEL_RUN.store(true, Ordering::SeqCst);
        for handle in [self.tick.take(), self.runs.take()].into_iter().flatten() {
            let _ = handle.join();
        }
    }
}

impl Drop for ProjectThreads {
    fn drop(&mut self) {
        self.stop_and_join();
    }
}

fn sleep_unless(stop: &AtomicBool, total: Duration) {
    let step = Duration::from_millis(200);
    let mut slept = Duration::ZERO;
    while slept < total && !stop.load(Ordering::Acquire) {
        std::thread::sleep(step);
        slept += step;
    }
}

fn has_projects() -> bool {
    crate::project::ProjectStore::open_default()
        .load()
        .is_ok_and(|load| !load.projects.is_empty())
}

fn tick_loop(stop: &AtomicBool, queue: &Mutex<Vec<QueuedRequests>>) {
    let mut pass: u32 = 0;
    let mut last_notes: Vec<String> = Vec::new();
    while !stop.load(Ordering::Acquire) {
        if has_projects() {
            match Env::load() {
                Ok(env) => {
                    let paused = super::state::paused().unwrap_or(false);
                    let outcome = crate::project::tick::background_tick(
                        &env,
                        pass.is_multiple_of(SLOW_EVERY),
                        paused,
                    );
                    if outcome.notes != last_notes {
                        for note in &outcome.notes {
                            log(&format!("project: {note}"));
                        }
                        last_notes = outcome.notes;
                    }
                    let mut waiting = queue.lock().unwrap_or_else(|e| e.into_inner());
                    for item in outcome.queued {
                        waiting.retain(|queued| {
                            !(queued.project_id == item.project_id
                                && queued.device_id == item.device_id)
                        });
                        waiting.push(item);
                    }
                }
                Err(error) if pass.is_multiple_of(SLOW_EVERY) => {
                    log(&format!("project tick: {error}"))
                }
                Err(_) => {}
            }
        }
        pass = pass.wrapping_add(1);
        sleep_unless(stop, TICK);
    }
}

fn run_loop(stop: &AtomicBool, queue: &Mutex<Vec<QueuedRequests>>) {
    run_queue(
        stop,
        queue,
        &CANCEL_RUN,
        &PERMITTED,
        &RUNS_ACTIVE,
        |item, paused| execute(item, paused, &CANCEL_RUN),
    );
}

/// The run thread's loop with its flags and its executor (tests pass
/// their own): each queued request starts through `begin_run` and runs
/// with `run(item, paused)` while `active` is set.
fn run_queue(
    stop: &AtomicBool,
    queue: &Mutex<Vec<QueuedRequests>>,
    cancel: &AtomicBool,
    permitted: &AtomicBool,
    active: &AtomicBool,
    mut run: impl FnMut(&QueuedRequests, bool) -> Result<(), String>,
) {
    while !stop.load(Ordering::Acquire) {
        let next = {
            let mut waiting = queue.lock().unwrap_or_else(|e| e.into_inner());
            (!waiting.is_empty()).then(|| waiting.remove(0))
        };
        let Some(item) = next else {
            sleep_unless(stop, Duration::from_secs(1));
            continue;
        };
        let Some(allowed) = begin_run(stop, cancel, permitted) else {
            break;
        };
        active.store(true, Ordering::Release);
        let result = run(&item, !allowed);
        active.store(false, Ordering::Release);
        if let Err(error) = result {
            log(&format!("project request of {}: {error}", item.device_id));
        }
    }
}

/// Clears `cancel` for the next request and reads `permitted`; `None` when
/// the service stops (R2-B-03). `stop` and `permitted` are read after the
/// reset, all `SeqCst` like their writers (`stop_and_join` sets `stop`
/// before `cancel`, `set_permitted(false)` `permitted` before `cancel`): a
/// writer that came before the reset is seen here, one that came after it
/// leaves `cancel` set, so neither signal is lost.
fn begin_run(stop: &AtomicBool, cancel: &AtomicBool, permitted: &AtomicBool) -> Option<bool> {
    cancel.store(false, Ordering::SeqCst);
    if stop.load(Ordering::SeqCst) {
        cancel.store(true, Ordering::SeqCst);
        return None;
    }
    Some(permitted.load(Ordering::SeqCst))
}

fn execute(item: &QueuedRequests, paused: bool, cancel: &Arc<AtomicBool>) -> Result<(), String> {
    execute_in(&Env::load()?, item, paused, cancel)
}

/// [`execute`] with an explicit project context (tests).
fn execute_in(
    env: &Env,
    item: &QueuedRequests,
    paused: bool,
    cancel: &Arc<AtomicBool>,
) -> Result<(), String> {
    execute_checked(
        env,
        item,
        paused,
        cancel,
        crate::daemon::StorageRunGuard::access_missing,
    )
}

/// [`execute_in`] with the check whether a shared-storage registration
/// lacks the access (tests stand in for Android's missing access).
fn execute_checked(
    env: &Env,
    item: &QueuedRequests,
    paused: bool,
    cancel: &Arc<AtomicBool>,
    access_missing: impl Fn(&crate::daemon::StorageRunGuard) -> bool,
) -> Result<(), String> {
    let record = env.store.read_record(&item.project_id)?;
    // Android: revoking „Zugriff auf alle Dateien“ cancels the request;
    // without the access it stays open and runs once the access is back.
    // The member learns why: its request is answered `waiting` with the
    // reason, like with a paused service (Tor 2 R22-N-04).
    let storage = crate::project::jobs::storage_guards(&record, cancel)?;
    if storage.iter().any(access_missing) {
        return crate::project::tick::answer_waiting(
            env,
            &record,
            item,
            crate::project::jobs::STORAGE_MISSING,
        );
    }
    let cancel: &AtomicBool = cancel;
    let result = super::job_project::with_project_lock(
        &record.id,
        crate::project::requests::RUN_WAIT,
        cancel,
        |guard| {
            crate::project::requests::execute(
                env,
                &record,
                &item.device_id,
                &item.requests,
                paused,
                Runner::Daemon,
                guard,
                cancel,
            )
        },
    );
    result.and_then(|executed| executed.map(|_| ()))
}

#[cfg(test)]
#[path = "project_tick_tests.rs"]
mod tests;
