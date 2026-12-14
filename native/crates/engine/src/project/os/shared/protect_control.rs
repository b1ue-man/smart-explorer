//! Control-plane derivation, direct-access enforcement and account-/ID-bound
//! view authorization for project folder protection (split from `protect.rs`).
#[path = "protect_control_glob.rs"]
mod glob;

pub use glob::check_control_plane_glob;
pub(in crate::project::os) use glob::{glob_static_dir, resolve_glob_forms};

use std::path::{Path, PathBuf};

use super::agent;
use super::path_id::{self, ResolveOutcome};
use super::protect::{refusal_text, same_root, ProtectionSnapshot};
use crate::project::core::protect::{
    lexical_overlaps, lexical_within, AccessKind, AccessReach, ProtectedArea,
    EXTRA_HOOK_CONFIG_TAILS,
};
use crate::project::core::types::ProjectProtection;
use crate::project::os::platform;

/// Real control-plane paths derived directly from the platform adapters (plan R2-B,
/// Tor 2 T2-04: covers BOTH agent-view metadata `<AD>/agent-views` AND sibling
/// work trees `smart_explorer-views`).
pub fn control_planes() -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = Vec::new();
    if let Some(sys_file) = platform::system_protected_path() {
        if let Some(parent) = sys_file.parent() {
            paths.push(parent.to_path_buf());
        }
        paths.push(sys_file);
    }
    if let Some(lock_file) = platform::system_lock_path() {
        paths.push(lock_file);
    }
    let app = crate::support_dirs::app_data_dir();
    paths.push(app.join("projects"));
    paths.push(agent::views_meta_root());
    paths.push(agent::views_work_root());
    paths.extend(crate::masks::installation_paths());
    paths.extend(crate::masks::host_managed_dirs());

    let home = crate::support_dirs::home_dir();
    if let Some(claude_dir) = env_path("CLAUDE_CONFIG_DIR") {
        for f in [
            "settings.json",
            "settings.local.json",
            "hooks.json",
            ".claude.json",
        ] {
            paths.push(claude_dir.join(f));
        }
    } else if let Some(h) = &home {
        for f in ["settings.json", "settings.local.json", "hooks.json"] {
            paths.push(h.join(".claude").join(f));
        }
    }
    if let Some(h) = &home {
        paths.push(h.join(".claude.json"));
    }
    if let Some(codex_dir) = env_path("CODEX_HOME") {
        for f in ["config.toml", "hooks.json", "requirements.toml"] {
            paths.push(codex_dir.join(f));
        }
    } else if let Some(h) = &home {
        for f in ["config.toml", "hooks.json", "requirements.toml"] {
            paths.push(h.join(".codex").join(f));
        }
    }
    if let Some(h) = &home {
        paths.push(h.join(".gemini").join("config").join("hooks.json"));
        // Precautionary protection (not treated as an AGY hook install proof).
        paths.push(h.join(".gemini").join("config").join("config.json"));
    }
    paths.sort();
    paths.dedup();
    paths
}

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// Checks whether a local target touches any project-protection control plane.
pub fn check_control_plane(target: &Path, reach: AccessReach) -> Result<(), String> {
    check_control_plane_for(target, reach, None)
}

