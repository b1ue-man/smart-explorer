//! The state check of the hub's submit under the project lock (Tor 2
//! R13-N-01, R14-N-04): a `Submitting` found there is a submit whose
//! process ended, named as such, unless it is the order this submit read
//! before the lock wait.
use super::*;

#[test]
fn project_sync_task_hub_submit_names_an_interrupted_submit_under_the_lock() {
    let mut work = WorkFile {
        state: WorkState::Submitting { seq: 7 },
        ..WorkFile::default()
    };
    assert_eq!(check_hub(&mut work, None), Err(SUBMIT_LEFT_OVER.to_owned()));
    assert_eq!(
        check_hub(&mut work, Some(8)),
        Err(SUBMIT_LEFT_OVER.to_owned())
    );
    assert!(SUBMIT_LEFT_OVER.contains("unterbrochene Abgabe"));
    // The order read before the wait is submitted again.
    assert_eq!(check_hub(&mut work, Some(7)), Ok(7));
    assert_eq!(work.state, WorkState::Submitting { seq: 7 });
}
