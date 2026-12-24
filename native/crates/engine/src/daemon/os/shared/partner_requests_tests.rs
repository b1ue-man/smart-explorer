use super::*;
use crate::daemon::{due, local_triggers::LocalTriggers, partner_schedule};
use crate::partner::{
    self, DeviceRef, OtherSide, PartnerAction, PartnerAnnouncement, PartnerStatus, PartnerStore,
    Relation, Rights, Side, Update,
};
use crate::syncjobs::{self, JobState, PendingTrigger};

const OPEN: Gates<'static> = Gates {
    sync_enabled: true,
    controls: SchedulingControls {
        permit_mutation: true,
        defer_scheduling: false,
        tick_secs: 2,
    },
    device: "Test-PC",
};

fn job(trigger: Trigger) -> SyncJob {
    let mut job = SyncJob::new("Projekt".into(), "/test/quelle".into(), "/test/ziel".into());
    job.id = format!("partner_{}", crate::daemon::schedule::new_generation().unwrap());
    job.trigger = trigger;
    job
}

fn write_remote(dir: &Path, job: &SyncJob, cause: RunCauseWire) {
    run_requests::write(
        dir,
        &RunRequest {
            job_id: job.id.clone(),
            action: RunAction::Run,
            cause,
            from: "peer".into(),
            binding: "test".into(),
            request_id: "8a078cfbc7c3b179".into(),
            at_ms: 10,
        },
    )
    .unwrap();
}

#[test]
fn partner_task_held_duplicate_does_not_run() {
    let held = job(Trigger::RealTime);
    let ok = job(Trigger::OnStartup);
    let jobs = [held, ok];
    let held_message = "Ruht: dasselbe Ordnerpaar führt Test-Notebook („Projekt“)";
    let hold = |job: &SyncJob| (job.id == jobs[0].id).then(|| held_message.to_string());

    // This same slice feeds both the watch refresh and scheduled dispatch.
    let (runnable, cancelled) = partner_schedule::runnable_jobs(&jobs, hold);
    assert_eq!(runnable.len(), 1);
    assert_eq!(runnable[0].id, jobs[1].id);
    assert_eq!(cancelled, HashSet::from([jobs[0].id.clone()]));
    assert_eq!(
        operation(&jobs[0], RunAction::Run, RunCauseWire::Manual, OPEN, || hold(&jobs[0])),
        Err(held_message.into())
    );
}

#[test]
fn partner_task_run_request_enqueues_manual() {
    let dir = tempfile::tempdir().unwrap();
    let mut job = job(Trigger::OnStartup);
    request_local_at(dir.path(), &job, RunAction::Run, true, || Ok(())).unwrap();
    let mut processed = 0;
    process(dir.path(), |request| {
        processed += 1;
        assert_eq!(request.from, RUN_LOCAL);
        assert_eq!(request.job_id, job.id);
        assert_eq!(
            operation(&job, request.action, request.cause, OPEN, || None),
            Ok(Operation::EnqueueManual)
        );
        Ok("Lauf angefordert".into())
    });
    assert_eq!(processed, 1);
    assert!(run_requests::take_all(dir.path()).is_empty());
    assert_eq!(
        operation(&job, RunAction::Run, RunCauseWire::Startup, OPEN, || None),
        Ok(Operation::Persist(PendingKind::Startup))
    );
    assert!(operation(&job, RunAction::Run, RunCauseWire::Connect, OPEN, || None).is_err());
    job.trigger = Trigger::OnConnect;
    assert_eq!(
        operation(&job, RunAction::Run, RunCauseWire::Connect, OPEN, || None),
        Ok(Operation::Persist(PendingKind::Connect))
    );
    job.enabled = false;
    assert!(
        operation(&job, RunAction::Run, RunCauseWire::Manual, OPEN, || None)
            .unwrap_err()
            .contains("pausiert – zuerst fortsetzen")
    );
    assert!(operation(&job, RunAction::Run, RunCauseWire::Connect, OPEN, || None).is_err());
    assert_eq!(
        operation(&job, RunAction::Cancel, RunCauseWire::Manual, OPEN, || None),
        Ok(Operation::Cancel)
    );
    let mut supervisor = JobSupervisor::new();
    assert_eq!(
        dispatch(&mut supervisor, &job, Operation::Cancel, 10),
        Err("kein Lauf des Hintergrunddiensts aktiv".into())
    );
}

