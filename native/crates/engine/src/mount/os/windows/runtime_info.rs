//! Windows (Dokany) filesystem-runtime queries (`R2-2-014`).
use std::path::Path;

use crate::mount::{DriveRuntimeInfo, DriveRuntimeInstallOutcome};

pub(in crate::mount) const DRIVE_MOUNT_SUPPORTED: bool = true;
pub(in crate::mount) const DEVICES_LABEL: &str = "Smart Explorer Geräte";

pub(in crate::mount) fn drive_runtime_ready() -> bool {
    drive_runtime_info().is_ok()
}

pub(in crate::mount) fn drive_runtime_note() -> Option<String> {
    super::windows::runtime_note()
}

pub(in crate::mount) fn drive_runtime_installing() -> bool {
    super::windows::runtime_installing()
}

pub(in crate::mount) fn drive_runtime_info() -> Result<DriveRuntimeInfo, String> {
    let info = super::windows::preflight_runtime().map_err(|error| error.to_string())?;
    Ok(DriveRuntimeInfo {
        required_api: info.required_library_api,
        required_library_api: info.required_library_api,
        library_api: info.library_api,
        driver_api: info.driver_protocol,
        required_driver_protocol: info.required_driver_protocol,
        driver_protocol: info.driver_protocol,
    })
}

pub(in crate::mount) fn install_drive_runtime(
    local_msi: Option<&Path>,
) -> Result<DriveRuntimeInstallOutcome, String> {
    super::windows::install_runtime(local_msi)
}
