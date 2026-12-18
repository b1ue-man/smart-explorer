//! Desktop GUI modules for Quick Share (`gui/src/app/mod.rs` includes this once).

#[path = "quickshare_state.rs"]
pub(in crate::app) mod quickshare_state;
#[path = "quickshare_ui.rs"]
mod quickshare_ui;
#[path = "quickshare_send_dialog.rs"]
mod quickshare_send_dialog;
#[cfg(test)]
#[path = "quickshare_ui_tests.rs"]
mod quickshare_ui_tests;