/// Like [`check_control_plane`], but when `exempt_view_work_dir` is `Some(dir)`
/// strictly inside `agent::views_work_root()` and EVERY resolved form of `target`
/// lies strictly inside `dir`, skips ONLY the `views_work_root()` parent rule.
/// View metadata (`agent::views_meta_root()`) is NEVER exempted (Tor 2 T2-04).
pub fn check_control_plane_for(
    target: &Path,
    reach: AccessReach,
    exempt_view_work_dir: Option<&Path>,
) -> Result<(), String> {
    let outcome = path_id::resolve_absolute(target);
    let forms = match &outcome {
        ResolveOutcome::Resolved(r) => r.forms(),
        ResolveOutcome::Unresolved { reason, .. } => {
            return Err(format!(
                "Smart Explorer Projektschutz: Pfad `{}` nicht sicher auflösbar ({reason}).",
                target.display()
            ));
        }
    };
    let fold = platform::fold_case();
    let views_work_root = agent::views_work_root();
    let in_own_view = forms_inside_own_view(&forms, exempt_view_work_dir, &views_work_root, fold);
    for cp in control_planes() {
        if in_own_view && cp == views_work_root {
            continue;
        }
        let cp_resolved = path_id::plain_path(&path_id::resolve_best_effort(&cp))
            .to_string_lossy()
            .into_owned();
        let cp_lex = path_id::plain_path(&cp).to_string_lossy().into_owned();
        for f in &forms {
            if lexical_overlaps(f, &cp_lex, reach, fold)
                || lexical_overlaps(f, &cp_resolved, reach, fold)
            {
                return Err(format!(
                    "Smart Explorer Projektschutz: Zugriff auf geschützte Steuerdatei/Konfiguration `{}` ({}) ist bei aktivem Projektschutz verweigert.",
                    target.display(),
                    cp.display()
                ));
            }
        }
    }
    check_workspace_hook_tails(&forms, reach, fold, &target.display().to_string())
}

pub(super) fn forms_inside_own_view(
    forms: &[String],
    exempt_view_work_dir: Option<&Path>,
    views_work_root: &Path,
    fold: bool,
) -> bool {
    let Some(dir) = exempt_view_work_dir else {
        return false;
    };
    if forms.is_empty() {
        return false;
    }
    let work_canon = path_id::plain_path(&path_id::resolve_best_effort(views_work_root))
        .to_string_lossy()
        .into_owned();
    let dir_resolved = match path_id::resolve_absolute(dir) {
        ResolveOutcome::Resolved(r) => r,
        ResolveOutcome::Unresolved { .. } => return false,
    };
    let dir_canon = path_id::plain_path(&dir_resolved.canonical)
        .to_string_lossy()
        .into_owned();
    let dir_lex = path_id::plain_path(&dir_resolved.lexical)
        .to_string_lossy()
        .into_owned();
    if !lexical_within(&dir_canon, &work_canon, fold) || same_root(&dir_canon, &work_canon, fold) {
        return false;
    }
    forms
        .iter()
        .all(|f| lexical_within(f, &dir_canon, fold) || lexical_within(f, &dir_lex, fold))
}

pub(super) fn all_hook_tails() -> impl Iterator<Item = &'static str> {
    crate::masks::host_setting_tails()
        .iter()
        .chain(EXTRA_HOOK_CONFIG_TAILS.iter())
        .copied()
}

pub(super) fn tail_dir_prefixes(tail: &str) -> Vec<&str> {
    let mut out = Vec::new();
    for (idx, ch) in tail.char_indices() {
        if ch == '/' && idx > 0 {
            out.push(&tail[..idx]);
        }
    }
    out
}

fn check_workspace_hook_tails(
    forms: &[String],
    reach: AccessReach,
    fold: bool,
    display_target: &str,
) -> Result<(), String> {
    for f in forms {
        let unified = if fold {
            f.replace('\\', "/").to_lowercase()
        } else {
            f.clone()
        };
        let norm = unified.trim_end_matches('/');
        for tail in all_hook_tails() {
            let tail_cmp = if fold {
                tail.to_lowercase()
            } else {
                tail.to_string()
            };
            if norm.ends_with(&format!("/{tail_cmp}")) || norm == tail_cmp {
                return Err(format!(
                    "Smart Explorer Projektschutz: Zugriff auf Agenten-Konfigurationsdatei `{tail}` ({display_target}) ist bei aktivem Projektschutz verweigert."
                ));
            }
            if reach == AccessReach::Tree {
                for prefix in tail_dir_prefixes(&tail_cmp) {
                    if norm.ends_with(&format!("/{prefix}")) || norm == prefix {
                        return Err(format!(
                            "Smart Explorer Projektschutz: Rekursive Änderung des Agenten-Konfigurationsordners `{prefix}` ({display_target}) ist bei aktivem Projektschutz verweigert."
                        ));
                    }
                }
                if Path::new(f).join(tail).symlink_metadata().is_ok() {
                    return Err(format!(
                        "Smart Explorer Projektschutz: Rekursive Änderung von `{display_target}` würde Agenten-Konfigurationsdatei `{tail}` erfassen."
                    ));
                }
            }
        }
    }
    Ok(())
}

