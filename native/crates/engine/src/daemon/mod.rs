//! Headless background sync (#4). Started as the current executable
//! (`smart_explorer` or standalone `se`) with `--sync-daemon` from a per-user
//! logon autostart entry - see `autostart`. It opens no
//! window: it loops on a short tick, runs every *due* saved sync job, reacts to
//! the event triggers (on-startup, real-time change, device/USB connect), writes
//! a heartbeat the GUI can read, then sleeps. Because the daemon is the *same
//! executable*, a self-update swaps it too.
//!
//! On Android the same loop runs as one thread of the app process instead
//! (`ensure_embedded_daemon`): no environment handoff, background sync
//! enabled by an app-private flag, host-reported device conditions
//! (`set_host_state`) for auto-pause and for deferring scheduled jobs to the
//! host's own worker, a heartbeat once per tick and a Share reload only when
//! its inputs changed (or once a minute).
//!
//! Safety mirrors the interactive sync exactly (same `bisync::run`): only files
//! that actually changed move, both-sides-changed stays a conflict (nothing is
//! silently overwritten), changes are reversible. Unresolved conflicts are left
//! for the user to settle in the GUI - the daemon never guesses.

#[path = "os/shared/access_grant_journal.rs"]
mod access_grant_journal;
#[path = "os/shared/access_ipc.rs"]
mod access_ipc;
#[path = "os/shared/backend_batch.rs"]
mod backend_batch;
#[path = "os/shared/backend_budget.rs"]
mod backend_budget;
#[path = "os/shared/backend_delete.rs"]
mod backend_delete;
#[path = "os/shared/backend_hash.rs"]
mod backend_hash;
#[path = "os/shared/backend_ops.rs"]
mod backend_ops;
#[path = "os/shared/backend_remove_tree.rs"]
mod backend_remove_tree;
#[path = "os/shared/backend_server.rs"]
mod backend_server;
#[path = "os/shared/backend_stream.rs"]
mod backend_stream;
#[path = "os/shared/backend_transfer.rs"]
mod backend_transfer;
#[path = "os/shared/backend_tree_send.rs"]
mod backend_tree_send;
#[path = "os/shared/backend_walk.rs"]
mod backend_walk;
#[path = "os/shared/boot_marker.rs"]
mod boot_marker;
#[path = "os/shared/catch_up.rs"]
mod catch_up;
#[path = "drive_modules.rs"]
mod drive_modules;
pub use drive_modules::*;
#[path = "os/shared/quickshare_modules.rs"]
mod quickshare_modules;
pub use quickshare_modules::*;
#[path = "os/shared/embedded.rs"]
mod embedded;
#[cfg(windows)]
#[path = "os/windows/exec_connect.rs"]
mod exec_connect_platform;
#[cfg(not(windows))]
#[path = "os/linux_os/exec_connect.rs"]
mod exec_connect_platform;
#[path = "os/shared/exec_ipc.rs"]
mod exec_ipc;
#[path = "os/shared/exec_state.rs"]
mod exec_state;
#[path = "os/shared/handoff.rs"]
mod handoff;
#[path = "os/shared/hooks.rs"]
mod hooks;
#[path = "os/shared/host_state.rs"]
mod host_state;
pub use host_state::{register_storage_run, StorageRunGuard};
#[path = "os/shared/ipc.rs"]
mod ipc;
#[path = "os/shared/job_handles.rs"]
mod job_handles;
pub use job_handles::job_handle;
#[path = "os/shared/ipc_analysis.rs"]
mod ipc_analysis;
#[path = "os/shared/ipc_backend_extensions.rs"]
mod ipc_backend_extensions;
#[path = "os/shared/share_off.rs"]
mod share_off;
pub use share_off::{SHARE_OFF, SHARE_OFF_EN};
#[path = "os/shared/runtime_hello.rs"]
mod runtime_hello;
pub use runtime_hello::client as runtime_hello;
#[path = "os/shared/discovery_pairing_client.rs"]
mod discovery_pairing_client;
#[path = "os/shared/discovery_pairing_ipc.rs"]
mod discovery_pairing_ipc;
#[path = "os/shared/discovery_pairing_protocol.rs"]
mod discovery_pairing_protocol;
pub use discovery_pairing_client::{list_discoveries, start_discovery_pairing};
pub use discovery_pairing_protocol::{
    DiscoveryPairingError, DiscoveryPairingReply, DiscoveryPairingStatus,
};
#[path = "os/shared/hash_cache_clear.rs"]
mod hash_cache_clear;
pub use hash_cache_clear::clear_hash_cache;
#[path = "os/shared/ipc_client.rs"]
mod ipc_client;
#[path = "os/shared/ipc_host.rs"]
mod ipc_host;
pub(crate) use ipc_host::load_share_server;
#[path = "os/shared/auto_update.rs"]
mod auto_update;
#[path = "os/shared/direct_repair_wait.rs"]
mod direct_repair_wait;
#[path = "os/shared/ipc_host_commands.rs"]
mod ipc_host_commands;
#[path = "os/shared/ipc_host_events.rs"]
mod ipc_host_events;
#[path = "os/shared/ipc_listener.rs"]
mod ipc_listener;
#[path = "os/shared/ipc_proof.rs"]
mod ipc_proof;
#[path = "os/shared/ipc_protocol.rs"]
mod ipc_protocol;
#[cfg(any(target_os = "linux", target_os = "android"))]
#[path = "os/linux_os/ipc_storage.rs"]
mod ipc_storage;
#[cfg(windows)]
#[path = "os/windows/ipc_storage.rs"]
mod ipc_storage;
#[path = "os/shared/ipc_vault.rs"]
mod ipc_vault;
#[path = "os/shared/ipc_vault_client.rs"]
mod ipc_vault_client;
#[path = "os/shared/ipc_vault_compare.rs"]
mod ipc_vault_compare;
#[path = "os/shared/ipc_vault_compare_client.rs"]
mod ipc_vault_compare_client;
#[path = "os/shared/ipc_vault_compare_wait.rs"]
mod ipc_vault_compare_wait;
#[path = "os/shared/job.rs"]
mod job;
#[path = "os/shared/job_project.rs"]
pub mod job_project;
#[path = "os/shared/job_project_run.rs"]
mod job_project_run;
#[path = "os/shared/job_supervisor.rs"]
mod job_supervisor;
#[path = "os/shared/project_tick.rs"]
pub mod project_tick;
#[path = "os/shared/partner_link.rs"]
mod partner_link;
pub use job_project::{
    run_project_job, Heartbeat, ProjectConfirmation, ProjectRunContext, ProjectRunReport,
    RunHandle, RunKind,
};
#[path = "os/shared/lan_runtime.rs"]
mod lan_runtime;
#[path = "os/shared/lan_uplink_runtime.rs"]
mod lan_uplink_runtime;
#[path = "os/shared/line.rs"]
mod line;
#[path = "os/shared/live.rs"]
mod live;
#[path = "os/shared/locks.rs"]
mod locks;
#[path = "os/shared/mount_client.rs"]
mod mount_client;
#[path = "os/shared/mount_error.rs"]
mod mount_error;
#[path = "os/shared/mount_host_process.rs"]
mod mount_host_process;
#[cfg(windows)]
#[path = "os/windows/mount_job.rs"]
mod mount_job;
#[cfg(windows)]
#[path = "os/windows/mount_launch.rs"]
mod mount_launch;
#[path = "os/shared/mount_manager.rs"]
mod mount_manager;
#[cfg(windows)]
#[path = "os/windows/mount_ops.rs"]
mod mount_platform;
#[cfg(target_os = "linux")]
#[path = "os/linux_os/mount_ops.rs"]
mod mount_platform;
#[cfg(target_os = "android")]
#[path = "os/android/mount_ops.rs"]
mod mount_platform;
#[path = "os/shared/mount_probe_client.rs"]
mod mount_probe_client;
#[cfg(any(target_os = "linux", target_os = "android"))]
#[path = "os/linux_os/mount_process.rs"]
mod mount_process;
#[cfg(windows)]
#[path = "os/windows/mount_process.rs"]
mod mount_process;
#[cfg(any(windows, test, feature = "test-support"))]
#[path = "os/windows/mount_process_environment.rs"]
mod mount_process_environment;
#[cfg(test)]
#[path = "os/shared/mount_process_environment_task_tests.rs"]
mod mount_process_environment_task_tests;
#[path = "os/shared/mount_proxy.rs"]
mod mount_proxy;
#[cfg(test)]
#[path = "os/shared/mount_recovery_cache_task_tests.rs"]
mod mount_recovery_cache_task_tests;
#[path = "os/shared/mount_recovery_identity.rs"]
mod mount_recovery_identity;
#[path = "os/shared/mount_registry.rs"]
mod mount_registry;
#[path = "os/shared/mount_request_gate.rs"]
mod mount_request_gate;
#[path = "os/shared/mount_source.rs"]
mod mount_source;
#[cfg(windows)]
#[path = "os/windows/platform.rs"]
mod platform;
#[cfg(target_os = "linux")]
#[path = "os/linux_os/platform.rs"]
mod platform;
#[cfg(target_os = "android")]
#[path = "os/android/platform.rs"]
mod platform;
// Linux host tests exercise the Android adapter beside the Linux one.
#[cfg(all(test, target_os = "linux"))]
#[allow(dead_code, unused_imports)]
#[path = "os/android/platform.rs"]
mod android_platform;
#[cfg(any(test, feature = "test-support"))]
#[path = "os/shared/direct_open_task_bridge.rs"]
mod direct_open_task_bridge;
#[path = "os/shared/problem_notify.rs"]
mod problem_notify;
#[cfg(test)]
#[path = "os/shared/request_origin_task_tests.rs"]
mod request_origin_task_tests;
#[path = "os/shared/request_workers.rs"]
mod request_workers;
#[cfg(test)]
#[path = "os/shared/request_workers_task_tests.rs"]
mod request_workers_task_tests;
#[cfg(any(test, feature = "test-support"))]
pub use direct_open_task_bridge::DirectOpenTaskBridge;
#[path = "os/shared/rooted_backend.rs"]
mod rooted_backend;
#[path = "os/shared/rooted_backend_case.rs"]
mod rooted_backend_case;
#[path = "os/shared/rooted_backend_gate.rs"]
mod rooted_backend_gate;
#[path = "os/shared/rooted_backend_io.rs"]
mod rooted_backend_io;
#[path = "os/shared/rooted_backend_paths.rs"]
mod rooted_backend_paths;
#[path = "os/shared/local_triggers.rs"]
mod local_triggers;
#[path = "os/shared/partner_requests.rs"]
mod partner_requests;
#[path = "os/shared/partner_schedule.rs"]
mod partner_schedule;
#[path = "os/shared/run_loop.rs"]
mod run_loop;
#[cfg(any(test, feature = "test-support"))]
#[path = "os/shared/vault_task_backend.rs"]
mod vault_task_backend;
#[cfg(any(test, feature = "test-support"))]
#[path = "os/shared/vault_task_tree.rs"]
mod vault_task_tree;
#[cfg(any(test, feature = "test-support"))]
pub use vault_task_backend::{VaultTaskBridge, VaultTaskCounters};
#[cfg(all(test, target_os = "linux"))]
#[path = "os/shared/rooted_backend_task_tests.rs"]
mod rooted_backend_task_tests;
#[path = "os/shared/schedule.rs"]
mod schedule;
#[path = "os/shared/screen_ipc.rs"]
mod screen_ipc;
#[path = "os/shared/screen_ipc_client.rs"]
mod screen_ipc_client;
#[path = "os/shared/screen_ipc_still.rs"]
mod screen_ipc_still;
#[path = "os/shared/tcp_ipc.rs"]
mod tcp_ipc;
#[path = "os/shared/transfer_job_client.rs"]
mod transfer_job_client;
#[allow(unused_imports)] // open_share_in_process: the Android pool (Z-A1)
pub use transfer_job_client::open_share_in_process;
pub use transfer_job_client::run_transfer_in_worker;
#[path = "os/shared/tcp_ipc_client.rs"]
mod tcp_ipc_client;
#[path = "os/shared/transfer_job_ipc.rs"]
mod transfer_job_ipc;
/// The Android bridge's start with its admission (`mobile/.../tcp.rs`).
#[cfg(any(target_os = "android", all(unix, any(test, feature = "test-support"))))]
pub use tcp_ipc_client::tcp_start_with;
pub use tcp_ipc_client::{
    tcp_close, tcp_close_service, tcp_list, tcp_open_service, tcp_start, tcp_start_for_process,
    tcp_start_within, tcp_status,
};
#[path = "os/shared/apps_ipc.rs"]
mod apps_ipc;
#[path = "os/shared/apps_ipc_client.rs"]
mod apps_ipc_client;
pub use apps_ipc_client::{
    apps_catalog, apps_command, apps_icon, apps_launch, apps_local_grants, apps_local_services,
    apps_rdp_credential, apps_rdp_login, apps_rdp_prepare, apps_rdp_probe, apps_rdp_probe_v2,
    apps_rdp_store_password, apps_receipt, apps_set_local_grant,
};
#[path = "os/shared/login_ipc.rs"]
mod login_ipc;
#[path = "os/shared/login_ipc_client.rs"]
mod login_ipc_client;
#[path = "os/shared/login_shutdown.rs"]
mod login_shutdown;
pub use ipc_protocol::login::{
    LoginCommand, LoginEnd, LoginFrame, LoginIpcReply, LoginIpcRequest, LoginRelayReply,
    LoginSessionView,
};
pub use login_ipc::shutdown_login_viewers;
#[cfg(any(test, feature = "test-support"))]
pub use login_ipc::{login_image_fixture, LoginImageFixture};
pub use login_ipc_client::{
    login_session, login_sessions, login_status, login_stop, LoginClose, LoginViewer,
};
#[path = "os/shared/apps_host.rs"]
mod apps_host;
#[path = "os/shared/state.rs"]
mod state;
#[path = "os/shared/update_stop.rs"]
mod update_stop;

