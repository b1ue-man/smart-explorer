//! The normal form of a local place (plan C6, B-06), formed by the device
//! the place belongs to: its longest existing ancestor resolved (links,
//! `..`, `project::resolve_existing`), `/` as separator, no trailing
//! separator except at the root, letter case folded where this platform
//! compares names without it (`project::fold_case`). Only the digest of it
//! leaves the device.
use std::path::Path;

use crate::partner::core::pair::place_digest;

/// The normal form of `path` on this device.
pub fn normal_form(path: &Path) -> String {
    normal_text(
        &crate::project::resolve_existing(path).to_string_lossy(),
        crate::project::fold_case(),
    )
}

/// The digest of the local place `path` of device `device_id` (C6).
pub fn local_digest(device_id: &str, path: &Path) -> String {
    place_digest(device_id, &normal_form(path))
}

/// The textual part of `normal_form`: a Windows verbatim prefix
/// (`\\?\C:\`, `\\?\UNC\server\…`) is dropped, separators become `/`.
fn normal_text(resolved: &str, fold: bool) -> String {
    let plain = if let Some(rest) = resolved.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = resolved.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        resolved.to_string()
    };
    let slashed = plain.replace('\\', "/");
    let trimmed = slashed.trim_end_matches('/');
    let text = if trimmed.is_empty() || trimmed.ends_with(':') {
        // The root (`/`, `C:/`) keeps its separator.
        format!("{trimmed}/")
    } else {
        trimmed.to_string()
    };
    if fold {
        text.to_lowercase()
    } else {
        text
    }
}

#[cfg(test)]
pub(crate) fn normal_text_for_tests(resolved: &str, fold: bool) -> String {
    normal_text(resolved, fold)
}
