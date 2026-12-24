#[path = "windows/media_launch.rs"]
mod media_launch;
#[path = "windows/platform.rs"]
mod platform;
#[path = "shared/platform_helpers.rs"]
pub(in crate::app) mod shared_platform_helpers;
#[path = "windows/shell_menus.rs"]
mod shell_menus;
#[path = "windows/viewport_metrics.rs"]
pub(in crate::app) mod viewport_metrics;
#[path = "windows/watchers.rs"]
mod watchers;

pub(in crate::app) use super::viewport_policy::PropertiesSupport;
pub(in crate::app) use platform::*;
pub(in crate::app) use shared_platform_helpers::*;

#[path = "windows/drive_events.rs"]
mod drive_events;
#[path = "windows/drive_inventory.rs"]
mod drive_inventory;
pub use drive_events::start_drive_events;
pub use drive_inventory::{read_drive_capacity, read_drive_inventory};

pub(in crate::app) fn properties_support() -> PropertiesSupport {
    PropertiesSupport::NativeProperties
}

pub(in crate::app) fn local_path_line_ending() -> &'static str {
    "\r\n"
}

pub(in crate::app) fn format_local_path_for_copy(path: &str) -> String {
    path.replace('/', "\\")
}

/// Windows has no X11 window type.
pub(in crate::app) fn indicator_window_type() -> Option<eframe::egui::X11WindowType> {
    None
}

/// UI storage uses slash separators only on Windows; Unix backslashes are names.
pub(in crate::app) fn local_path_text(path: &std::path::Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// Explorer's icon of a local file, folder or shortcut (square RGBA, side).
pub(in crate::app) fn shell_icon_rgba(path: &std::path::Path) -> Option<(u32, Vec<u8>)> {
    crate::screen::os::app_icons::path_icon_rgba(path)
}

/// Windows' stock icon for the first of `names` (freedesktop icon names).
pub(in crate::app) fn named_icon_rgba(names: &[&str]) -> Option<(u32, Vec<u8>)> {
    crate::screen::os::app_icons::named_icon_rgba(names)
}

const DOKANY_RELEASE_URL: &str = "https://github.com/dokan-dev/dokany/releases/tag/v2.3.1.1000";

/// Windows: button that installs the pinned Dokany runtime; `true` when clicked.
pub(in crate::app) fn mount_runtime_install_controls(
    ui: &mut eframe::egui::Ui,
    enabled: bool,
    link_label: &str,
) -> bool {
    let clicked = ui
        .add_enabled(
            enabled,
            eframe::egui::Button::new("Dokany 2.3.1 installieren"),
        )
        .on_hover_text(
            "Laedt ausschliesslich die fest gepinnte offizielle x64-MSI und prueft Groesse, SHA-256 sowie Windows-Signatur vor der Administratorabfrage.",
        )
        .clicked();
    ui.hyperlink_to(link_label, DOKANY_RELEASE_URL);
    clicked
}

/// Opens a mounted drive root in Windows Explorer.
pub(in crate::app) fn show_mounted_drive_location(
    location: &std::path::Path,
) -> Result<(), String> {
    open_local_path(
        &location.to_string_lossy(),
        super::support_paths::OpenMode::Default,
    );
    Ok(())
}

/// Windows unmounts drives by letter through the daemon (`stop_mount`).
pub(in crate::app) fn unmount_mounted_drive_folder(
    _id: &crate::mount::MountId,
    _folder: Option<&std::path::Path>,
) -> Result<bool, String> {
    Ok(false)
}
