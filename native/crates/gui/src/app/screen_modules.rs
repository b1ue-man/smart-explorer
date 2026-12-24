//! Desktop-app files of strand S4 (screen, plan 2026-10-17 „Rechte, se
//! Desktop, Tresore“). `app/mod.rs` declares this module once; later S4
//! packages declare their app files here instead of in `app/mod.rs`.

// SCR-M2: tab 9 „Bildschirm“ of „Geräte & Freigaben“.
#[path = "core/share_screen_tab_ui.rs"]
pub mod share_screen_tab_ui;
// SCR-M3: section „Kodierung“ of the screen tab (codec list, OpenH264).
#[path = "core/share_screen_codec_ui.rs"]
pub mod share_screen_codec_ui;
// SCR-M5: forget the stored Wayland screen grant (Linux).
#[cfg(target_os = "linux")]
#[path = "core/share_screen_portal_ui.rs"]
pub mod share_screen_portal_ui;

#[cfg(target_os = "linux")]
pub(in crate::app) fn ui_screen_portal_section(ui: &mut eframe::egui::Ui) {
    share_screen_portal_ui::ui(ui);
}

#[cfg(not(target_os = "linux"))]
pub(in crate::app) fn ui_screen_portal_section(_ui: &mut eframe::egui::Ui) {}

// SCR-M7: the desktop viewer and the group view (`--screen-view`,
// `--screen-grid`, V5); the pages of „Geräte & Freigaben“ start it through
// `screen_launch`.
#[path = "core/screen_decode_local.rs"]
mod screen_decode_local;
#[path = "core/screen_decode_thread.rs"]
mod screen_decode_thread;
#[path = "core/screen_devices.rs"]
mod screen_devices;
// Plan 2026-11-17 P8: Direct3D 11 display of FFmpeg's D3D11VA pictures.
#[path = "core/screen_direct.rs"]
mod screen_direct;
#[path = "core/screen_direct_layout.rs"]
mod screen_direct_layout;
#[path = "core/screen_input_keys.rs"]
mod screen_input_keys;
#[path = "core/screen_input_map.rs"]
mod screen_input_map;
#[path = "core/screen_launch.rs"]
pub mod screen_launch;
pub use screen_launch::{run_screen_grid, run_screen_view};
#[path = "core/screen_chain_window.rs"]
mod screen_chain_window;
#[path = "core/screen_icon_requests.rs"]
mod screen_icon_requests;
#[path = "core/screen_icons.rs"]
mod screen_icons;
#[path = "core/screen_pool.rs"]
mod screen_pool;
// „Ton“ of the viewer (plan 2026-11-17 P9); public for `se screen view
// --audio` and the MCP tool `screen`.
#[path = "core/screen_audio.rs"]
pub mod screen_audio;
// „Übertragung“ and the measured „Datenrate“ (user 2026-11-25); public for
// `se screen view --transport` and the MCP tool `screen`.
#[path = "core/screen_delivery.rs"]
pub mod screen_delivery;
// Public for `se screen view --max-rate` (plan 2026-11-14 „Bildkette“ B-09).
#[path = "core/screen_prefs.rs"]
pub mod screen_prefs;
#[path = "core/screen_presented.rs"]
mod screen_presented;
#[path = "core/screen_refresh.rs"]
mod screen_refresh;
#[path = "core/screen_render_caps.rs"]
pub mod screen_render_caps;
#[path = "core/screen_scaling.rs"]
mod screen_scaling;
#[path = "core/screen_session.rs"]
mod screen_session;
#[path = "core/screen_stats_chain.rs"]
mod screen_stats_chain;
#[path = "core/screen_stats_overlay.rs"]
mod screen_stats_overlay;
#[path = "core/screen_target.rs"]
pub mod screen_target;
#[path = "core/screen_texts.rs"]
mod screen_texts;
#[path = "core/screen_texture_cpu.rs"]
mod screen_texture_cpu;
#[path = "core/screen_tile_face.rs"]
mod screen_tile_face;
#[path = "core/screen_tile_grid.rs"]
mod screen_tile_grid;
#[path = "core/screen_toolbar_ui.rs"]
mod screen_toolbar_ui;
#[path = "core/screen_view_widget.rs"]
mod screen_view_widget;
#[path = "core/screen_viewer_app.rs"]
mod screen_viewer_app;
#[path = "core/screen_viewer_view.rs"]
mod screen_viewer_view;
#[path = "core/screen_viewport.rs"]
mod screen_viewport;
#[path = "core/screen_visibility.rs"]
mod screen_visibility;
#[path = "os/shared/screen_visibility.rs"]
mod screen_visibility_shared;
#[cfg(windows)]
#[path = "os/windows/screen_visibility.rs"]
mod screen_visibility_os;
#[cfg(target_os = "linux")]
#[path = "os/linux_os/screen_visibility.rs"]
mod screen_visibility_os;