pub use access_ipc::{
    access_accounts, access_approvals, confirm_connection_rights as confirm_rights_in_worker,
    decide_access_approval, device_access_rights, exec_notice, mutate_access_grant,
    ExecNoticeWatch,
};
// Only the Android facade calls it (`mobile`, compiled under the same cfg).
#[cfg(any(target_os = "android", all(unix, any(test, feature = "test-support"))))]
pub use access_ipc::report_approval_undeliverable;
pub use catch_up::{CatchUpRecord, CatchUpSkip, CatchUpStatus};
pub use drive_modules::devices_ipc::{
    devices_disable, devices_enable, devices_hint_done, devices_hint_due, devices_status,
    devices_watch, DeviceStatusRow, DevicesStatus,
};
pub use drive_modules::{is_drive_restore_invocation, note_daemon_start_args};
pub use embedded::ensure_embedded_daemon;
pub use partner_requests::request_local;
pub use exec_ipc::{
    connect as connect_exec, ExecIpcEvent, ExecIpcFailure, ExecIpcInput, ExecIpcSession,
};
pub use exec_state::{
    cancel_remote as cancel_exec, load as exec_jobs, ExecCancelTarget, ExecJobDirection,
    ExecJobsSnapshot,
};
pub use handoff::update_stop_marker;
pub use hooks::{run_job_hook, HookPhase};
pub use host_state::{
    defer_scheduling_until_reported, host_state, set_host_state, set_storage_access,
    storage_access, HostState,
};
pub use ipc::{
    drain_share_worker_events, ensure_worker_ready, exec_share, hand_off_running_worker,
    mutate_exec_grant, open_share_backend, open_share_backend_for, refresh_share_worker_checked,
    request_daemon_replacement, send_share_command, share_command, share_worker_snapshot,
    ShareCommandReply, ShareWorkerSnapshot, WorkerHandoff,
};
pub use ipc_client::{
    drive_devices_peek, drive_devices_watch_peek, share_worker_peek, vault_status_peek,
    worker_answers,
};
pub use ipc_protocol::screen::{RateCeilingState, StreamRequest};
#[allow(unused_imports)] // E17 surfaces: CLI/MCP, desktop GUI, Android bridge
pub use ipc_protocol::CodeRenewalView;
pub use ipc_protocol::ExecNoticeView;
#[allow(unused_imports)] // U26 (CLI), U29 (GUI), U31 (Android)
pub use ipc_protocol::{CompareHead, CompareItemWire, CompareSideWire, ResolveFailure};
#[allow(unused_imports)] // U26 (CLI/MCP), U29 (GUI), se Desktop
pub use ipc_protocol::{
    SealPurposeWire, SecretText, VaultEventView, VaultIpcReply, VaultIpcRequest, VaultSiteView,
    VaultStatusView,
};
pub use ipc_vault::hosts_vault_register;
pub use ipc_vault_client::{lock_vaults, open_vault_backend};
#[allow(unused_imports)] // U26 (CLI/MCP), U29 (GUI), se Desktop
pub use ipc_vault_client::{
    seal_vault_items, unlock_vault, unlock_vault_saved, unseal_vault_items, vault_status,
    VaultIpcError, WorkerUnlocked,
};
#[allow(unused_imports)] // U26 (CLI), U29 (GUI), U31 (Android)
pub use ipc_vault_compare_client::{
    vault_check, vault_compare, vault_compare_text, vault_merge_apply, vault_resolve,
    CompareViewFull, ResolveResult,
};
pub use live::{
    active_job, cancel_catch_up, catch_up_status, drain_share_events_in_process, last_catch_up,
    last_catch_up_ms, request_catch_up,
};
pub use mount_client::{
    connect_mount_host, discard_mount_recovery, import_mount_recovery, list_mount_recoveries,
    list_mounts, list_mounts_if_running, ensure_mounted_for, mount_path_for,
    reactivate_mount_recovery, retry_mount, save_remove_mount, start_mount, stop_mount,
    MountHostConfig, MountHostSession,
};
pub use mount_probe_client::probe_share_mount_capabilities;
#[allow(unused_imports)]
pub use platform::DriveInfo;
pub use problem_notify::set_problem_notifier;
pub use schedule::{next_scheduled_run, run_daemon};
pub use screen_ipc_client::{
    screen_bench, screen_metadata_stream, screen_probe, screen_sessions, screen_stop,
    screen_stream, screen_watch, ScreenProbeReport, StreamEvent,
};
pub use screen_ipc_still::{
    screen_families, screen_families_for_node, screen_icon, screen_snapshot,
    screen_snapshot_within, screen_windows, screen_windows_within, StillImage,
};
#[allow(unused_imports)]
pub use state::{
    autopause_flags, autopause_support, cadence_secs, is_running, last_heartbeat_age,
    pause_for_secs, pause_indefinite, pause_remaining, pause_until, read_log_tail, request_stop,
    resume, set_autopause_flags, set_cadence_secs, AutopauseSupport,
};
pub use update_stop::{
    is_new_request, spawn_update_stop_watch, UpdateStopBaseline, UpdateStopSource, UpdateStopWatch,
    EXIT_UPDATE_STOP, UPDATE_STOP_POLL,
};