fn assert_drained_refusal(gates: Gates<'_>, expected: &str) {
    let dir = tempfile::tempdir().unwrap();
    let job = job(Trigger::OnStartup);
    write_remote(dir.path(), &job, RunCauseWire::Startup);
    process(dir.path(), |request| {
        operation(&job, request.action, request.cause, gates, || None)?;
        panic!("request must not reach dispatch");
    });
    let outcome = run_requests::take_outcomes(dir.path()).pop().unwrap();
    assert_eq!(outcome.job_id, job.id);
    assert_eq!(outcome.from, "peer");
    assert!(!outcome.result.ok);
    assert!(outcome.result.message.contains(expected), "{outcome:?}");
    run_requests::ack_outcome(dir.path(), &outcome).unwrap();
    // Turning the setting back on must not start a previous refused request.
    process(dir.path(), |_| panic!("refused request replayed"));
    assert!(run_requests::take_outcomes(dir.path()).is_empty());
}

#[test]
fn partner_task_run_request_when_sync_off() {
    assert_drained_refusal(
        Gates { sync_enabled: false, ..OPEN },
        "Hintergrund-Sync auf Test-PC ausgeschaltet – Lauf nicht gestartet",
    );
}

#[test]
fn partner_task_run_request_android_deferred() {
    assert_drained_refusal(
        Gates {
            controls: SchedulingControls { defer_scheduling: true, ..OPEN.controls },
            ..OPEN
        },
        "periodischen Modus",
    );
}

#[test]
fn partner_task_cli_run_without_service_refused() {
    let dir = tempfile::tempdir().unwrap();
    let job = job(Trigger::Manual);
    let inbox = dir.path().join("run-requests");
    for action in [RunAction::Run, RunAction::Cancel] {
        assert_eq!(
            request_local_at(&inbox, &job, action, false, || panic!("needs a heartbeat")),
            Err("Hintergrunddienst läuft nicht – Lauf nicht angefordert".into())
        );
        assert!(!inbox.exists());
    }
}

fn save_record(store: &PartnerStore, job: &SyncJob, physical: &str) {
    let update = Update {
        coordinator: &DeviceRef { device_id: "peer".into(), label: "Test-PC".into() },
        job_id: &job.id,
        epoch: "0123456789abcdef0123456789abcdef",
        seq: 1,
        announced: Some(PartnerAnnouncement {
            coordinator_label: "Test-PC".into(),
            relation: Relation::Direct,
            own_side: Side::B,
            own_place: "/export/Projekt".into(),
            other: OtherSide::default(),
            settings: syncjobs::persistence_codec::serialize_kv(job),
            has_commands: false,
            status: PartnerStatus { enabled: job.enabled, ..PartnerStatus::default() },
            project: None,
            rights: Rights::Read,
        }),
        own_physical: Some(physical.into()),
        own_digest: None,
        now_ms: 10,
    };
    assert_eq!(store.apply(update), Ok(partner::Applied::Stored));
}

