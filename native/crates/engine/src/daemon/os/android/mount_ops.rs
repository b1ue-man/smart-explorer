//! Android platform stubs for daemon-managed virtual drives (`R2-2-014`).
//! Android exposes folders through its `DocumentsProvider` rather than a
//! separate mount-host process.
use std::any::Any;
use std::io;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::{Child, ExitStatus};

use crate::mount::{MountConfig, MountId, PathDialect};

pub(in crate::daemon) const SUPPORTS_MANAGED_MOUNTS: bool = false;
pub(in crate::daemon) const HOST_PATH_DIALECT: PathDialect = PathDialect::Posix;
pub(in crate::daemon) const USES_DRIVE_LETTERS: bool = false;
pub(in crate::daemon) const USES_MOUNT_POINT_DIRECTORY: bool = false;

pub(in crate::daemon) struct PlatformMountChild(Child);

impl PlatformMountChild {
    pub(in crate::daemon) fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        self.0.try_wait()
    }

    pub(in crate::daemon) fn kill(&mut self) -> io::Result<()> {
        self.0.kill()
    }

    pub(in crate::daemon) fn wait(&mut self) -> io::Result<ExitStatus> {
        self.0.wait()
    }

    pub(in crate::daemon) fn on_exit(&mut self) {}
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
    _config: &MountConfig,
    _launch_token: &str,
    _ipc_addr: SocketAddr,
    _cache_root: &Path,
) -> io::Result<super::mount_host_process::MountHostProcess> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "unsupported platform: Virtuelle Laufwerke werden nur unter Windows und Linux unterstuetzt",
    ))
}

pub(in crate::daemon) fn audit_pending_state(
    _cache_root: &Path,
    _id: &MountId,
) -> io::Result<Option<usize>> {
    Ok(None)
}

pub(in crate::daemon) fn acquire_cache_lease(
    base: &Path,
    id: &MountId,
) -> io::Result<Box<dyn Any + Send>> {
    crate::mount::os::linux_os::CacheLease::acquire(base, id)
        .map(|lease| Box::new(lease) as Box<dyn Any + Send>)
}

pub(in crate::daemon) fn force_unmount_folder_before_abort(_folder: Option<&Path>) {}

#[allow(dead_code)]
pub(in crate::daemon) fn vault_place_refusal(_config: &MountConfig) -> Option<String> {
    None
}
