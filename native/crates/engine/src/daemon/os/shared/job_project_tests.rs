//! Tests of the service's project runs (`job_project.rs`).
use super::*;

use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::bisync::PairSide;
use crate::project::{test_keys, Member, ProjectShared, ProjectStore, Role, SharedMember};
use crate::syncjobs::{load_job_state, RUN_MARK_STALE_SECS};

/// Removes the job state and job log a test wrote, also when it fails.
pub(crate) struct Cleanup(pub(crate) String);

impl Drop for Cleanup {
    fn drop(&mut self) {
        let _ = crate::syncjobs::remove_job_state(&self.0);
        if let Some(path) = crate::bisync::job_log_path(&self.0) {
            let _ = std::fs::remove_file(path);
        }
    }
}

#[test]
fn project_sync_task_quiet_skip_writes_status_without_log_line() {
    // R2-B-05: one status write per transition and no job log line.
    let job = SyncJob::new("Projekt".into(), "/quelle".into(), "/ziel".into());
    let _cleanup = Cleanup(job.id.clone());
    let stored_note = |id: &str| {
        crate::syncjobs::load_job_state(id)
            .unwrap()
            .last_result
            .map(|result| result.note)
    };
    note_once(
        &job,
        1_000,
        RunCause::Change,
        Some("eingefroren: Prüfmarke"),
    );
    // What a cancelled attempt records (`apply_attempt`), without a run mark.
    let state = crate::syncjobs::load_job_state(&job.id).unwrap();
    assert_eq!(state.last_attempt, Some(1_000));
    assert_eq!(state.last_runner, Some(Runner::Daemon));
    assert_eq!(state.last_cause, Some(RunCause::Change));
    assert!(state.running.is_none());
    assert_eq!(state.consecutive_failures, 0);
    assert_eq!(
        stored_note(&job.id).as_deref(),
        Some("eingefroren: Prüfmarke")
    );
    note_once(
        &job,
        2_000,
        RunCause::Change,
        Some("eingefroren: Prüfmarke"),
    );
    assert_eq!(
        crate::syncjobs::load_job_state(&job.id)
            .unwrap()
            .last_attempt,
        Some(1_000),
        "the same status is not written again"
    );
    note_once(
        &job,
        3_000,
        RunCause::Change,
        Some("eingefroren: andere Marke"),
    );
    assert_eq!(
        stored_note(&job.id).as_deref(),
        Some("eingefroren: andere Marke")
    );
    note_once(&job, 4_000, RunCause::Change, None);
    let log = crate::bisync::read_job_log(&job.id, Some(0)).unwrap();
    assert!(
        !log.text.contains("Ergebnis"),
        "quiet skip wrote a job log line: {}",
        log.text
    );
}

/// A hub project with one member folder on this machine, for runs of its
/// managed setup (a reduced copy of `project::os::test_pair`, which the
/// service's tests cannot reach). The member's device ID is unique: the
/// service remembers unreadable members by device ID (`pair_gate`).
pub(crate) struct HubPair {
    pub(crate) hub: Env,
    pub(crate) record: ProjectRecord,
    pub(crate) member_id: String,
    pub(crate) hub_root: PathBuf,
    pub(crate) member_root: PathBuf,
    /// The managed setup of the work folder `src`.
    pub(crate) job: SyncJob,
}

pub(crate) fn hub_pair(dir: &Path) -> HubPair {
    let mut bytes = [0u8; 16];
    getrandom::getrandom(&mut bytes).unwrap();
    let id: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    let member_id = format!("dev-x-{}", &id[..12]);
    let hub_root = dir.join("hub");
    let member_root = dir.join("member");
    for root in [&hub_root, &member_root] {
        std::fs::create_dir_all(root.join("src")).unwrap();
    }
    let mut shared = ProjectShared::new(id.clone(), "Demo".into(), "dev-hub".into(), "PC".into());
    shared.work_folders = vec!["src".into()];
    shared.members = vec![SharedMember {
        device_id: member_id.clone(),
        label: "Laptop".into(),
        export: String::new(),
        path: member_root.to_string_lossy().into_owned(),
    }];
    let record = ProjectRecord {
        id,
        name: "Demo".into(),
        root: hub_root.to_string_lossy().into_owned(),
        role: Role::Hub,
        hub_device_id: "dev-hub".into(),
        members: vec![Member {
            device_id: member_id.clone(),
            label: "Laptop".into(),
            location: member_root.to_string_lossy().into_owned(),
        }],
        shared: Some(shared),
        protection: Default::default(),
    };
    let (hub_keys, _, _) = test_keys();
    let hub = Env::new(
        ProjectStore::at(dir.join("hub-projects")),
        Arc::new(hub_keys),
        Vec::new(),
        "PC",
    );
    hub.store.save(&record).unwrap();
    let job = crate::project::jobs::wanted(&record, crate::masks::host_setting_tails())
        .unwrap()
        .remove(0)
        .job;
    HubPair {
        hub,
        record,
        member_id,
        hub_root,
        member_root,
        job,
    }
}

