//! No absolute coordinates on Wayland. X11 monitor extents are not _NET_WORKAREA:
//! in both cases leave placement to the WM and use the actual egui client.
use crate::app::viewport_policy::NativeMetrics;
use eframe::egui;

pub(in crate::app) fn bind(_cc: &eframe::CreationContext<'_>) {}

pub(in crate::app) fn sample(_ctx: &egui::Context, _outer_px: Option<egui::Rect>) -> NativeMetrics {
    NativeMetrics::default()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Backend {
    X11,
    Wayland,
}

/// Mirrors winit 0.30.13 platform_impl/linux: an EventLoopBuilder override,
/// then non-empty Unicode Wayland display or socket, then X11. A desktop
/// session label alone is not evidence (Xwayland also sets it).
fn backend(
    forced: Option<Backend>,
    wayland_display: Option<&str>,
    wayland_socket: Option<&str>,
    display: Option<&str>,
) -> Option<Backend> {
    let present = |name: &str| !name.is_empty();
    if forced.is_some() {
        forced
    } else if wayland_display.is_some_and(present) || wayland_socket.is_some_and(present) {
        Some(Backend::Wayland)
    } else if display.is_some_and(present) {
        Some(Backend::X11)
    } else {
        None
    }
}

pub(in crate::app) fn main_window_id() -> Option<&'static str> {
    // run_gui uses NativeOptions::default() without a forced event loop.
    // Read before event loop creation: the Wayland client can consume WAYLAND_SOCKET.
    let selected = backend(
        None,
        std::env::var("WAYLAND_DISPLAY").ok().as_deref(),
        std::env::var("WAYLAND_SOCKET").ok().as_deref(),
        std::env::var("DISPLAY").ok().as_deref(),
    );
    main_id_for(selected)
}

fn main_id_for(selected: Option<Backend>) -> Option<&'static str> {
    (selected == Some(Backend::Wayland)).then_some("smart-explorer")
}

#[test]
fn g_desk_6_wayland_name_follows_explicit_backend_then_socket_and_display() {
    let wayland = Some("smart-explorer");
    let display = Some(":0");
    let wl = Some("wayland-0");
    assert_eq!(main_id_for(backend(None, wl, None, display)), wayland);
    assert_eq!(main_id_for(backend(None, Some(""), Some("8"), display)), wayland);
    assert_eq!(main_id_for(backend(Some(Backend::Wayland), None, None, display)), wayland);
    // No with_name: the existing WM_CLASS and RESOURCE_NAME survive.
    assert_eq!(main_id_for(backend(Some(Backend::X11), wl, Some("3"), display)), None);
    assert_eq!(main_id_for(backend(None, Some(""), Some(""), display)), None);
    assert_eq!(main_id_for(backend(None, None, None, None)), None);
}

#[test]
fn g_desk_6_linux_inline_properties_and_literal_paths() {
    assert_eq!(super::properties_support(), super::PropertiesSupport::InlineProperties);
    assert_eq!(super::local_path_line_ending(), "\n");
    let name = r"/tmp/Datei\mit Rückstrich";
    assert_eq!(super::format_local_path_for_copy(name), name);
}
