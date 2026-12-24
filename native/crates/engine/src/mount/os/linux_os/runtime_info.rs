//! Linux (FUSE3) filesystem-runtime queries (`R2-2-014`).
use std::path::Path;

use crate::mount::{DriveRuntimeInfo, DriveRuntimeInstallOutcome};

pub(in crate::mount) const DRIVE_MOUNT_SUPPORTED: bool = true;
pub(in crate::mount) const DEVICES_LABEL: &str = "Geräte";

pub(in crate::mount) fn drive_runtime_ready() -> bool {
    super::linux_os::fuse_runtime_report(false).ready
}

pub(in crate::mount) fn drive_runtime_note() -> Option<String> {
    super::linux_os::fuse_runtime_note()
}

pub(in crate::mount) fn drive_runtime_installing() -> bool {
    super::linux_os::fuse_installing()
}

pub(in crate::mount) fn drive_runtime_info() -> Result<DriveRuntimeInfo, String> {
    Err(
        "Dokany-Versionsdomaenen gelten nur unter Windows; virtuelle Laufwerke unter Linux nutzen FUSE (fuse_runtime_report)"
            .to_string(),
    )
}

pub(in crate::mount) fn install_drive_runtime(
    _local_msi: Option<&Path>,
) -> Result<DriveRuntimeInstallOutcome, String> {
    Err("Dokany kann nur unter Windows installiert werden".to_string())
}
