//! Pre-creation folder validation and protection-overlap checks extracted from
//! `members.rs` (plan T1-05, T1-18, R2-A): verifies name, absolute path without
//! `..`, local duplicates, and overlap with locally/system-protected projects
//! or control planes BEFORE `create_dir_all` or publishing `project.json`.
use std::path::{Component, Path};

use super::super::env::Env;
use super::super::path_id::{self, ResolveOutcome};
use super::super::protect::{check_control_plane, load_snapshot_with, load_system_protection};
use super::super::store::{relative_below, resolve_existing};
use crate::project::core::protect::AccessReach;

/// Validates `folder`, checks duplicates and protected-project overlaps BEFORE
/// creating the directory, then creates `folder` if missing.
pub(in crate::project) fn prepare_new_folder(
    env: &Env,
    name: &str,
    folder: &str,
) -> Result<String, String> {
    let normalized = validate_folder_path(folder)?;
    refuse_taken(env, name, &normalized)?;
    refuse_protected_overlap(env, &normalized)?;
    let path = Path::new(&normalized);
    std::fs::create_dir_all(path).map_err(|error| {
        format!("Projektordner {normalized} nicht anlegbar: {error} – Pfad und Rechte prüfen.")
    })?;
    if !path.is_dir() {
        return Err(format!(
            "{normalized} ist kein Ordner – einen Ordner angeben."
        ));
    }
    Ok(normalized)
}

/// Validates that `folder` is an absolute path without `..` and trims trailing separators.
pub(super) fn validate_folder_path(folder: &str) -> Result<String, String> {
    let trimmed = folder.trim();
    let path = Path::new(trimmed);
    if trimmed.is_empty() || !path.is_absolute() {
        return Err(format!(
            "Der Projektordner `{folder}` ist kein absoluter Pfad – den vollständigen Pfad angeben."
        ));
    }
    if path.components().any(|part| part == Component::ParentDir) {
        return Err(format!(
            "Der Projektordner `{folder}` enthält `..` – den Pfad ohne `..` angeben."
        ));
    }
    let shown = trimmed.trim_end_matches(['/', '\\']);
    Ok(if shown.is_empty() || shown.ends_with(':') {
        trimmed.to_owned()
    } else {
        shown.to_owned()
    })
}

/// Refuses a project name or folder this device already uses.
pub(super) fn refuse_taken(env: &Env, name: &str, root: &str) -> Result<(), String> {
    let load = env
        .store
        .load()
        .map_err(|error| format!("Projektliste: {error}"))?;
    let wanted = resolve_existing(Path::new(root));
    for other in &load.projects {
        if other.name.to_lowercase() == name.to_lowercase() {
            return Err(format!(
                "Ein Projekt `{}` gibt es auf diesem Gerät schon – einen anderen Namen wählen oder `project leave {}`.",
                other.name, other.name
            ));
        }
        let other_root = resolve_existing(Path::new(&other.root));
        if relative_below(&other_root, &wanted).is_some_and(|rest| rest.is_empty()) {
            return Err(format!(
                "Der Ordner {root} gehört schon zu Projekt `{}` – einen anderen Ordner angeben.",
                other.name
            ));
        }
    }
    Ok(())
}

/// Refuses registering a new project overlapping an existing protected area
/// (local or system-wide) or a control-plane path, preventing a substitute
/// project from being created over a protected folder (plan T1-05, R2-A).
pub(super) fn refuse_protected_overlap(env: &Env, root: &str) -> Result<(), String> {
    let snapshot = load_snapshot_with(&env.store, load_system_protection());
    if let Some(reason) = snapshot.unreadable_reason() {
        return Err(format!(
            "Smart Explorer Projektschutz (fail-closed): {reason} – Projektanlage für `{root}` verweigert."
        ));
    }
    if !snapshot.is_enforcing() {
        return Ok(());
    }
    let path = Path::new(root);
    check_control_plane(path, AccessReach::Tree)?;
    let forms = match path_id::resolve_absolute(path) {
        ResolveOutcome::Resolved(r) => r.forms(),
        ResolveOutcome::Unresolved { reason, .. } => {
            return Err(format!(
                "Smart Explorer Projektschutz: Projektordner `{root}` nicht sicher auflösbar ({reason})."
            ));
        }
    };
    if let Some(area) = snapshot
        .matching_areas(&forms, AccessReach::Tree, None)
        .into_iter()
        .next()
    {
        return Err(format!(
            "Smart Explorer Projektschutz: Der Ordner `{root}` überlappt mit dem geschützten Projekt `{}` (`{}`, Modus `{}`) – ein Ersatzprojekt über einem geschützten Ordner ist unzulässig.",
            area.name,
            area.root,
            area.mode.label()
        ));
    }
    Ok(())
}
