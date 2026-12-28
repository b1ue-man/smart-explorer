//! Ordered stop of the background worker. Every step is logged, so a stop that
//! hangs shows where it stopped in the worker log. Included by `run_loop.rs`.
use super::super::handoff::UpdateStopWatch;
use super::super::ipc::ShareHost;
use super::super::ipc_listener::IpcListener;
use super::super::job_supervisor::JobSupervisor;
use super::super::login_shutdown;
use super::super::state::{clear_heartbeat, log, stop_path};

/// Exit code signaling to `guardian` that this worker stopped because an
/// installation-wide Smart Explorer update began (not a manual stop or crash).
pub(in crate::daemon) const EXIT_UPDATE_STOP: i32 = 75;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum StopKind {
    None,
    ManualOrHandoff,
    InstallationUpdate,
}

impl StopKind {
    pub(super) fn exit_code(self) -> i32 {
        match self {
            Self::InstallationUpdate => EXIT_UPDATE_STOP,
            Self::None | Self::ManualOrHandoff => 0,
        }
    }
}

pub(super) fn stop_kind(generation: &str, update_watch: &UpdateStopWatch) -> StopKind {
    if update_watch.triggered() {
        return StopKind::InstallationUpdate;
    }
    if super::stop_requested(generation) {
        return if crate::mcp_launcher::update_holds_stop(&stop_path()) {
            StopKind::InstallationUpdate
        } else {
            StopKind::ManualOrHandoff
        };
    }
    StopKind::None
}

pub(super) fn maybe_stop(
    generation: &str,
    update_watch: &UpdateStopWatch,
    supervisor: &mut JobSupervisor,
    share_host: &ShareHost,
    listener: &IpcListener,
) -> Option<i32> {
    let stop = stop_kind(generation, update_watch);
    if stop == StopKind::None {
        return None;
    }
    if stop == StopKind::InstallationUpdate {
        log("daemon stopping for Smart Explorer installation update");
    }
    stop_daemon(supervisor, share_host, listener);
    Some(stop.exit_code())
}

pub(super) fn stop_daemon(
    supervisor: &mut JobSupervisor,
    share_host: &ShareHost,
    listener: &IpcListener,
) {
    log("daemon stopping (stop requested or unreadable stop control)");
    // No new IPC client is admitted while the worker winds down.
    listener.shutdown();
    login_shutdown::drain();
    share_host.shutdown_lan();
    share_host.shutdown_quickshare();
    // Each step is logged, so a stop that hangs shows where in the worker log.
    log("daemon stop: IPC listener closed, LAN presence & Quick Share withdrawn");
    share_host.stop_mounts();
    log("daemon stop: drives ended");
    for error in supervisor.cancel_and_join() {
        log(&error);
    }
    super::super::project_tick::stop_threads();
    log("daemon stop: sync jobs and project threads ended");
    crate::vault::lock_all_for_exit();
    log("daemon stop: vaults locked");
    // E29 (M11): a se-managed Remote Desktop sharing is switched off with the worker.
    crate::rdp::host_setup::on_worker_stop();
    log("daemon stop: remote desktop sharing switched off");
    clear_heartbeat();
}
