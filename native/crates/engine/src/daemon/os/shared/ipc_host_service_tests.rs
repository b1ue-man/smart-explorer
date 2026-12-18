use super::{
    decide_reload, directory_fingerprint, needs_attempt, share_service_requested, ReloadDecision,
    ShareHostState,
};
use std::time::Duration;

const fn secs(value: u64) -> Duration {
    Duration::from_secs(value)
}

#[test]
fn android_background_task_reload_gate_embedded_needs_change_or_safety_net() {
    let cases: [(&str, fn()); 2] = [
        (
            "android_background_task_reload_gate_embedded_needs_change_or_safety_net",
            android_background_task_reload_gate_embedded_needs_change_or_safety_net_case,
        ),
        (
            "android_background_task_reload_gate_keeps_desktop_cadence",
            android_background_task_reload_gate_keeps_desktop_cadence,
        ),
    ];
    for (case, check) in cases {
        std::panic::catch_unwind(check).unwrap_or_else(|_| panic!("{case}"));
    }
}

fn android_background_task_reload_gate_embedded_needs_change_or_safety_net_case() {
    assert_eq!(
        decide_reload(secs(4), None, true, true),
        ReloadDecision::Wait
    );
    assert_eq!(
        decide_reload(secs(6), None, true, false),
        ReloadDecision::IfInputsChanged
    );
    // Unchanged inputs were confirmed moments ago: no new check yet.
    assert_eq!(
        decide_reload(secs(20), Some(secs(2)), true, false),
        ReloadDecision::Wait
    );
    assert_eq!(
        decide_reload(secs(20), Some(secs(5)), true, false),
        ReloadDecision::IfInputsChanged
    );
    assert_eq!(
        decide_reload(secs(60), Some(secs(1)), true, false),
        ReloadDecision::Reload
    );
    assert_eq!(
        decide_reload(secs(6), Some(secs(1)), true, true),
        ReloadDecision::Reload
    );
}

fn android_background_task_reload_gate_keeps_desktop_cadence() {
    assert_eq!(
        decide_reload(secs(3), None, false, false),
        ReloadDecision::Wait
    );
    assert_eq!(
        decide_reload(secs(5), Some(secs(1)), false, false),
        ReloadDecision::Reload
    );
}

#[test]
fn android_background_task_reload_gate_retries_failed_and_waiting_states() {
    let mut state = ShareHostState::new();
    assert!(!needs_attempt(&state));
    state.reload_gate.reloaded(Some(1), true);
    assert!(needs_attempt(&state));
    state.reload_gate.reloaded(Some(1), false);
    assert!(!needs_attempt(&state));
    // The service should run but does not (a start failed).
    state.reload_gate.service_wanted = true;
    assert!(needs_attempt(&state));
    state.reload_gate.service_wanted = false;
    state.reload_gate.set_repair_deferred(true);
    assert!(needs_attempt(&state));
    state.reload_gate.set_repair_deferred(false);
    state.pending_profiles_base = Some(crate::share::ShareProfiles::default());
    assert!(needs_attempt(&state));
    state.pending_profiles_base = None;
    state.identity_error = Some("locked".into());
    assert!(needs_attempt(&state));
    state.identity_error = None;
    state.profiles_error = Some("unreadable".into());
    assert!(needs_attempt(&state));
    state.profiles_error = None;
    assert!(!needs_attempt(&state));

    let now = std::time::Instant::now();
    assert!(state.reload_gate.inputs_changed(2, now));
    state.reload_gate.reloaded(Some(2), false);
    assert!(!state.reload_gate.inputs_changed(2, now));
    assert!(state.reload_gate.inputs_changed(3, now));
}

#[test]
fn android_background_task_input_fingerprint_follows_file_changes() {
    // Inode times have jiffy granularity; pause between observed changes.
    let pause = || std::thread::sleep(Duration::from_millis(30));
    let root = tempfile::tempdir().unwrap();
    let sync = root.path().join("sync");
    std::fs::create_dir(&sync).unwrap();
    std::fs::write(root.path().join("share_server.txt"), "a").unwrap();
    pause();
    let initial = directory_fingerprint(root.path());
    assert_eq!(directory_fingerprint(root.path()), initial);

    std::fs::write(root.path().join("share_server.txt"), "ab").unwrap();
    let rewritten = directory_fingerprint(root.path());
    assert_ne!(rewritten, initial);

    pause();
    let staged = sync.join(".journal.tmp");
    std::fs::write(&staged, "{}").unwrap();
    std::fs::rename(&staged, sync.join("exec-grant.journal")).unwrap();
    let journaled = directory_fingerprint(root.path());
    assert_ne!(journaled, rewritten);

    pause();
    std::fs::write(root.path().join("profiles.json"), "{}").unwrap();
    let profiled = directory_fingerprint(root.path());
    assert_ne!(profiled, journaled);

    // The route history and Quick Share config are no Share inputs (A10).
    pause();
    let routes = root.path().join("share-routes");
    std::fs::create_dir(&routes).unwrap();
    std::fs::write(routes.join("route-history.json"), "{}").unwrap();
    std::fs::write(root.path().join("quickshare.json"), "{}").unwrap();
    assert_eq!(directory_fingerprint(root.path()), profiled);
}

#[test]
fn explicit_stop_barrier_blocks_periodic_auto_connect_reload() {
    let cases: [(&str, fn()); 2] = [
        (
            "explicit_stop_barrier_blocks_periodic_auto_connect_reload",
            explicit_stop_barrier_blocks_periodic_auto_connect_reload_case,
        ),
        (
            "lan_cleanup_task_lan_only_operation_needs_no_server",
            lan_cleanup_task_lan_only_operation_needs_no_server,
        ),
    ];
    for (case, check) in cases {
        std::panic::catch_unwind(check).unwrap_or_else(|_| panic!("{case}"));
    }
}

fn explicit_stop_barrier_blocks_periodic_auto_connect_reload_case() {
    assert!(share_service_requested(false, "127.0.0.1:9", true, false));
    assert!(!share_service_requested(true, "127.0.0.1:9", true, false));
    assert!(!share_service_requested(false, "", true, false));
    assert!(!share_service_requested(false, "127.0.0.1:9", false, false));
}

fn lan_cleanup_task_lan_only_operation_needs_no_server() {
    assert!(share_service_requested(false, "", true, true));
    assert!(!share_service_requested(true, "", true, true));
    assert!(!share_service_requested(false, "", false, true));
}
