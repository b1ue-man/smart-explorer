//! `Lease::acquire` of the Android `sync.run` (Tor 1 B7-05, Tor 2 R4-B-01
//! Nr. 2 and 3): the lease of a project setup's run keeps the storage
//! registration with its checks and the wake hold, but writes no run mark,
//! so the one mark of the run is the one `run_project_job` writes
//! (`Runner::Android`, `Heartbeat::Own`); every other lease writes the
//! Android run mark as before and refuses a second lease while it lives.
//! The job states lie in this device's app data; `Cleanup` removes them.
//! On Linux `register_storage_run` registers nothing (no shared storage), so
//! the access check gets the registration's answer through `Lease::admit`;
//! that the lease holds the registration is not observable there.
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::time::Duration;

use serde_json::{json, Value};

use super::Lease;
use crate::mobile::{HostSettings, Runtime, TaskCtx};
use crate::syncjobs::{RunCause, RunMark, Runner, SyncJob};

/// 32 hex digits; no project of this ID exists on the device.
const PROJECT: &str = "0123456789abcdef0123456789abcdef";

/// Removes the state a test wrote for its job, also after a failed
/// assertion.
struct Cleanup(String);

impl Drop for Cleanup {
    fn drop(&mut self) {
        let _ = crate::syncjobs::remove_job_state(&self.0);
    }
}

struct Fixture {
    rt: Runtime,
    dir: tempfile::TempDir,
}

/// A detached runtime and the folders `a` and `b` below a temporary folder.
fn fixture() -> Fixture {
    let dir = tempfile::tempdir().expect("fixture dir");
    for name in ["files", "cache", "a", "b"] {
        std::fs::create_dir_all(dir.path().join(name)).expect("fixture dir");
    }
    let config = json!({
        "filesDir": dir.path().join("files"),
        "cacheDir": dir.path().join("cache"),
        "startDaemon": false,
    });
    let rt = Runtime::detached(HostSettings::parse(&config.to_string()).expect("settings"));
    Fixture { rt, dir }
}

impl Fixture {
    /// A setup between `a` and `b`; `project` makes it a managed one.
    fn job(&self, project: Option<&str>) -> (SyncJob, Cleanup) {
        let side = |name: &str| self.dir.path().join(name).to_string_lossy().into_owned();
        let mut job = SyncJob::new("Lease".into(), side("a"), side("b"));
        job.project = project.map(str::to_owned);
        let cleanup = Cleanup(job.id.clone());
        (job, cleanup)
    }

    /// Runs `check` in a task (the only way to a `TaskCtx`) and returns what
    /// it found; the assertions stay on the test thread.
    fn in_task<T: Send + 'static>(&self, check: impl FnOnce(&TaskCtx) -> T + Send + 'static) -> T {
        let (found, answer) = mpsc::channel();
        self.rt.spawn_task("sync", "Lease".into(), move |ctx| {
            let _ = found.send(check(ctx));
            Ok(Value::Null)
        });
        answer
            .recv_timeout(Duration::from_secs(60))
            .expect("the task answers")
    }
}

/// The stored run mark of `job`.
fn running(job: &SyncJob) -> Option<RunMark> {
    crate::syncjobs::load_job_state(&job.id)
        .expect("job state")
        .running
}

/// Writes a live run mark of `runner` on `job` and returns it.
fn seed(job: &SyncJob, runner: Runner) -> RunMark {
    let now = super::super::super::args::now_secs();
    let mark = RunMark {
        runner,
        cause: RunCause::Manual,
        started: now,
        alive: now,
        stalled_since: None,
    };
    let stored = mark.clone();
    crate::syncjobs::update_job_state(&job.id, |state| state.running = Some(stored))
        .expect("seed run mark");
    mark
}

/// Live `SyncRun` holds of this process (parallel tests may add theirs).
fn sync_run_holds() -> usize {
    crate::keep_awake::status()
        .holds
        .iter()
        .find(|(reason, _)| *reason == crate::keep_awake::Reason::SyncRun)
        .map_or(0, |(_, count)| *count)
}

