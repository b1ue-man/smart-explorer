//! The shared drive-host flow (DRV-M2): one order of steps for every
//! filesystem frontend, taken unchanged from the Windows host of v0.5.182
//! (`host.rs`, `host_lifecycle.rs`): cache lease, space probe, engine, local
//! recovery report, runtime, remote root check, retry of pending changes,
//! root preload, reconciled report, frontend state, recovery ownership,
//! volume, background refresh, running status, control loop, teardown.
//!
//! Update stop (contract V8): the control loop reads `daemon.stop` once per
//! second against the baseline taken when the host process started. A new
//! request closes the volume exactly like an unmount without `--force` —
//! what the frontend can publish is published, everything else stays in
//! the journal for Retry — and the host ends with `EXIT_UPDATE_STOP` (75),
//! so no supervisor restarts it and the updater can replace the image.
//!
//! Vault drives (DRV-M7, `host_storage.rs`): a drive over the cleartext view
//! of a vault opens its engine with the sealed storage of its spool key, and
//! the control loop takes the lock orders of its vault.
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::daemon::{
    MountHostConfig, MountHostSession, UpdateStopBaseline, EXIT_UPDATE_STOP, UPDATE_STOP_POLL,
};
use crate::mount::{
    prepare_spool_root, MountEngine, MountFilesystem, MountRecovery, MountRuntimeConfig,
    MountStatus,
};
use crate::vfs::{BackendHandle, Scheme};

use super::host_platform::{HostPlatform, HostStepError, VolumePoll};

// DRV-M6: the device tree runs the same flow over its own set-up.
#[path = "host_devices.rs"]
pub mod devices;
#[path = "host_capacity.rs"]
mod host_capacity;
#[path = "host_storage.rs"]
mod host_storage;
#[path = "host_session_reports.rs"]
mod reports;

pub use host_storage::{LockAnswer, LockOrder, SpoolKeyAnswer};
use reports::{
    inspect_recovery, recovery_detail, report_engine_failure, report_failure,
    report_failure_with_recovery, report_upload_conflicts, running_status, WriteBackStop,
};

/// One control wait between two loop turns (value of v0.5.182).
pub const CONTROL_POLL: Duration = Duration::from_millis(250);

/// The daemon side of a drive host.
pub trait HostControl {
    fn report_capacity(&self, _capacity: crate::mount::MountCapacityReport) -> Result<(), String> {
        Ok(())
    }
    fn report(&self, status: MountStatus, recovery: Option<MountRecovery>) -> Result<(), String>;
    /// `true` for an unmount request and for a lost daemon connection.
    fn wait_for_stop(&self, timeout: Duration) -> bool;
    /// Vault drives (DRV-M7): the drive's spool key (`Vault::SpoolKey`).
    fn spool_key(&self) -> SpoolKeyAnswer {
        SpoolKeyAnswer::Failed("this drive host has no key path".into())
    }
    /// Vault drives (DRV-M7): a lock order of the vault, asked once per
    /// turn of the control loop.
    fn lock_order(&self) -> Option<LockOrder> {
        None
    }
    /// The answer to the last lock order.
    fn answer_lock(&self, _answer: LockAnswer) {}
}

impl HostControl for MountHostSession {
    fn report_capacity(&self, capacity: crate::mount::MountCapacityReport) -> Result<(), String> {
        MountHostSession::report_capacity(self, capacity)
    }
    fn report(&self, status: MountStatus, recovery: Option<MountRecovery>) -> Result<(), String> {
        self.report_status_with_recovery(status, recovery)
    }

    fn wait_for_stop(&self, timeout: Duration) -> bool {
        self.wait_for_stop_timeout(timeout)
    }

    fn spool_key(&self) -> SpoolKeyAnswer {
        self.request_spool_key()
    }

    fn lock_order(&self) -> Option<LockOrder> {
        self.next_lock_order()
    }

    fn answer_lock(&self, answer: LockAnswer) {
        self.send_lock_answer(answer)
    }
}

/// Why a host ended without an error of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostExit {
    /// Unmount request or lost daemon connection.
    Stopped,
    /// A new update-stop request (V8).
    UpdateStop,
}