#[cfg(test)]
#[path = "os/shared/edit_download_direct_open_tests.rs"]
mod edit_download_direct_open_tests;
#[cfg(all(test, windows))]
#[path = "os/shared/startup_regression_task_access_tests.rs"]
mod startup_regression_task_access_tests;
#[cfg(test)]
#[path = "os/shared/sync_links_remote_tests.rs"]
mod sync_links_remote_tests;
#[cfg(test)]
#[path = "os/shared/sync_reliability_task_old_jobs_editor_tests.rs"]
mod sync_reliability_task_old_jobs_editor_tests;
#[cfg(any(test, feature = "test-support"))]
#[path = "os/shared/sync_reliability_task_old_jobs_fixture.rs"]
mod sync_reliability_task_old_jobs_fixture;
#[cfg(test)]
#[path = "os/shared/sync_reliability_task_old_jobs_loader_tests.rs"]
mod sync_reliability_task_old_jobs_loader_tests;
#[cfg(test)]
#[path = "os/shared/sync_reliability_task_old_jobs_migration_tests.rs"]
mod sync_reliability_task_old_jobs_migration_tests;
#[cfg(test)]
#[path = "os/shared/sync_reliability_task_old_jobs_tests.rs"]
pub mod sync_reliability_task_old_jobs_tests;
#[cfg(test)]
#[path = "os/shared/sync_reliability_task_old_jobs_trigger_tests.rs"]
mod sync_reliability_task_old_jobs_trigger_tests;
#[cfg(test)]
#[path = "core/tests.rs"]
mod tests;
#[cfg(test)]
#[path = "os/shared/transfer_engine_task_service_tests.rs"]
mod transfer_engine_task_service_tests;
#[cfg(any(test, feature = "test-support"))]
pub use backend_server::serve_backend as serve_sync_link_fixture;

#[cfg(any(test, feature = "test-support"))]
pub fn windows_remote_task_rooted(
    backend: crate::vfs::BackendHandle,
    mode: crate::mount::MountMode,
) -> std::io::Result<crate::vfs::BackendHandle> {
    rooted_backend::RootedBackend::open_windows(
        backend,
        &crate::mount::BackendRoot::parse("/")?,
        mode,
        crate::mount::MountRootSecurity::Trusted,
    )
}

#[cfg(test)]
#[path = "os/shared/windows_remote_task_tests.rs"]
mod windows_remote_task_tests;
#[path = "os/shared/due.rs"]
mod due;
#[path = "os/shared/job_recheck.rs"]
mod job_recheck;
#[path = "os/shared/job_triggers.rs"]
mod job_triggers;
#[path = "os/shared/own_writes.rs"]
mod own_writes;
#[path = "os/shared/realtime.rs"]
mod realtime;
#[path = "os/shared/remote_watch.rs"]
mod remote_watch;
#[path = "os/shared/connect_triggers.rs"]
mod connect_triggers;
#[path = "os/shared/guardian.rs"]
mod guardian;
pub use guardian::run_guardian;
pub use state::log as log_worker;