#[test]
fn project_sync_task_android_project_run_lease_holds_without_run_mark() {
    let fx = fixture();
    // The branch of a project run comes after the storage registration and
    // its checks: a cancelled task (the registration cancels it on Android
    // without „Zugriff auf alle Dateien“) gets no lease and writes nothing.
    let (job, _cancelled) = fx.job(Some(PROJECT));
    let refused = fx.in_task(move |ctx| {
        ctx.cancel_flag().store(true, Ordering::Release);
        let kind = Lease::acquire(&job, ctx, true)
            .err()
            .map(|error| error.kind);
        (kind, running(&job))
    });
    assert_eq!(refused, (Some("canceled"), None));
    // A missing file access refuses before the branch as well and names the
    // cause, also when the registration cancelled the task, as it does on
    // Android (Tor 2 R42-N-02 Nr. 2). Linux registers no shared storage, so
    // the test gives the registration's answer to `admit`.
    for cancelled in [false, true] {
        let (job, _denied) = fx.job(Some(PROJECT));
        let denied = fx.in_task(move |ctx| {
            let cancel = ctx.cancel_flag();
            cancel.store(cancelled, Ordering::Release);
            let storage = crate::daemon::register_storage_run(&job.source, &job.target, &cancel);
            let kind = Lease::admit(&job, ctx, true, storage, true)
                .err()
                .map(|error| error.kind);
            (kind, running(&job))
        });
        assert_eq!(denied, (Some("permission"), None), "cancelled {cancelled}");
    }
    // No run mark of its own, and a live foreign one stays untouched: the
    // project lock of the run decides, `run_project_job` writes the mark.
    for foreign in [None, Some(Runner::Desktop)] {
        let (job, _cleanup) = fx.job(Some(PROJECT));
        let seeded = foreign.map(|runner| seed(&job, runner));
        let (during, awake, holds, after) = fx.in_task(move |ctx| {
            let lease = Lease::acquire(&job, ctx, true).expect("lease of a project run");
            let found = (running(&job), lease.holds_awake(), sync_run_holds());
            drop(lease);
            (found.0, found.1, found.2, running(&job))
        });
        assert_eq!(during, seeded, "{foreign:?}: the lease writes no run mark");
        assert!(awake, "{foreign:?}: the lease keeps the device awake");
        assert!(
            holds >= 1,
            "{foreign:?}: the wake hold lives with the lease"
        );
        assert_eq!(after, seeded, "{foreign:?}: its end removes no mark");
    }
}

#[test]
fn project_sync_task_android_other_leases_write_the_android_run_mark() {
    // A conflict check, resolution or merge of a project setup, and every
    // lease of an ordinary setup.
    for (project, run) in [(Some(PROJECT), false), (None, true), (None, false)] {
        let fx = fixture();
        let (job, _cleanup) = fx.job(project);
        let (mark, awake, second, after) = fx.in_task(move |ctx| {
            let lease = Lease::acquire(&job, ctx, run).expect("lease");
            let mark = running(&job);
            let awake = lease.holds_awake();
            let second = Lease::acquire(&job, ctx, run).err().map(|error| error.kind);
            drop(lease);
            (mark, awake, second, running(&job))
        });
        let case = format!("project {project:?}, run {run}");
        let mark = mark.unwrap_or_else(|| panic!("{case}: no run mark"));
        assert_eq!(mark.runner, Runner::Android, "{case}");
        assert_eq!(mark.cause, RunCause::Manual, "{case}");
        assert!(awake, "{case}: the lease keeps the device awake");
        assert_eq!(
            second,
            Some("busy"),
            "{case}: a live mark refuses a second lease"
        );
        assert_eq!(after, None, "{case}: the end of the lease removes its mark");
    }
}

#[test]
fn project_sync_task_android_project_run_context_is_its_own_android_mark() {
    use crate::daemon::Heartbeat;
    // R4-B-01 Nr. 3: the one run mark of an Android project run is the one
    // `run_project_job` writes, as `Android` with its own heartbeat.
    let mut state = crate::syncjobs::JobState::default();
    let plain = super::project::context(&state, 42);
    assert_eq!(plain.runner, Runner::Android);
    assert_eq!(plain.heartbeat, Heartbeat::Own);
    assert_eq!(plain.cause, RunCause::Manual);
    assert_eq!(plain.started, 42);
    assert_eq!(plain.lock_wait, Duration::ZERO);
    assert!(plain.confirmed.is_none());
    // A safety stop confirmed through `sync.confirmBlock` makes the run
    // `Confirmed`; the attempt consumes it.
    state.blocked = Some(crate::syncjobs::Blocked {
        confirmed: true,
        ..Default::default()
    });
    assert_eq!(
        super::project::context(&state, 42).cause,
        RunCause::Confirmed
    );
}