impl HostExit {
    pub fn exit_code(self) -> i32 {
        match self {
            Self::Stopped => 0,
            Self::UpdateStop => EXIT_UPDATE_STOP,
        }
    }
}

/// The update-stop baseline of this host process and how often it is read.
pub struct UpdateStopCheck {
    baseline: UpdateStopBaseline,
    interval: Duration,
}

impl UpdateStopCheck {
    /// Baseline now; call it before anything else in the host process, so a
    /// marker left by an earlier update is ignored.
    pub fn arm() -> Self {
        Self::new(UpdateStopBaseline::arm(), UPDATE_STOP_POLL)
    }

    pub fn new(baseline: UpdateStopBaseline, interval: Duration) -> Self {
        Self { baseline, interval }
    }
}

/// What the daemon handed to the host.
pub struct HostInputs {
    pub config: MountHostConfig,
    pub backend: BackendHandle,
    pub cache_root: PathBuf,
}

impl HostInputs {
    pub fn from_session(session: &MountHostSession) -> Self {
        Self {
            config: session.config.clone(),
            backend: Arc::clone(&session.backend),
            cache_root: session.cache_root.clone(),
        }
    }
}

/// Result of the leased part of a run: the teardown and why the host ended.
struct Ended {
    teardown: Result<(), String>,
    exit: HostExit,
}

impl Ended {
    fn failed(detail: String) -> Self {
        Self {
            teardown: Err(detail),
            exit: HostExit::Stopped,
        }
    }
}

/// Runs one drive host to its end. An update stop ends with
/// `Ok(HostExit::UpdateStop)` even when changes stay in the journal: its
/// final status (`Failed` with `MountRecovery::Required`) is reported.
pub fn run(
    inputs: HostInputs,
    control: &dyn HostControl,
    platform: &mut dyn HostPlatform,
    update_stop: &UpdateStopCheck,
) -> Result<HostExit, String> {
    let HostInputs {
        config,
        backend,
        cache_root,
    } = inputs;
    let spool_root = prepare_spool_root(&cache_root).map_err(|_| {
        report_failure(control, "the isolated mount cache directory is unavailable")
    })?;
    let lease = platform
        .acquire_lease(&spool_root, &config.id)
        .map_err(|_| {
            report_failure_with_recovery(
                control,
                "the mounted-drive cache is already in use or its lease is unsafe",
                MountRecovery::Unknown,
            )
        })?;
    let ended = run_leased(
        &config,
        backend,
        &spool_root,
        control,
        platform,
        update_stop,
    );
    // The frontend state holds the last engine references; it and the runtime
    // end before another host may take the cache.
    platform.release_volume();
    platform.finish_runtime(ended.teardown.is_ok());
    drop(lease);
    match ended.exit {
        HostExit::UpdateStop => Ok(HostExit::UpdateStop),
        HostExit::Stopped => ended.teardown.map(|()| HostExit::Stopped),
    }
}

