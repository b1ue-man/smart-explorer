//! Tests of one daemon attempt (`job.rs`).
use super::*;
#[test]
fn review_task_job_preparation_precedes_every_runtime_effect() {
    let mut job = SyncJob::new("job".into(), "/source".into(), "/target".into());
    job.max_delete_pct = 101;
    assert!(PreparedJob::new(&job, 1_700_000_000).is_err());
    job.max_delete_pct = 0;
    job.ignore = vec!["[".into()];
    assert!(PreparedJob::new(&job, 1_700_000_000).is_err());
}

#[test]
fn vault_task_daemon_runs_vault_job_through_vault_sync() {
    use std::cell::Cell;
    let job = SyncJob::new_vault(
        "Tresor".into(),
        "0123456789abcdef0123456789abcdef",
        "fedcba9876543210fedcba9876543210",
    );
    let state = crate::syncjobs::JobState::default();
    let cancel = AtomicBool::new(false);
    let called = Cell::new(false);
    let runner = |request: crate::vault::VaultRunRequest<'_>| {
        called.set(true);
        assert_eq!(request.job.id, job.id);
        assert!(!request.dry_run);
        let mut outcome = crate::vault::VaultRunOutcome::default();
        outcome.outcome.stats.a_to_b = 2;
        outcome
    };
    let (outcome, result) = vault_attempt(&job, &state, &cancel, RunCause::Other, &runner);
    assert!(called.get());
    assert_eq!(outcome, AttemptOutcome::Success);
    assert_eq!(result.a_to_b, 2);
    // R7/R1: a run that could not start fails without touching a side.
    let refuse = |_: crate::vault::VaultRunRequest<'_>| crate::vault::VaultRunOutcome {
        unavailable: Some("Tresor-Job: anderer Tresor".into()),
        ..Default::default()
    };
    let (outcome, _) = vault_attempt(&job, &state, &cancel, RunCause::Other, &refuse);
    assert!(matches!(
        outcome,
        AttemptOutcome::Failed(JobError {
            kind: FailureKind::Unreachable,
            ..
        })
    ));
}
