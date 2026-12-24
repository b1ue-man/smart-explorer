//! Non-desktop (Android) filesystem-runtime queries (`R2-2-014`).
use std::path::Path;

use crate::mount::{DriveRuntimeInfo, DriveRuntimeInstallOutcome};

pub(in crate::mount) const DRIVE_MOUNT_SUPPORTED: bool = false;
pub(in crate::mount) const DEVICES_LABEL: &str = "Geräte";

pub(in crate::mount) fn drive_runtime_ready() -> bool {
    false
}

pub(in crate::mount) fn drive_runtime_note() -> Option<String> {
    None
}

pub(in crate::mount) fn drive_runtime_installing() -> bool {
    false
}

pub(in crate::mount) fn drive_runtime_info() -> Result<DriveRuntimeInfo, String> {
    Err("virtual drive hosts are supported only on Windows (Dokany) and Linux (FUSE)".to_string())
}

pub(in crate::mount) fn install_drive_runtime(
    _local_msi: Option<&Path>,
) -> Result<DriveRuntimeInstallOutcome, String> {
    Err("Dokany kann nur unter Windows installiert werden".to_string())
}
