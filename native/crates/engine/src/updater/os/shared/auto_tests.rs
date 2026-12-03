//! Plan 2026-12-03 (docs/plaene/2026-12-03-automatische-updates), E1/E3.
use super::*;

#[test]
fn auto_update_task_check_is_due_at_start_hourly_and_after_a_clock_change() {
    let hour = CHECK_INTERVAL.as_secs();
    assert!(due(1_000, None, CHECK_INTERVAL), "never checked");
    assert!(!due(1_000 + hour - 1, Some(1_000), CHECK_INTERVAL));
    assert!(due(1_000 + hour, Some(1_000), CHECK_INTERVAL));
    assert!(due(500, Some(1_000), CHECK_INTERVAL), "clock set back");
    // A staged update is retried sooner than the next check.
    assert!(RETRY_STAGED < CHECK_INTERVAL);
    assert!(due(
        1_000 + RETRY_STAGED.as_secs(),
        Some(1_000),
        RETRY_STAGED
    ));
    assert_eq!(
        background_args(AutoTrigger::IdleWorker),
        ["update", "--background", "--apply"]
    );
    assert_eq!(
        background_args(AutoTrigger::Observer),
        ["update", "--background"]
    );
}

#[test]
fn auto_update_task_open_window_holds_back_the_install_until_it_closes() {
    let dir = tempfile::tempdir().unwrap();
    assert!(!main_window_open_in(dir.path()));
    let first = hold_main_window_in(dir.path()).expect("first window");
    let second = hold_main_window_in(dir.path()).expect("a second window shares the lock");
    assert!(main_window_open_in(dir.path()));
    drop(first);
    assert!(main_window_open_in(dir.path()), "one window is still open");
    drop(second);
    assert!(!main_window_open_in(dir.path()));
}