/// The service's background run of `pair`'s setup (`run_from_daemon`)
/// with the pair's project context; also returns the run's context.
fn background_run(
    pair: &HubPair,
    started: i64,
    cause: RunCause,
) -> (AttemptOutcome, Option<ProjectRunContext>) {
    let cancel = AtomicBool::new(false);
    let mut seen = None;
    let progress = Arc::new(AtomicI64::new(started));
    let outcome = run_from_daemon_with(
        &pair.job,
        started,
        cause,
        &cancel,
        progress,
        |context, cancel, progress| {
            seen = Some(context.clone());
            run_project_job_in(&pair.hub, &pair.job, context, cancel, progress, None)
        },
    );
    (outcome, seen)
}

#[test]
fn project_sync_task_background_run_takes_the_supervisor_start_and_marks_own_writes() {
    let dir = tempfile::tempdir().unwrap();
    let mut pair = hub_pair(dir.path());
    // The watcher knows a write as the run's own only by the content hash of
    // the written file (`own_writes::matches`). With „Größe und Zeit“ the
    // engine forms none between two local folders or between a local folder
    // and a Share peer (`bisync::snapshot_hash::hash_mode`), for every setup
    // alike; the watcher then starts one follow-up run (A-54). With content
    // comparison the run forms the hash.
    pair.job.compare = crate::bisync::CompareMode::Checksum;
    let _cleanup = Cleanup(pair.job.id.clone());
    let hub_file = pair.hub_root.join("src").join("neu.txt");
    std::fs::write(
        pair.member_root.join("src").join("neu.txt"),
        b"vom Mitglied",
    )
    .unwrap();
    // The supervisor's `started` (`job_supervisor.rs` `start_next`), which
    // `run_for` hands to `run_from_daemon`.
    let started = now_secs();
    let (outcome, context) = background_run(&pair, started, RunCause::Change);
    // M4-36: the managed setup still runs in the background.
    assert_eq!(outcome, AttemptOutcome::Success);
    assert_eq!(std::fs::read(&hub_file).unwrap(), b"vom Mitglied");
    // M4-82: the run takes the supervisor's `started`, and the supervisor
    // renews its mark (`Heartbeat::Supervisor`, no wait for the lock).
    let context = context.expect("the background run started a project run");
    assert_eq!(context.runner, Runner::Daemon);
    assert_eq!(context.started, started);
    assert_eq!(context.heartbeat, Heartbeat::Supervisor);
    assert_eq!(context.lock_wait, Duration::ZERO);
    let state = load_job_state(&pair.job.id).unwrap();
    assert_eq!(state.last_attempt, Some(started));
    assert_eq!(state.last_runner, Some(Runner::Daemon));
    assert!(state.running.is_none(), "the run mark stayed after the run");
    // M4-83: the real-time watcher (`realtime.rs`, `own_only`) sees the
    // copied file as the run's own write and starts no follow-up run.
    let stop = AtomicBool::new(false);
    let own_write = || {
        crate::daemon::own_writes::matches(
            &pair.job.id,
            PairSide::A,
            "neu.txt",
            &pair.job.source,
            state.last_attempt,
            &stop,
        )
    };
    assert!(
        own_write(),
        "the run's own write would start a follow-up run"
    );
    // A later change by the user is no own write: it starts a run.
    std::fs::write(&hub_file, b"vom Nutzer geaendert").unwrap();
    assert!(!own_write());
}

