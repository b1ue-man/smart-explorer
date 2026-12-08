//! Tests of the service's project runs (`job_project.rs`).
use super::*;

/// Removes the job state and job log a test wrote, also when it fails.
struct Cleanup(String);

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