#[test]
fn partner_task_partner_local_triggers_start_run() {
    let dir = tempfile::tempdir().unwrap();
    let store = PartnerStore::at(dir.path().join("partner-setups"));
    let marker = dir.path().join("partner-startup-marker");
    let volume = dir.path().join("disk").to_string_lossy().into_owned();
    let own = dir.path().join("disk/Projekt").to_string_lossy().into_owned();
    let sibling = dir.path().join("disk-other").to_string_lossy().into_owned();
    let drive = |root: &str, label: &str| serde_json::to_string(&(root, label, "serial")).unwrap();
    let start = job(Trigger::OnStartup);
    let held = job(Trigger::OnStartup);
    let mut connect = job(Trigger::OnConnect);
    connect.connect_match = "Wanted*".into();
    save_record(&store, &start, &own);
    save_record(&store, &held, &own);
    save_record(&store, &connect, &own);
    let mut worker = LocalTriggers::default();
    let poll = |worker: &mut LocalTriggers, session: &str, drives, at| {
        worker.poll_at(&store, &marker, Some(session), drives, at, |record| {
            record.job_id == held.id
        })
    };
    let actions = |job: &SyncJob| {
        partner::pending(&store, "peer", &job.id)
            .unwrap()
            .into_iter()
            .map(|cmd| cmd.action)
            .collect::<Vec<_>>()
    };
    poll(&mut worker, "17", Some(HashSet::from([
        drive(&sibling, "Wanted"),
        drive(&volume, "wrong-label"),
    ])), 10);
    assert_eq!(actions(&start), vec![PartnerAction::Run { cause: RunCauseWire::Startup }]);
    assert!(actions(&held).is_empty());
    assert!(actions(&connect).is_empty());
    let drives = HashSet::from([drive(&volume, "Wanted disk")]);
    poll(&mut worker, "17", Some(drives.clone()), 11);
    assert_eq!(actions(&connect), vec![PartnerAction::Run { cause: RunCauseWire::Connect }]);
    poll(&mut worker, "17", None, 12);
    poll(&mut worker, "17", Some(drives.clone()), 13);
    assert_eq!(actions(&start).len(), 1);
    assert_eq!(actions(&connect).len(), 1);
    let mut restarted = LocalTriggers::default();
    poll(&mut restarted, "17", Some(HashSet::new()), 14);
    assert_eq!(actions(&start).len(), 1);
    poll(&mut restarted, "18", Some(HashSet::new()), 15);
    assert_eq!(actions(&start).len(), 2);

    for (job, cause, kind, expected) in [
        (start, RunCauseWire::Startup, PendingKind::Startup, RunCause::Startup),
        (connect, RunCauseWire::Connect, PendingKind::Connect, RunCause::Connect),
    ] {
        assert_eq!(
            operation(&job, RunAction::Run, cause, OPEN, || None),
            Ok(Operation::Persist(kind))
        );
        let state = JobState {
            pending_trigger: Some(PendingTrigger { kind, since: 20, volume: None }),
            ..JobState::default()
        };
        assert_eq!(due::due_now(&job, &state, 20, None), Some(expected));
    }
}

#[test]
fn partner_task_partner_trigger_persisted_during_failures() {
    // Use a unique state key and remove it even if an assertion fails.
    struct StateCleanup(String);
    impl Drop for StateCleanup {
        fn drop(&mut self) {
            let _ = syncjobs::remove_job_state(&self.0);
        }
    }

    let job = job(Trigger::OnStartup);
    let _cleanup = StateCleanup(job.id.clone());
    syncjobs::update_job_state(&job.id, |state| {
        state.consecutive_failures = 1;
        state.retry_at = Some(30);
    })
    .unwrap();
    let inbox = tempfile::tempdir().unwrap();
    write_remote(inbox.path(), &job, RunCauseWire::Startup);
    let mut supervisor = JobSupervisor::new();
    process(inbox.path(), |request| {
        let operation = operation(&job, request.action, request.cause, OPEN, || None)?;
        dispatch(&mut supervisor, &job, operation, 20)
    });
    assert!(run_requests::take_outcomes(inbox.path())[0].result.ok);
    let state = syncjobs::load_job_state(&job.id).unwrap();
    assert_eq!(state.pending_trigger.as_ref().map(|p| p.kind), Some(PendingKind::Startup));
    assert_eq!(due::due_now(&job, &state, 29, None), None);
    assert_eq!(due::due_now(&job, &state, 30, None), Some(RunCause::Retry));
    let state = JobState { consecutive_failures: 0, ..state };
    assert_eq!(due::due_now(&job, &state, 30, None), Some(RunCause::Startup));
}