fn run_leased(
    config: &MountHostConfig,
    backend: BackendHandle,
    spool_root: &Path,
    control: &dyn HostControl,
    platform: &mut dyn HostPlatform,
    update_stop: &UpdateStopCheck,
) -> Ended {
    // A project view (`project://`) is never a drive (plan
    // 2026-12-08-project-sync C2): its other devices are read-only Share
    // folders behind a time limit.
    if backend.scheme() == Scheme::Project {
        return Ended::failed(report_failure(
            control,
            "a project view (project://) is never mounted as a drive",
        ));
    }
    let dialect = platform.path_dialect();
    if config.path_dialect != dialect {
        return Ended::failed(report_failure(
            control,
            "the drive host serves other name rules than the configuration requests",
        ));
    }
    let space = match platform.space_probe(spool_root) {
        Ok(space) => space,
        Err(error) => {
            return Ended::failed(report_failure(
                control,
                &format!("cache space probe: {error}"),
            ))
        }
    };
    let runtime = MountRuntimeConfig::new(config.id.clone(), config.mode)
        .with_metadata_policy(config.metadata)
        .with_cache_policy(config.cache)
        .with_runtime_preference(config.runtime_preference)
        .with_path_dialect(dialect);
    // A vault drive (DRV-M7) opens with the sealed storage of its spool key.
    let vault = backend.scheme() == Scheme::Vault;
    let storage = match host_storage::storage_for(control, vault, spool_root, &config.id) {
        Ok(storage) => storage,
        Err(detail) => return Ended::failed(detail),
    };
    let engine = match MountEngine::open_host_cache_with(runtime, backend, spool_root, storage) {
        Ok(engine) => Arc::new(engine.with_cache_space_probe(Arc::clone(&space))),
        Err(_) => {
            return Ended::failed(report_failure_with_recovery(
                control,
                "the mounted-drive cache could not be recovered safely",
                MountRecovery::Unknown,
            ))
        }
    };
    let Ok(local_recovery) = inspect_recovery(&engine) else {
        return Ended::failed(report_failure_with_recovery(
            control,
            "the mounted-drive cache could not report its recovery state",
            MountRecovery::Unknown,
        ));
    };
    if let Err(error) = control.report(MountStatus::Mounting, Some(local_recovery)) {
        return Ended::failed(error);
    }
    if let Err(detail) = platform.select_runtime(spool_root, config) {
        let _ = control.report(
            MountStatus::RuntimeUnavailable {
                detail: detail.clone(),
            },
            None,
        );
        return Ended::failed(detail);
    }
    if let Err(error) = engine.prepare_host_remote() {
        let detail = format!("mounted-drive remote root validation failed: {error}");
        return Ended::failed(report_engine_failure(control, &engine, &detail));
    }
    // G4 ML1: pending uploads resume in the background from here on.
    engine.start_write_back();
    let _write_back = WriteBackStop(&engine);
    if let Err(error) = engine.retry_pending_changes() {
        let detail = format!(
            "cached mounted-drive changes could not be retried safely: {error}; keep the cache and use Retry after connectivity is restored"
        );
        return Ended::failed(report_engine_failure(control, &engine, &detail));
    }
    if let Err(error) = engine.preload_metadata() {
        let detail = format!("mounted-drive root metadata preload failed: {error}");
        return Ended::failed(report_engine_failure(control, &engine, &detail));
    }
    let Ok(reconciled) = inspect_recovery(&engine) else {
        return Ended::failed(report_failure_with_recovery(
            control,
            "the mounted-drive cache could not report its reconciled recovery state",
            MountRecovery::Unknown,
        ));
    };
    if let Err(error) = control.report(MountStatus::Mounting, Some(reconciled)) {
        return Ended::failed(error);
    }
    if let Err(error) = platform.prepare_volume(&engine, config, spool_root) {
        return Ended::failed(match error {
            HostStepError::Plain(detail) => report_failure(control, &detail),
            HostStepError::Engine(detail) => report_engine_failure(control, &engine, &detail),
        });
    }
    // Arm recovery ownership before the frontend may dispatch its first
    // callback. If the volume cannot start, the failure report disarms only
    // after proving that the journal is still clean.
    if let Err(error) = control.report(MountStatus::Mounting, Some(MountRecovery::Unknown)) {
        return Ended::failed(error);
    }
    if let Err(detail) = platform.start_volume() {
        return Ended::failed(report_engine_failure(control, &engine, &detail));
    }
    if let Err(error) = platform.start_background() {
        let detail = format!("mounted-drive metadata refresh could not start: {error}");
        return finish(
            platform,
            control,
            &*engine,
            Some(&detail),
            HostExit::Stopped,
        );
    }
    run_until_stopped_with_capacity(platform, control, &*engine, update_stop, Some(&*space))
}

fn run_until_stopped(
    platform: &mut dyn HostPlatform,
    control: &dyn HostControl,
    engine: &dyn MountFilesystem,
    update_stop: &UpdateStopCheck,
) -> Ended {
    // Device-tree roots have no single cache volume or additive remote quota.
    run_until_stopped_with_capacity(platform, control, engine, update_stop, None)
}

