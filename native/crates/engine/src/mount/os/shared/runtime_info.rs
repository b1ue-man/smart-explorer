//! Shared filesystem-runtime queries delegating to the per-OS adapter
//! selected in `mount/os/mod.rs` (`R2-2-014`).
use super::os::runtime_info_os;
use super::{DriveRuntimeInfo, DriveRuntimeInstallOutcome};

/// Windows mounts drives through Dokany, Linux through FUSE (DRV-M4);
/// Android offers folders through its documents provider instead (DRV-M8).
pub const fn drive_mount_supported() -> bool {
    runtime_info_os::DRIVE_MOUNT_SUPPORTED
}

/// The name of the device-tree drive (DRV-M6): Windows shows it as a volume
/// label (at most 32 characters), Linux as the folder `~/SmartExplorer/Geräte`.
pub fn devices_label() -> &'static str {
    runtime_info_os::DEVICES_LABEL
}

/// Whether the filesystem runtime is installed and usable now (Dokany on
/// Windows, FUSE on Linux); the device tree is switched on by default only
/// then. Nothing is installed or asked for here.
pub fn drive_runtime_ready() -> bool {
    runtime_info_os::drive_runtime_ready()
}

/// What the window shows about the filesystem runtime; `None` when it is
/// ready. While se installs it (install-on-use, Dokany 2.3.1 on Windows,
/// fuse3 on Linux) the progress, after a declined or failed install its
/// reason, otherwise that se installs it at the next mount. Nothing is
/// installed or asked for here.
pub fn drive_runtime_note() -> Option<String> {
    runtime_info_os::drive_runtime_note()
}

/// Whether se installs the filesystem runtime now (install-on-use): a caller
/// that waits for a mount waits for the install too.
pub fn drive_runtime_installing() -> bool {
    runtime_info_os::drive_runtime_installing()
}

pub fn drive_runtime_info() -> Result<DriveRuntimeInfo, String> {
    runtime_info_os::drive_runtime_info()
}

pub fn install_drive_runtime(
    local_msi: Option<&std::path::Path>,
) -> Result<DriveRuntimeInstallOutcome, String> {
    runtime_info_os::install_drive_runtime(local_msi)
}
