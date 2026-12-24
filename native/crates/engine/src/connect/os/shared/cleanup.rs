//! Headless cleanup after a connection, Direct peer or room was removed:
//! favourites, per-folder preferences and mounts of the scope are removed,
//! sync jobs and vault sites are the user's own work and only reported.
//! Vault sites whose vault lies on the removed endpoint stay entered (with
//! their settings) and are named, since they no longer open (C2.7).
use crate::creds::SavedConnection;

use super::location_prefs::{favorites_path, load_dir_sort, save_dir_sort};
use super::removal_scope::{
    filter_dir_sort_remaining, filter_favorites_remaining, job_references_scope_remaining,
    CleanupReport, MountScope, RemovedEndpointScope,
};

/// Remove favourites, folder preferences and mounts of `scope` and report
/// sync jobs that still reference it. Never fails as a whole: each store
/// reports its own error and the others are still cleaned.
pub fn cleanup_removed_endpoint_state(scope: &RemovedEndpointScope) -> CleanupReport {
    let mut report = CleanupReport::default();
    if scope.prefixes.is_empty() {
        report.orphaned_sync_jobs = Vec::new();
    } else {
        let remaining = if matches!(scope.mounts, MountScope::SavedRemote(_)) {
            crate::creds::load_connections()
        } else {
            Vec::new()
        };
        match remove_favorites(scope, &remaining) {
            Ok(removed) => report.favorites_removed = removed,
            Err(error) => report
                .file_errors
                .push(format!("Favoriten bereinigen: {error}")),
        }
        match remove_dir_sort(scope, &remaining) {
            Ok(removed) => report.dir_sort_removed = removed,
            Err(error) => report
                .file_errors
                .push(format!("Ordner-Einstellungen bereinigen: {error}")),
        }
        report.orphaned_sync_jobs = orphaned_sync_jobs(scope, &remaining);
        match crate::vault::site_locations() {
            Ok(sites) => {
                let labels = vault_sites_on_remaining(&sites, scope, &remaining);
                if !labels.is_empty() {
                    report.file_errors.push(format!(
                        "Tresororte auf dem entfernten Ziel bleiben eingetragen und öffnen nicht mehr: {}",
                        labels.join(", ")
                    ));
                }
            }
            Err(error) => report
                .file_errors
                .push(format!("Tresororte nicht geprüft: {error}")),
        }
    }
    match stop_mounts(scope) {
        Ok(stopped) => report.mounts_stopped = stopped,
        Err(error) => report.mount_error = Some(error),
    }
    report
}

fn remove_favorites(
    scope: &RemovedEndpointScope,
    remaining: &[SavedConnection],
) -> std::io::Result<usize> {
    let path = favorites_path();
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(error) => return Err(error),
    };
    let (kept, removed) = filter_favorites_remaining(&text, scope, remaining);
    if removed > 0 {
        crate::support_dirs::write_private_atomic(&path, kept.join("\n").as_bytes())?;
    }
    Ok(removed)
}

fn remove_dir_sort(
    scope: &RemovedEndpointScope,
    remaining: &[SavedConnection],
) -> std::io::Result<usize> {
    let mut map = load_dir_sort();
    let removed = filter_dir_sort_remaining(&mut map, scope, remaining);
    if removed > 0 {
        save_dir_sort(&map)?;
    }
    Ok(removed)
}

fn stop_mounts(scope: &RemovedEndpointScope) -> Result<usize, String> {
    if scope.mounts == MountScope::None {
        return Ok(0);
    }
    let Some(mounts) = crate::daemon::list_mounts_if_running()? else {
        return Ok(0);
    };
    let mut stopped = 0;
    let mut failures = Vec::new();
    for snapshot in mounts {
        if !scope.matches_mount(&snapshot.config.source) {
            continue;
        }
        match crate::daemon::stop_mount(snapshot.config.id.clone()) {
            Ok(_) => stopped += 1,
            Err(error) => failures.push(format!("{}: {error}", snapshot.config.label)),
        }
    }
    if failures.is_empty() {
        Ok(stopped)
    } else {
        Err(format!(
            "{stopped} getrennt, nicht getrennt: {}",
            failures.join(", ")
        ))
    }
}

fn orphaned_sync_jobs(scope: &RemovedEndpointScope, remaining: &[SavedConnection]) -> Vec<String> {
    let Ok(jobs) = crate::syncjobs::load() else {
        return Vec::new();
    };
    jobs.iter()
        .filter(|job| job_references_scope_remaining(job, scope, remaining))
        .map(|job| job.name.clone())
        .collect()
}

/// Labels of the vault sites (`label`, `location`) whose vault lies inside
/// the removed scope; UNC locations compare with forward slashes.
#[cfg(test)]
pub(super) fn vault_sites_on(
    sites: &[(String, String)],
    scope: &RemovedEndpointScope,
) -> Vec<String> {
    vault_sites_on_remaining(sites, scope, &[])
}

pub(super) fn vault_sites_on_remaining(
    sites: &[(String, String)],
    scope: &RemovedEndpointScope,
    remaining: &[SavedConnection],
) -> Vec<String> {
    sites
        .iter()
        .filter(|(_, location)| {
            scope.matches_unclaimed_key(&location.replace('\\', "/"), remaining)
        })
        .map(|(label, _)| label.clone())
        .collect()
}
