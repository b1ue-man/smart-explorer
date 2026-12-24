//! Windows platform adapters for daemon-managed virtual drives (`R2-2-014`).
use std::any::Any;
use std::io;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::ExitStatus;

use crate::mount::{MountConfig, MountId, PathDialect};

pub(in crate::daemon) const SUPPORTS_MANAGED_MOUNTS: bool = true;
pub(in crate::daemon) const HOST_PATH_DIALECT: PathDialect = PathDialect::Windows;
pub(in crate::daemon) const USES_DRIVE_LETTERS: bool = true;
pub(in crate::daemon) const USES_MOUNT_POINT_DIRECTORY: bool = false;

pub(in crate::daemon) struct PlatformMountChild {
    child: super::mount_job::MountHostChild,
    _job: super::mount_job::MountHostJob,
}

impl PlatformMountChild {
    pub(in crate::daemon) fn new(
        child: super::mount_job::MountHostChild,
        job: super::mount_job::MountHostJob,
    ) -> Self {
        Self { child, _job: job }
    }

    pub(in crate::daemon) fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        self.child.try_wait()
    }

    pub(in crate::daemon) fn kill(&mut self) -> io::Result<()> {
        self.child.kill()
    }

    pub(in crate::daemon) fn wait(&mut self) -> io::Result<ExitStatus> {
        self.child.wait()
    }

    pub(in crate::daemon) fn on_exit(&mut self) {}
}

impl super::mount_host_process::MountHostProcess {
    pub(in crate::daemon) fn capture_piped_stderr(
        child: super::mount_job::MountHostChild,
        stderr: std::fs::File,
        job: super::mount_job::MountHostJob,
    ) -> io::Result<Self> {
        Self::capture(PlatformMountChild::new(child, job), stderr)
    }
}

pub(in crate::daemon) fn apply_host_grant_dialect(
    _config: &mut super::ipc_protocol::MountHostConfig,
) {
}

pub(in crate::daemon) fn assign_mount_folder(
    config: MountConfig,
    _existing_folders: &[PathBuf],
) -> Result<(MountConfig, bool), String> {
    Ok((config, false))
}

pub(in crate::daemon) fn spawn_mount_host(
    config: &MountConfig,
    launch_token: &str,
    ipc_addr: SocketAddr,
    cache_root: &Path,
) -> io::Result<super::mount_host_process::MountHostProcess> {
    super::mount_process::spawn(&config.id, launch_token, ipc_addr, cache_root)
}

pub(in crate::daemon) fn audit_pending_state(
    cache_root: &Path,
    id: &MountId,
) -> io::Result<Option<usize>> {
    crate::mount::os::windows::audit_pending_state(cache_root, id)
}

pub(in crate::daemon) fn acquire_cache_lease(
    base: &Path,
    id: &MountId,
) -> io::Result<Box<dyn Any + Send>> {
    crate::mount::os::windows::CacheLease::acquire(base, id)
        .map(|lease| Box::new(lease) as Box<dyn Any + Send>)
}

pub(in crate::daemon) fn force_unmount_folder_before_abort(_folder: Option<&Path>) {}

#[allow(dead_code)]
pub(in crate::daemon) fn vault_place_refusal(_config: &MountConfig) -> Option<String> {
    None
}
