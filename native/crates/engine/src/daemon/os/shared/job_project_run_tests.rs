//! Tests of one project run under the project lock (`job_project_run.rs`).
use super::*;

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
    // R2-B-04: an unstored result fails with the text of `run_for`, so the
    // service writes neither its own writes nor `last_verify`.
    for outcome in [AttemptOutcome::Success, AttemptOutcome::Cancelled] {
        match recorded_outcome(outcome, false) {
            AttemptOutcome::Failed(JobError { kind, message }) => {
                assert_eq!(kind, FailureKind::Internal);
                assert!(message.starts_with("Ergebnis konnte nicht sicher gespeichert werden"));
            }
            other => panic!("unstored result must fail, got {other:?}"),
        }
    }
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
    match outcome {
        AttemptOutcome::Failed(JobError { kind, message }) => {
            assert_eq!(kind, FailureKind::Internal);
            assert!(message.contains("interner Fehler"), "{message}");
        }
        other => panic!("a panic must fail the attempt, got {other:?}"),
    }
    assert_eq!(result.errors, 1);
    assert!(result.when > 0);
}
