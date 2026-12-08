//! Tests of the project threads' run start (`project_tick.rs`).
use super::*;

#[test]
fn project_sync_task_run_start_keeps_stop_and_permission_signals() {
    let stop = AtomicBool::new(false);
    let cancel = AtomicBool::new(true);
    let permitted = AtomicBool::new(true);
    // The cancel flag of an earlier request is cleared for the next one.
    assert_eq!(begin_run(&stop, &cancel, &permitted), Some(true));
    assert!(!cancel.load(Ordering::SeqCst));

    // R2-B-03: `stop_and_join` ran after the loop's stop check, before the
    // reset; the request does not start and the cancel flag stays set.
    stop.store(true, Ordering::SeqCst);
    cancel.store(true, Ordering::SeqCst);
    assert_eq!(begin_run(&stop, &cancel, &permitted), None);
    assert!(cancel.load(Ordering::SeqCst));

    // `set_permitted(false)` before the reset: the request runs paused.
    let running = AtomicBool::new(false);
    permitted.store(false, Ordering::SeqCst);
    cancel.store(true, Ordering::SeqCst);
    assert_eq!(begin_run(&running, &cancel, &permitted), Some(false));
}
