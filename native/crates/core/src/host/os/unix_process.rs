//! Non-Windows no-op counterparts of the Windows console-hiding helpers.
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn hide_console(_command: &mut Command) {}

pub fn windows_gui_sibling(_exe: &Path) -> Option<PathBuf> {
    None
}
