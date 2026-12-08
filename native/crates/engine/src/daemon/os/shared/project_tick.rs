//! The two project threads of the service (plan C9): `se-project-tick`
//! runs `project::tick::background_tick` every 5 s (the 60 s steps every
//! twelfth pass) and never waits for a sync; `se-project-runs` executes
//! the members' queued requests one after another under the project lock
//! (600 s), so heartbeat and state reads never wait behind a sync.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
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
/// The cancel flag of the request the run thread executes.
static CANCEL_RUN: AtomicBool = AtomicBool::new(false);

/// A run of the run thread is going on (auto-update idle check, B4-11).
pub fn runs_active() -> bool {
    RUNS_ACTIVE.load(Ordering::Acquire)
}

/// The run loop's flag „Projektläufe erlaubt“ (`sync_enabled &&
/// permit_mutation`); clearing it cancels a running request.
pub fn set_permitted(permitted: bool) {
    PERMITTED.store(permitted, Ordering::Release);
    if !permitted {
        CANCEL_RUN.store(true, Ordering::Release);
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
        let stop = Arc::new(AtomicBool::new(false));
        let queue: Arc<Mutex<Vec<QueuedRequests>>> = Arc::new(Mutex::new(Vec::new()));
        let tick = {
            let (stop, queue) = (stop.clone(), queue.clone());
            std::thread::Builder::new()
                .name("se-project-tick".into())
                .spawn(move || tick_loop(&stop, &queue))
                .map_err(|error| log(&format!("project tick not started: {error}")))
                .ok()
        };
        let runs = {
            let (stop, queue) = (stop.clone(), queue.clone());
            std::thread::Builder::new()
                .name("se-project-runs".into())
                .spawn(move || run_loop(&stop, &queue))
                .map_err(|error| log(&format!("project runs not started: {error}")))
                .ok()
        };
        Self { stop, tick, runs }
    }

    /// Cancels a running request and joins both threads (`stop_daemon`).
    pub fn stop_and_join(&mut self) {
        self.stop.store(true, Ordering::Release);
        CANCEL_RUN.store(true, Ordering::Release);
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
                    let outcome =
                        crate::project::tick::background_tick(&env, pass % SLOW_EVERY == 0, paused);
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
                Err(error) if pass % SLOW_EVERY == 0 => log(&format!("project tick: {error}")),
                Err(_) => {}
            }
        }
        pass = pass.wrapping_add(1);
        sleep_unless(stop, TICK);
    }
}

fn run_loop(stop: &AtomicBool, queue: &Mutex<Vec<QueuedRequests>>) {
    while !stop.load(Ordering::Acquire) {
        let next = {
            let mut waiting = queue.lock().unwrap_or_else(|e| e.into_inner());
            (!waiting.is_empty()).then(|| waiting.remove(0))
        };
        let Some(item) = next else {
            sleep_unless(stop, Duration::from_secs(1));
            continue;
        };
        let permitted = PERMITTED.load(Ordering::Acquire);
        if stop.load(Ordering::Acquire) {
            break;
        }
        CANCEL_RUN.store(false, Ordering::Release);
        RUNS_ACTIVE.store(true, Ordering::Release);
        let result = execute(&item, !permitted, &CANCEL_RUN);
        RUNS_ACTIVE.store(false, Ordering::Release);
        if let Err(error) = result {
            log(&format!("project request of {}: {error}", item.device_id));
        }
    }
}

fn execute(item: &QueuedRequests, paused: bool, cancel: &AtomicBool) -> Result<(), String> {
    let env = Env::load()?;
    let record = env.store.read_record(&item.project_id)?;
    let result = super::job_project::with_project_lock(
        &record.id,
        crate::project::requests::RUN_WAIT,
        cancel,
        |guard| {
            crate::project::requests::execute(
                &env,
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
