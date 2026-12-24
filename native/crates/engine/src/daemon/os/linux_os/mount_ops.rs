//! Linux platform adapters for daemon-managed FUSE virtual drives (`R2-2-014`).
use std::any::Any;
use std::io;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::{Child, ExitStatus};

use crate::mount::os::linux_os::mount_point;
use crate::mount::{MountConfig, MountId, MountSource, PathDialect};

pub(in crate::daemon) const SUPPORTS_MANAGED_MOUNTS: bool = true;
pub(in crate::daemon) const HOST_PATH_DIALECT: PathDialect = PathDialect::Posix;
pub(in crate::daemon) const USES_DRIVE_LETTERS: bool = false;
pub(in crate::daemon) const USES_MOUNT_POINT_DIRECTORY: bool = true;

pub(in crate::daemon) struct PlatformMountChild {
    child: Child,
    mount_point: Option<PathBuf>,
}

impl PlatformMountChild {
    pub(in crate::daemon) fn new(child: Child, mount_point: PathBuf) -> Self {
        Self {
            child,
            mount_point: Some(mount_point),
        }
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

    pub(in crate::daemon) fn on_exit(&mut self) {
        if let Some(mount_point) = self.mount_point.take() {
            super::mount_process::clean_after_host(&mount_point);
        }
    }
}

impl super::mount_host_process::MountHostProcess {
    pub(in crate::daemon) fn capture_linux(
        mut child: Child,
        mount_point: PathBuf,
    ) -> io::Result<Self> {
        let Some(stderr) = child.stderr.take() else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::Error::other("mount host stderr was not captured"));
        };
        Self::capture(PlatformMountChild::new(child, mount_point), stderr)
    }
}

pub(in crate::daemon) fn apply_host_grant_dialect(
    config: &mut super::ipc_protocol::MountHostConfig,
) {
    config.path_dialect = PathDialect::Posix;
}

pub(in crate::daemon) fn assign_mount_folder(
    config: MountConfig,
    existing_folders: &[PathBuf],
) -> Result<(MountConfig, bool), String> {
    let used = |folder: &Path| existing_folders.iter().any(|other| other == folder);
    if let Some(folder) = config.location_directory() {
        if used(folder) {
            return Err(format!(
                "Der Einhängeort {} gehört schon zu einem anderen Laufwerk",
                folder.display()
            ));
        }
        if let Some(refusal) = vault_place_refusal(&config) {
            return Err(refusal);
        }
        return Ok((config, false));
    }
    let root = match config.source {
        MountSource::Vault { .. } => mount_point::vaults_root(),
        _ => mount_point::drives_root(),
    }
    .map_err(|error| format!("Einhängeort: {error}"))?;
    let folder = mount_point::default_location(&root, &config.label, |candidate| {
        used(candidate) || !mount_point::folder_is_free(candidate)
    })
    .map_err(|error| format!("Einhängeort: {error}"))?;
    let config = config
        .with_location_directory(Some(folder))
        .map_err(|error| format!("Einhängeort: {error}"))?;
    Ok((config, true))
}

pub(in crate::daemon) fn spawn_mount_host(
    config: &MountConfig,
    launch_token: &str,
    ipc_addr: SocketAddr,
    cache_root: &Path,
) -> io::Result<super::mount_host_process::MountHostProcess> {
    let folder = config.location_directory().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "das Laufwerk hat keinen Einhängeort",
        )
    })?;
    super::mount_process::spawn(&config.id, launch_token, ipc_addr, cache_root, folder)
}

pub(in crate::daemon) fn audit_pending_state(
    cache_root: &Path,
    id: &MountId,
) -> io::Result<Option<usize>> {
    crate::mount::os::linux_os::audit_pending_state(cache_root, id)
}

pub(in crate::daemon) fn acquire_cache_lease(
    base: &Path,
    id: &MountId,
) -> io::Result<Box<dyn Any + Send>> {
    crate::mount::os::linux_os::CacheLease::acquire(base, id)
        .map(|lease| Box::new(lease) as Box<dyn Any + Send>)
}

pub(in crate::daemon) fn force_unmount_folder_before_abort(folder: Option<&Path>) {
    if let Some(folder) = folder {
        let _ = crate::mount::unmount_drive_folder(folder, true);
    }
}

pub(in crate::daemon) fn vault_place_refusal(config: &MountConfig) -> Option<String> {
    use crate::mount::os::linux_os::mount_point::{place_kind, PlaceKind};
    let folder = config.location_directory()?;
    (matches!(config.source, MountSource::Vault { .. }) && place_kind(folder) != PlaceKind::Vault)
        .then(|| {
            "Tresor-Laufwerke brauchen einen Arbeitsspeicher-Einhängeort unter $XDG_RUNTIME_DIR/smart-explorer/Tresore"
                .to_string()
        })
}