pub(super) fn norm_sep(text: &str, fold: bool) -> String {
    if fold {
        text.replace('\\', "/")
    } else {
        text.to_string()
    }
}

/// Verifies whether `view_project_id` + current OS account is authorized to
/// open, resume, or publish (`view_merge`) to `path` under `snapshot`
/// (plan R2-A, Tor 2 T2-11: verifies EVERY matching protected area!).
pub fn check_view_authorization(
    snapshot: &ProtectionSnapshot,
    view_project_id: &str,
    view_project_root: &Path,
    target_path: &Path,
    require_target_inside: bool,
) -> Result<(), String> {
    if let Some(reason) = snapshot.unreadable_reason() {
        return Err(format!(
            "Smart Explorer Projektschutz (fail-closed): {reason} – Sichtoperation verweigert."
        ));
    }
    if snapshot.is_enforcing() {
        check_control_plane(target_path, AccessReach::Entry)?;
    }
    let fold = platform::fold_case();
    let view_resolved = match path_id::resolve_absolute(view_project_root) {
        ResolveOutcome::Resolved(r) => r,
        ResolveOutcome::Unresolved { reason, .. } => {
            return Err(format!(
                "Smart Explorer Projektschutz: Projektwurzel `{}` nicht auflösbar ({reason}).",
                view_project_root.display()
            ));
        }
    };
    let view_canon = path_id::plain_path(&view_resolved.canonical)
        .to_string_lossy()
        .into_owned();
    let view_lex = path_id::plain_path(&view_resolved.lexical)
        .to_string_lossy()
        .into_owned();
    let target_resolved = match path_id::resolve_absolute(target_path) {
        ResolveOutcome::Resolved(r) => r,
        ResolveOutcome::Unresolved { reason, .. } => {
            return Err(format!(
                "Smart Explorer Projektschutz: Ziel `{}` nicht auflösbar ({reason}).",
                target_path.display()
            ));
        }
    };
    let target_forms = target_resolved.forms();
    if require_target_inside {
        let target_canon = path_id::plain_path(&target_resolved.canonical)
            .to_string_lossy()
            .into_owned();
        let target_lex = path_id::plain_path(&target_resolved.lexical)
            .to_string_lossy()
            .into_owned();
        let dangling_ok = target_resolved.dangling_target.as_ref().is_none_or(|d| {
            let ds = path_id::plain_path(d).to_string_lossy().into_owned();
            lexical_within(&ds, &view_canon, fold)
        });
        let canon_ok = lexical_within(&target_canon, &view_canon, fold);
        let lex_ok = lexical_within(&target_lex, &view_canon, fold)
            || lexical_within(&target_lex, &view_lex, fold);
        if !(canon_ok && lex_ok && dangling_ok) {
            return Err(format!(
                "Smart Explorer Projektschutz: Ziel `{}` liegt außerhalb der gebundenen Projektwurzel `{view_canon}`.",
                target_path.display()
            ));
        }
    }
    let hits = snapshot.matching_areas(&target_forms, AccessReach::Entry, None);
    for area in hits {
        if let Some(conflict) = &area.binding_conflict {
            return Err(format!(
                "Smart Explorer Projektschutz: widersprüchliche Projektbindung für `{}` ({conflict}) – Sicht/Übergabe verweigert.",
                area.name
            ));
        }
        if !same_root(&area.canonical_root, &view_canon, fold) {
            return Err(format!(
                "Smart Explorer Projektschutz: Pfad `{}` gehört zum geschützten Projekt `{}` (`{}`), nicht zur gebundenen Sicht `{view_canon}`.",
                target_path.display(),
                area.name,
                area.canonical_root
            ));
        }
        if area.has_system_entry() {
            let Some(sys_id) = area.system_project_id.as_deref() else {
                return Err(format!(
                    "Smart Explorer Projektschutz: Systemeintrag für `{}` hat keine gebundene project_id – Veröffentlichung verweigert.",
                    area.name
                ));
            };
            if sys_id != view_project_id {
                return Err(format!(
                    "Smart Explorer Projektschutz: Systemeintrag für `{}` ist an Projekt `{sys_id}` gebunden, nicht an `{view_project_id}`.",
                    area.name
                ));
            }
            let Some(sys_owner) = area.system_owner_account.as_deref() else {
                return Err(format!(
                    "Smart Explorer Projektschutz: Systemeintrag für `{}` hat keine gebundene Kontoidentität (owner_account) – Veröffentlichung verweigert.",
                    area.name
                ));
            };
            let current = platform::current_os_account()?;
            if sys_owner != current {
                return Err(format!(
                    "Smart Explorer Projektschutz: Projekt `{}` ist an Konto `{sys_owner}` gebunden (aktuell `{current}`) – nur das Projektkonto darf eine Sicht öffnen oder übergeben.",
                    area.name
                ));
            }
        } else if let Some(local_id) = area.project_id.as_deref() {
            if local_id != view_project_id {
                return Err(format!(
                    "Smart Explorer Projektschutz: geschütztes Projekt `{}` gehört zu ID `{local_id}`, nicht `{view_project_id}`.",
                    area.name
                ));
            }
        }
    }
    Ok(())
}