#[test]
fn project_sync_task_verify_run_of_a_project_setup_records_last_verify() {
    let dir = tempfile::tempdir().unwrap();
    let pair = hub_pair(dir.path());
    let _cleanup = Cleanup(pair.job.id.clone());
    std::fs::write(
        pair.member_root.join("src").join("neu.txt"),
        b"vom Mitglied",
    )
    .unwrap();
    // A run for a change is no verification.
    let (outcome, _) = background_run(&pair, now_secs(), RunCause::Change);
    assert_eq!(outcome, AttemptOutcome::Success);
    assert_eq!(load_job_state(&pair.job.id).unwrap().last_verify, None);
    // M4-59: a verification run of the service writes `last_verify` and
    // the host cursor read before the run.
    let started = now_secs();
    let (outcome, _) = background_run(&pair, started, RunCause::Verify);
    assert_eq!(outcome, AttemptOutcome::Success);
    let state = load_job_state(&pair.job.id).unwrap();
    assert!(
        state.last_verify.is_some_and(|at| at >= started),
        "last_verify: {:?}",
        state.last_verify
    );
    assert_eq!(
        state.verify_cursor,
        crate::daemon::job_triggers::host_cursor(&pair.job)
    );
    assert_eq!(state.last_cause, Some(RunCause::Verify));
}

#[test]
fn project_sync_task_background_run_beside_a_run_thread_run_is_busy() {
    // M4-25: the run thread runs the setup under the project lock with its
    // run mark (`requests::run_pairs`: `Runner::Daemon`, `RunCause::Manual`);
    // a background run of the same setup answers „besetzt“.
    let dir = tempfile::tempdir().unwrap();
    let pair = hub_pair(dir.path());
    let _cleanup = Cleanup(pair.job.id.clone());
    std::fs::write(
        pair.member_root.join("src").join("neu.txt"),
        b"vom Mitglied",
    )
    .unwrap();
    let cancel = AtomicBool::new(false);
    let wait = crate::project::requests::RUN_WAIT;
    let (mark, outcome, report) = with_project_lock(&pair.record.id, wait, &cancel, |_guard| {
        let begun = now_secs() - 5;
        let state = crate::daemon::job::admit(&pair.job, Runner::Daemon, RunCause::Manual, begun)
            .unwrap()
            .expect("the run thread's run is admitted");
        let mut report = None;
        let started = now_secs();
        let progress = Arc::new(AtomicI64::new(started));
        let outcome = run_from_daemon_with(
            &pair.job,
            started,
            RunCause::Change,
            &cancel,
            progress,
            |context, cancel, progress| {
                let run = run_project_job_in(&pair.hub, &pair.job, context, cancel, progress, None);
                report = Some(run.clone());
                run
            },
        );
        (
            state.running.expect("the run thread's run mark"),
            outcome,
            report,
        )
    })
    .unwrap();
    let report = report.expect("the background run started a project run");
    assert_eq!(report.kind, RunKind::Busy);
    assert_eq!(report.text, "Projekt Demo wird gerade abgeglichen");
    assert_eq!(outcome, AttemptOutcome::Cancelled);
    // The run thread's mark is unchanged and nothing was recorded.
    let state = load_job_state(&pair.job.id).unwrap();
    assert_eq!(state.running.as_ref(), Some(&mark));
    assert_eq!(state.last_attempt, Some(mark.started));
    assert_eq!(state.last_cause, Some(RunCause::Manual));
    assert!(state.last_result.is_none());
    assert!(!pair.hub_root.join("src").join("neu.txt").exists());
}

#[test]
fn project_sync_task_project_lock_error_other_than_held_fails_with_its_text() {
    let job = SyncJob::new("Projekt".into(), "/quelle".into(), "/ziel".into());
    let refused = |kind: io::ErrorKind, text: &str| {
        let report = lock_refused(&job, "Demo", &io::Error::new(kind, text.to_owned()));
        (report.kind, report.text)
    };
    // A lock another run holds is busy (M4-25).
    assert_eq!(
        refused(io::ErrorKind::WouldBlock, "belegt"),
        (
            RunKind::Busy,
            "Projekt Demo wird gerade abgeglichen".to_owned()
        )
    );
    // A cancelled wait fails.
    assert_eq!(
        refused(io::ErrorKind::Interrupted, "Warten abgebrochen"),
        (RunKind::Failed, "abgebrochen".to_owned())
    );
    // Tor 2 R42-B-03: a lock file that cannot be opened is no busy lock; the
    // run fails and keeps the error's text.
    for kind in [io::ErrorKind::PermissionDenied, io::ErrorKind::Other] {
        assert_eq!(
            refused(kind, "Zugriff verweigert"),
            (
                RunKind::Failed,
                "Projektsperre: Zugriff verweigert".to_owned()
            ),
            "{kind:?}"
        );
    }
}

