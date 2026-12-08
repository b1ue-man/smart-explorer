//! Tests of one project run under the project lock (`job_project_run.rs`).
use super::*;

use crate::daemon::job_project::tests::Cleanup;
use crate::syncjobs::{load_job_state, RunCause};

/// A setup between two folders below `dir`, not stored in the setup list.
fn setup_in(dir: &std::path::Path) -> SyncJob {
    let side = |name: &str| {
        let path = dir.join(name);
        std::fs::create_dir_all(&path).unwrap();
        path.to_string_lossy().into_owned()
    };
    SyncJob::new("Projektlauf".into(), side("quelle"), side("ziel"))
}

#[test]
fn project_sync_task_unstored_result_fails_like_run_for() {
    // A stored result keeps the attempt's outcome.
    assert_eq!(
        recorded_outcome(AttemptOutcome::Success, true),
        AttemptOutcome::Success
    );
    assert_eq!(
        recorded_outcome(AttemptOutcome::Cancelled, true),
        AttemptOutcome::Cancelled
    );
    // R2-B-04: an unstored result fails with the text of `run_for`.
    for outcome in [AttemptOutcome::Success, AttemptOutcome::Cancelled] {
        match recorded_outcome(outcome, false) {
            AttemptOutcome::Failed(JobError { kind, message }) => {
                assert_eq!(kind, FailureKind::Internal);
                assert!(message.starts_with("Ergebnis konnte nicht sicher gespeichert werden"));
            }
            other => panic!("unstored result must fail, got {other:?}"),
        }
    }

    // Tor 2 R22-N-05 (a): recorded as `run_locked` records it, an unstored
    // success of the service marks no own writes; a stored one does, a
    // window's run never does.
    let result = JobResult {
        note: "ok".into(),
        ..Default::default()
    };
    let mut marked = 0;
    let (unstored, stored) = record_attempt(
        AttemptOutcome::Success,
        &result,
        Runner::Daemon,
        |_, _| false,
        || marked += 1,
    );
    assert!(!stored);
    assert!(
        matches!(
            &unstored,
            AttemptOutcome::Failed(JobError {
                kind: FailureKind::Internal,
                ..
            })
        ),
        "{unstored:?}"
    );
    assert_eq!(marked, 0, "an unstored result marked own writes");
    let (kept, stored) = record_attempt(
        AttemptOutcome::Success,
        &result,
        Runner::Daemon,
        |_, _| true,
        || marked += 1,
    );
    assert!(stored && kept == AttemptOutcome::Success);
    assert_eq!(marked, 1);
    record_attempt(
        AttemptOutcome::Success,
        &result,
        Runner::Desktop,
        |_, _| true,
        || marked += 1,
    );
    assert_eq!(marked, 1, "a window's run marked the service's own writes");

    // The run's outcome in the service's verification (`run_from_daemon`):
    // the unstored result writes no `last_verify`, a success does.
    let dir = tempfile::tempdir().unwrap();
    let job = setup_in(dir.path());
    let _cleanup = Cleanup(job.id.clone());
    let verify = |outcome: AttemptOutcome| {
        let cancel = AtomicBool::new(false);
        let progress = Arc::new(AtomicI64::new(0));
        super::super::job_project::run_from_daemon_with(
            &job,
            1_000,
            RunCause::Verify,
            &cancel,
            progress,
            |_, _, _| {
                let mut report = ProjectRunReport::new(&job, RunKind::Ran, "");
                report.outcome = Some(outcome);
                report
            },
        )
    };
    assert_eq!(verify(unstored.clone()), unstored);
    assert_eq!(load_job_state(&job.id).unwrap().last_verify, None);
    assert_eq!(verify(AttemptOutcome::Success), AttemptOutcome::Success);
    assert!(load_job_state(&job.id).unwrap().last_verify.is_some());
}

#[test]
fn project_sync_task_panicking_attempt_is_recorded_as_failed() {
    // A normal attempt passes through unchanged.
    let (outcome, result) = guarded(|| {
        (
            AttemptOutcome::Success,
            JobResult {
                note: "ok".into(),
                ..Default::default()
            },
        )
    });
    assert_eq!(outcome, AttemptOutcome::Success);
    assert_eq!(result.note, "ok");
    // R4-N-12: a panic becomes a failed attempt with a result, so the
    // claimed run state is recorded like a desktop worker's panic.
    let (outcome, result) = guarded(|| panic!("simulated panic in the attempt"));
    match &outcome {
        AttemptOutcome::Failed(JobError { kind, message }) => {
            assert_eq!(*kind, FailureKind::Internal);
            assert!(message.contains("interner Fehler"), "{message}");
        }
        other => panic!("a panic must fail the attempt, got {other:?}"),
    }
    assert_eq!(result.errors, 1);
    assert!(result.when > 0);

    // Tor 2 R22-N-05 (b): `run_locked` records it through `persist_as`: the
    // claimed run's mark goes and the failure is stored with its result.
    let dir = tempfile::tempdir().unwrap();
    let job = setup_in(dir.path());
    let _cleanup = Cleanup(job.id.clone());
    let started = super::super::state::now_secs();
    admit(&job, Runner::Daemon, RunCause::Manual, started)
        .unwrap()
        .expect("the run is admitted");
    let mut marked = false;
    let (recorded, stored) = record_attempt(
        outcome,
        &result,
        Runner::Daemon,
        |outcome, result| {
            persist_as(
                &job,
                Runner::Daemon,
                started,
                RunCause::Manual,
                outcome,
                result,
            )
        },
        || marked = true,
    );
    assert!(stored, "the failed attempt was not stored");
    assert!(
        matches!(&recorded, AttemptOutcome::Failed(_)),
        "{recorded:?}"
    );
    assert!(!marked);
    let state = load_job_state(&job.id).unwrap();
    assert!(state.running.is_none(), "{state:?}");
    assert_eq!(state.last_attempt, Some(started));
    let note = state.last_result.map(|result| result.note);
    assert!(
        note.as_deref()
            .is_some_and(|note| note.contains("interner Fehler")),
        "{note:?}"
    );
}