/// Checks a direct (non-view) access to `target` with `reach` against `snapshot`.
/// `min_mode`: `SeOnly` for host tools, `GhostOnly` for direct `se mcp` writes.
/// Typed `access: AccessKind` prevents read/write polarity inversion (Tor 2 T2-01).
pub fn check_direct_access(
    snapshot: &ProtectionSnapshot,
    target: &Path,
    reach: AccessReach,
    min_mode: ProjectProtection,
    access: AccessKind,
) -> Result<(), String> {
    if let Some(reason) = snapshot.unreadable_reason() {
        return Err(format!(
            "Smart Explorer Projektschutz (fail-closed): {reason} – Zugriff auf `{}` verweigert.",
            target.display()
        ));
    }
    if !snapshot.is_enforcing() {
        return Ok(());
    }
    let is_write = access == AccessKind::Write;
    if is_write {
        check_control_plane(target, reach)?;
    }
    let forms = match path_id::resolve_absolute(target) {
        ResolveOutcome::Resolved(r) => r.forms(),
        ResolveOutcome::Unresolved { reason, .. } => {
            if is_write || snapshot.blocks_host_reads() {
                return Err(format!(
                    "Smart Explorer Projektschutz: Ziel `{}` nicht sicher auflösbar ({reason}) – Zugriff verweigert.",
                    target.display()
                ));
            }
            return Ok(());
        }
    };
    if let Some(reason) = check_matching_areas(
        snapshot.matching_areas(&forms, reach, None),
        &target.display().to_string(),
        min_mode,
        access,
    ) {
        return Err(reason);
    }
    Ok(())
}

/// Shared conflict-before-mode decision used across direct file access, normal
/// shell path candidates, shell targets, and glob matches (Tor 2 R3-03).
pub(in crate::project::os) fn check_matching_areas<'a>(
    areas: impl IntoIterator<Item = &'a ProtectedArea>,
    display_target: &str,
    min_mode: ProjectProtection,
    access: AccessKind,
) -> Option<String> {
    let is_write = access == AccessKind::Write;
    for area in areas {
        if let Some(conflict) = &area.binding_conflict {
            if is_write || area.mode.blocks_host_read() {
                return Some(format!(
                    "Smart Explorer Projektschutz: widersprüchliche Projektbindung für `{}` ({conflict}) – Zugriff auf `{display_target}` verweigert.",
                    area.name
                ));
            }
        }
        if !is_write {
            if area.mode.blocks_host_read() {
                return Some(format!(
                    "Smart Explorer Projektschutz (`strict`): Lesezugriff auf `{display_target}` im geschützten Projekt `{}` ist außerhalb von Smart Explorer / offener Sicht verweigert.",
                    area.name
                ));
            }
        } else if area.mode >= min_mode {
            return Some(refusal_text(area, display_target, min_mode));
        }
    }
    None
}