#[test]
fn project_sync_task_own_active_order_starts_no_project_run() {
    // M4-68 (C4): while the hub's own order is `Active`, `run_project_job`
    // starts no run, whichever runner asks.
    let dir = tempfile::tempdir().unwrap();
    let pair = hub_pair(dir.path());
    let _cleanup = Cleanup(pair.job.id.clone());
    std::fs::write(
        pair.member_root.join("src").join("neu.txt"),
        b"vom Mitglied",
    )
    .unwrap();
    pair.hub
        .store
        .update_work(&pair.record.id, |work| {
            work.state = WorkState::Active {
                seq: 1,
                goal: "Prüfziel".into(),
                reason: "Test".into(),
                since_ms: crate::project::now_ms(),
            };
            Ok(())
        })
        .unwrap();
    let cancel = AtomicBool::new(false);
    for (runner, heartbeat) in [
        (Runner::Daemon, Heartbeat::Supervisor),
        (Runner::Desktop, Heartbeat::Own),
    ] {
        let context = ProjectRunContext {
            runner,
            cause: RunCause::Manual,
            started: now_secs(),
            heartbeat,
            confirmed: None,
            lock_wait: Duration::ZERO,
        };
        let progress = Arc::new(AtomicI64::new(0));
        let report = run_project_job_in(&pair.hub, &pair.job, context, &cancel, progress, None);
        assert_eq!(report.kind, RunKind::Frozen, "{runner:?}");
        assert_eq!(
            report.text,
            "eingefroren: eigener Auftrag läuft (Ziel Prüfziel)"
        );
        assert!(report.outcome.is_none(), "{runner:?} attempted a sync");
    }
    // No run mark, no attempt, and the member's file is not on the hub.
    let state = load_job_state(&pair.job.id).unwrap();
    assert!(state.running.is_none());
    assert_eq!(state.last_attempt, None);
    assert!(!pair.hub_root.join("src").join("neu.txt").exists());
}

#[test]
fn project_sync_task_run_thread_run_older_than_180_s_still_runs() {
    // M4-81: the run thread's runs renew their own mark (`requests.rs`
    // `run_pairs`: `Heartbeat::Own`). A run started 200 s ago (constructed
    // start time) still counts as running.
    let job = SyncJob::new("Projektlauf".into(), "/quelle".into(), "/ziel".into());
    let _cleanup = Cleanup(job.id.clone());
    let started = now_secs() - 200;
    let admitted = crate::daemon::job::admit(&job, Runner::Daemon, RunCause::Manual, started);
    assert!(admitted.unwrap().is_some());
    // Without a renewal the mark counts as not running after 180 s.
    let before = now_secs();
    let state = load_job_state(&job.id).unwrap();
    assert!(state.running_now(before).is_none());
    // `Heartbeat::Own` renews `alive` (every 30 s in production, 20 ms here).
    let every = Duration::from_millis(20);
    let alive = OwnHeartbeat::start_every(&job.id, Runner::Daemon, started, every);
    let deadline = Instant::now() + Duration::from_secs(1);
    while !load_job_state(&job.id)
        .unwrap()
        .running
        .is_some_and(|mark| mark.alive >= before)
    {
        assert!(Instant::now() < deadline, "the run mark was not renewed");
        std::thread::sleep(Duration::from_millis(10));
    }
    drop(alive);
    let now = now_secs();
    let state = load_job_state(&job.id).unwrap();
    let mark = state
        .running_now(now)
        .expect("the run still counts as running");
    assert_eq!((mark.runner, mark.started), (Runner::Daemon, started));
    assert!(now - mark.started > RUN_MARK_STALE_SECS);
    // So another runner still finds the setup running.
    let desktop = crate::daemon::job::admit(&job, Runner::Desktop, RunCause::Manual, now);
    assert!(desktop.unwrap().is_none());
}