/// Platform facts for the portable viewer `core/` modules (kept out of `core/`, AGENTS.md).
pub(in crate::app) const DIRECT_D3D11_SUPPORTED: bool = cfg!(windows);
pub(in crate::app) const SCREEN_OUTPUT_CHOICE_SUPPORTED: bool = cfg!(windows);
pub(in crate::app) const INSERT_DELETE_CLIPBOARD_KEYS: bool = cfg!(windows);

#[cfg(windows)]
#[path = "os/windows/screen_d3d11_present.rs"]
mod screen_direct_os;
#[cfg(not(windows))]
mod screen_direct_os {
    pub struct Surface;
    impl Surface {
        pub fn new() -> std::io::Result<Self> {
            Err(std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "Direct3D 11 exists on Windows only",
            ))
        }
        pub fn presenter(&self) -> std::sync::Arc<dyn super::screen_direct::DirectPresenter> {
            unreachable!("no surface is ever made here")
        }
        pub fn update(
            &mut self,
            _parent: usize,
            _placement: Option<(&super::screen_direct_layout::DirectGeometry, bool)>,
        ) -> std::io::Result<()> {
            Ok(())
        }
    }
}

#[cfg(windows)]
#[path = "os/windows/screen_keyboard.rs"]
mod screen_keyboard_os;
#[cfg(target_os = "linux")]
#[path = "os/linux_os/screen_keyboard.rs"]
mod screen_keyboard_os;
#[cfg(not(any(windows, target_os = "linux")))]
mod screen_keyboard_os {
    pub fn held(_key: eframe::egui::Key) -> bool {
        false
    }
    pub fn paste_keys_held(_ctrl: bool, _shift: bool) -> bool {
        false
    }
    pub fn ctrl_alt_text(_physical: eframe::egui::Key, _shift: bool) -> Option<String> {
        None
    }
}

#[cfg(windows)]
#[path = "os/windows/screen_refresh.rs"]
mod screen_refresh_os;
#[cfg(target_os = "linux")]
#[path = "os/linux_os/screen_refresh.rs"]
mod screen_refresh_os;
#[cfg(not(any(windows, target_os = "linux")))]
mod screen_refresh_os {
    pub fn refresh_millihertz() -> Option<u32> {
        None
    }
}

#[cfg(windows)]
#[path = "os/windows/screen_glow_loader.rs"]
mod screen_glow_os;
#[cfg(target_os = "linux")]
#[path = "os/linux_os/screen_glow_loader.rs"]
mod screen_glow_os;
#[path = "core/screen_wgpu_yuv.rs"]
mod screen_wgpu_yuv;

#[cfg(test)]
#[path = "core/screen_viewer_fake.rs"]
mod screen_viewer_fake;
#[cfg(test)]
#[path = "core/screen_viewer_hang_task_tests.rs"]
mod screen_viewer_hang_task_tests;
#[cfg(test)]
#[path = "core/screen_viewer_misc_tests.rs"]
mod screen_viewer_misc_tests;
#[cfg(test)]
#[path = "core/screen_viewer_tests.rs"]
mod screen_viewer_tests;

#[path = "core/screen_decode_run.rs"]
mod screen_decode_run;
#[path = "core/screen_present.rs"]
mod screen_present;
#[path = "core/screen_render_app.rs"]
pub mod screen_render_app;
#[path = "core/screen_render_glow.rs"]
mod screen_render_glow;
#[path = "core/screen_render_owner.rs"]
mod screen_render_owner;
#[path = "core/screen_render_upload.rs"]
mod screen_render_upload;
#[path = "core/screen_render_wgpu.rs"]
mod screen_render_wgpu;
#[path = "core/screen_render_yuv.rs"]
mod screen_render_yuv;
#[path = "core/screen_session_backend.rs"]
mod screen_session_backend;
#[path = "core/screen_texture_worker.rs"]
mod screen_texture_worker;

#[path = "core/screen_image_memory.rs"]
mod screen_image_memory;
#[path = "core/screen_render_cpu.rs"]
mod screen_render_cpu;

#[path = "core/screen_view_widget_render.rs"]
mod screen_view_widget_render;
// Plan 2026-11-14 P6: the host's pointer as an overlay over the picture.
#[path = "core/screen_cursor.rs"]
mod screen_cursor;

// Family and login viewers share the private screen state and renderer owners.
#[path = "core/family_viewer.rs"]
pub(super) mod family_viewer;
#[path = "core/family_viewer_events.rs"]
pub(super) mod family_viewer_events;
#[path = "core/family_viewer_session.rs"]
pub(super) mod family_viewer_session;
#[path = "core/login_viewer.rs"]
pub mod login_viewer;
