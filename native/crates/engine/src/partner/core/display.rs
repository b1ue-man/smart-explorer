//! What a counterpart may show of the other side (plan C3, Tor 1 B-07,
//! UA-07): no credentials, ports, query parts or physical paths; a local
//! folder of the coordinator by its last name only.
use super::types::Side;
use crate::share::PeerOpenTarget;
use crate::syncjobs::persistence_codec::serialize_kv;
use crate::syncjobs::SyncJob;

/// Names the coordinator knows for places it cannot spell out.
pub struct DisplayNames<'a> {
    pub coordinator: &'a str,
    /// Device name of a Share locator's device.
    pub share_device: &'a dyn Fn(&PeerOpenTarget) -> Option<String>,
    /// Name of a vault by its site.
    pub vault: &'a dyn Fn(&str) -> Option<String>,
}

/// The display of `locator` for another device (C3).
pub fn display_other(locator: &str, names: &DisplayNames<'_>) -> String {
    let locator = locator.trim();
    if let Some(rest) = locator.strip_prefix("vault://") {
        let site = rest.split('/').next().unwrap_or_default();
        let name = (names.vault)(site).unwrap_or_else(|| site.to_string());
        return format!("Tresor „{name}“ auf {}", names.coordinator);
    }
    if let Some((target, path)) = PeerOpenTarget::from_endpoint(locator) {
        let device = (names.share_device)(&target).unwrap_or_else(|| "Share-Gerät".into());
        return format!("{device}: {path}");
    }
    if locator.starts_with("gdrive://") {
        // A Drive path names no account (`masks/core/scope.rs`).
        return locator.to_string();
    }
    if let Some((scheme, rest)) = locator.split_once("://") {
        return remote(scheme, rest);
    }
    if let Some(rest) = locator.strip_prefix("\\\\?\\UNC\\").or_else(|| {
        locator
            .strip_prefix("\\\\")
            .filter(|rest| !rest.starts_with(['?', '.']))
    }) {
        return unc(rest);
    }
    if let Some(rest) = locator.strip_prefix('@') {
        if let Some((name, path)) = rest.split_once(':') {
            return format!("@{name}:/{}", last_name(path));
        }
    }
    let name = last_name(locator);
    let name = if name.is_empty() { locator } else { name };
    format!("Ordner „{name}“ auf {}", names.coordinator)
}

/// The last component of a path in either separator style.
pub fn last_name(path: &str) -> &str {
    path.trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
}

/// `<scheme>://<host>/<path>` without user, password, port, query and
/// fragment.
fn remote(scheme: &str, rest: &str) -> String {
    let rest = rest.split(['?', '#']).next().unwrap_or_default();
    let (authority, path) = match rest.find('/') {
        Some(index) => rest.split_at(index),
        None => (rest, ""),
    };
    let host = authority.rsplit('@').next().unwrap_or_default();
    let host = if host.starts_with('[') {
        host.split_inclusive(']').next().unwrap_or(host)
    } else {
        host.split(':').next().unwrap_or_default()
    };
    format!("{scheme}://{host}{path}")
}

/// `\\server\share\last` for a UNC path below the share (C3).
fn unc(rest: &str) -> String {
    let parts: Vec<&str> = rest
        .split(['\\', '/'])
        .filter(|part| !part.is_empty())
        .collect();
    match parts.as_slice() {
        [] => "\\\\".into(),
        [server] => format!("\\\\{server}"),
        [server, share] => format!("\\\\{server}\\{share}"),
        [server, share, .., last] => format!("\\\\{server}\\{share}\\{last}"),
    }
}

/// The settings text announced to the device of `own_side` (C3): its side
/// as its Share place, the other side by its display, commands emptied.
/// Returns the text and whether the setup has commands.
pub fn announced_settings(
    job: &SyncJob,
    own_side: Side,
    own_place: &str,
    other_display: &str,
) -> (String, bool) {
    let mut shown = job.clone();
    let has_commands = [&job.run_before, &job.run_after, &job.run_cleanup]
        .iter()
        .any(|command| !command.trim().is_empty());
    shown.run_before.clear();
    shown.run_after.clear();
    shown.run_cleanup.clear();
    let (own, other) = match own_side {
        Side::A => (&mut shown.source, &mut shown.target),
        Side::B => (&mut shown.target, &mut shown.source),
    };
    *own = own_place.to_string();
    *other = other_display.to_string();
    (serialize_kv(&shown), has_commands)
}
