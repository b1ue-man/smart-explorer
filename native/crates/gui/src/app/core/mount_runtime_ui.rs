use std::time::Instant;

use eframe::egui;

use super::App;

pub(super) fn install_controls(ui: &mut egui::Ui, enabled: bool, link_label: &str) -> bool {
    crate::app::platform_helpers::mount_runtime_install_controls(ui, enabled, link_label)
}

pub(super) fn present_install_outcome(
    app: &mut App,
    outcome: crate::mount::DriveRuntimeInstallOutcome,
) {
    let message = outcome.message();
    if outcome.is_failure() {
        app.error_msg = Some(message);
    } else {
        app.notice = Some((message, Instant::now()));
    }
}