fn run_until_stopped_with_capacity(
    platform: &mut dyn HostPlatform,
    control: &dyn HostControl,
    engine: &dyn MountFilesystem,
    update_stop: &UpdateStopCheck,
    space: Option<&dyn crate::mount::CacheSpaceProbe>,
) -> Ended {
    let Ok(location) = platform.location() else {
        let detail = "the mounted drive lost its letter state";
        return finish(platform, control, engine, Some(detail), HostExit::Stopped);
    };
    let initial_status = match engine.dirty_entries() {
        Ok(entries) => running_status(&location, &entries),
        Err(_) => {
            let detail = "the mounted drive could not inspect its recovery state";
            return finish(platform, control, engine, Some(detail), HostExit::Stopped);
        }
    };
    if control.report(initial_status, None).is_err() {
        let detail = "the mounted drive could not report its running state";
        return finish(platform, control, engine, Some(detail), HostExit::Stopped);
    }
    let mut capacity_report = host_capacity::Reporter::default();
    let mut notification_error_reported = false;
    let mut update_checked = Instant::now();
    loop {
        if let Some(space) = space {
            capacity_report.turn(control, engine, space);
        }
        if control.wait_for_stop(CONTROL_POLL) {
            return finish(platform, control, engine, None, HostExit::Stopped);
        }
        if let Some(ended) = host_storage::lock_turn(platform, control, engine) {
            return ended;
        }
        if update_checked.elapsed() >= update_stop.interval {
            update_checked = Instant::now();
            if update_stop.baseline.requested() {
                return finish(platform, control, engine, None, HostExit::UpdateStop);
            }
        }
        if platform.stop_requested() {
            let detail = "the mounted drive stopped after a callback or control failure";
            return finish(platform, control, engine, Some(detail), HostExit::Stopped);
        }
        match platform.poll_volume() {
            VolumePoll::Running => {}
            VolumePoll::Ended(detail) => {
                return finish(platform, control, engine, Some(detail), HostExit::Stopped)
            }
            // Ejected outside the host (DRV-M4): like an unmount request.
            VolumePoll::Unmounted => {
                return finish(platform, control, engine, None, HostExit::Stopped)
            }
        }
        report_upload_conflicts(control, engine, &location);
        match platform.deliver_changes() {
            Ok(()) => notification_error_reported = false,
            Err(error) if !notification_error_reported => {
                let _ = writeln!(
                    io::stderr().lock(),
                    "mount change delivery deferred: {error}"
                );
                notification_error_reported = true;
            }
            Err(_) => {}
        }
    }
}

fn finish(
    platform: &mut dyn HostPlatform,
    control: &dyn HostControl,
    engine: &dyn MountFilesystem,
    prior_failure: Option<&str>,
    exit: HostExit,
) -> Ended {
    Ended {
        teardown: close_and_finalize(platform, control, engine, prior_failure),
        exit,
    }
}

/// Closes the volume, then reports the final state from the journal: open
/// changes keep the cache for Retry; a clean journal reports `Unmounted`.
fn close_and_finalize(
    platform: &mut dyn HostPlatform,
    control: &dyn HostControl,
    engine: &dyn MountFilesystem,
    prior_failure: Option<&str>,
) -> Result<(), String> {
    let watchdog_ok = platform.shutdown();
    let prior_failure = prior_failure.or((!watchdog_ok)
        .then_some("the mounted drive shutdown watchdog stopped after an internal failure"));
    // Only a frontend that knows the cause better than its poll text sets
    // one (Linux kernel request timeout); every other report is unchanged.
    let cause = platform.failure_cause();
    let prior_failure = cause.as_deref().or(prior_failure);
    // G4 ML1: queued and running uploads end before the journal decides.
    engine.finish_write_back();
    match engine.dirty_entries() {
        Ok(entries) if !entries.is_empty() => Err(report_failure_with_recovery(
            control,
            &match &cause {
                Some(cause) => format!("{cause}; {}", recovery_detail(&entries)),
                None => recovery_detail(&entries),
            },
            MountRecovery::Required,
        )),
        Err(_) => Err(report_failure_with_recovery(
            control,
            "the mounted drive closed, but its recovery journal could not be inspected; keep the mount and use Retry",
            MountRecovery::Unknown,
        )),
        Ok(_) => match prior_failure {
            Some(detail) => Err(report_failure_with_recovery(
                control,
                detail,
                MountRecovery::Clean,
            )),
            None => control
                .report(MountStatus::Unmounted, Some(MountRecovery::Clean))
                .map_err(|_| {
                    "the mounted drive closed, but its final status could not be recorded"
                        .to_string()
                }),
        },
    }
}

#[cfg(test)]
#[path = "host_session_tests.rs"]
mod tests;
