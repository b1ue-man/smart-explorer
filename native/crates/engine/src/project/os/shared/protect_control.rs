//! Control-plane derivation, direct-access enforcement and account-/ID-bound
//! view authorization for project folder protection (split from `protect.rs`).
use std::path::{Path, PathBuf};

use super::path_id::{self, ResolveOutcome};
use super::protect::{refusal_text, same_root, ProtectionSnapshot};
use crate::project::core::protect::{
    lexical_overlaps, lexical_within, AccessReach, EXTRA_HOOK_CONFIG_TAILS,
};
use crate::project::core::types::ProjectProtection;
use crate::project::os::platform;

/// Real control-plane paths derived directly from the platform adapters (plan R2-B).
/// Deliberately excludes general `$HOME`, skills, memory and AGY `brain/` artifacts.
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
    paths.push(app.join("agent-views"));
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

/// Checks whether a local target touches any project-protection control plane
/// (system registry + dir, `<AD>/projects`, `<AD>/agent-views`, SE installation,
/// host managed dirs, profile overrides, or workspace hook-config tails).
pub fn check_control_plane(target: &Path, reach: AccessReach) -> Result<(), String> {
    check_control_plane_for(target, reach, None)
}

/// Like [`check_control_plane`], but when `exempt_view_work_dir` is `Some(dir)`
/// and EVERY resolved form of `target` lies strictly inside `dir` (the caller's
/// own authorized isolated Ghost/Snapshot work folder inside `<AD>/agent-views`),
/// skips only the `<AD>/agent-views` parent rule while still enforcing all
/// other control planes and workspace hook-config tails.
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
    let in_own_view = exempt_view_work_dir.is_some_and(|dir| {
        let dir_canon = path_id::plain_path(&path_id::resolve_best_effort(dir))
            .to_string_lossy()
            .into_owned();
        !forms.is_empty() && forms.iter().all(|f| lexical_within(f, &dir_canon, fold))
    });
    let agent_views_dir = crate::support_dirs::app_data_dir().join("agent-views");
    for cp in control_planes() {
        if in_own_view && cp == agent_views_dir {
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
    for f in &forms {
        let unified = f.replace('\\', "/");
        let norm = if fold {
            unified.to_lowercase()
        } else {
            unified
        };
        for tail in crate::masks::host_setting_tails()
            .iter()
            .chain(EXTRA_HOOK_CONFIG_TAILS.iter())
        {
            let tail_cmp = if fold {
                tail.to_lowercase()
            } else {
                (*tail).to_string()
            };
            if norm.ends_with(&format!("/{tail_cmp}")) || norm == tail_cmp {
                return Err(format!(
                    "Smart Explorer Projektschutz: Zugriff auf Agenten-Konfigurationsdatei `{tail}` ({}) ist bei aktivem Projektschutz verweigert.",
                    target.display()
                ));
            }
        }
    }
    Ok(())
}

/// Verifies whether `view_project_id` + current OS account is authorized to
/// open, resume, or publish (`view_merge`) to `path` under `snapshot` (plan R2-A).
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
    let view_canon = path_id::plain_path(&path_id::resolve_best_effort(view_project_root))
        .to_string_lossy()
        .into_owned();
    let target_forms = match path_id::resolve_absolute(target_path) {
        ResolveOutcome::Resolved(r) => r.forms(),
        ResolveOutcome::Unresolved { reason, .. } => {
            return Err(format!(
                "Smart Explorer Projektschutz: Ziel `{}` nicht auflösbar ({reason}).",
                target_path.display()
            ));
        }
    };
    if require_target_inside
        && !target_forms
            .iter()
            .all(|f| lexical_within(f, &view_canon, fold))
    {
        return Err(format!(
            "Smart Explorer Projektschutz: Ziel `{}` liegt außerhalb der gebundenen Projektwurzel `{view_canon}`.",
            target_path.display()
        ));
    }
    let hits = snapshot.matching_areas(&target_forms, AccessReach::Entry, None);
    let Some(innermost) = hits.first() else {
        return Ok(());
    };
    if let Some(conflict) = &innermost.binding_conflict {
        return Err(format!(
            "Smart Explorer Projektschutz: widersprüchliche Projektbindung für `{}` ({conflict}) – Sicht/Übergabe verweigert.",
            innermost.name
        ));
    }
    if !same_root(&innermost.canonical_root, &view_canon, fold) {
        return Err(format!(
            "Smart Explorer Projektschutz: Pfad `{}` gehört zum geschützten Projekt `{}` (`{}`), nicht zur gebundenen Sicht `{view_canon}`.",
            target_path.display(),
            innermost.name,
            innermost.canonical_root
        ));
    }
    if innermost.has_system_entry() {
        let Some(sys_id) = innermost.system_project_id.as_deref() else {
            return Err(format!(
                "Smart Explorer Projektschutz: Systemeintrag für `{}` hat keine gebundene project_id – Veröffentlichung verweigert.",
                innermost.name
            ));
        };
        if sys_id != view_project_id {
            return Err(format!(
                "Smart Explorer Projektschutz: Systemeintrag für `{}` ist an Projekt `{sys_id}` gebunden, nicht an `{view_project_id}`.",
                innermost.name
            ));
        }
        let Some(sys_owner) = innermost.system_owner_account.as_deref() else {
            return Err(format!(
                "Smart Explorer Projektschutz: Systemeintrag für `{}` hat keine gebundene Kontoidentität (owner_account) – Veröffentlichung verweigert.",
                innermost.name
            ));
        };
        let current = platform::current_os_account()?;
        if sys_owner != current {
            return Err(format!(
                "Smart Explorer Projektschutz: Projekt `{}` ist an Konto `{sys_owner}` gebunden (aktuell `{current}`) – nur das Projektkonto darf eine Sicht öffnen oder übergeben.",
                innermost.name
            ));
        }
    } else if let Some(local_id) = innermost.project_id.as_deref() {
        if local_id != view_project_id {
            return Err(format!(
                "Smart Explorer Projektschutz: geschütztes Projekt `{}` gehört zu ID `{local_id}`, nicht `{view_project_id}`.",
                innermost.name
            ));
        }
    }
    Ok(())
}

/// Checks a direct (non-view) access to `target` with `reach` against `snapshot`.
/// `min_mode`: `SeOnly` for host tools, `GhostOnly` for direct `se mcp` writes.
pub fn check_direct_access(
    snapshot: &ProtectionSnapshot,
    target: &Path,
    reach: AccessReach,
    min_mode: ProjectProtection,
    is_read: bool,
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
    if !is_read {
        check_control_plane(target, reach)?;
    }
    let forms = match path_id::resolve_absolute(target) {
        ResolveOutcome::Resolved(r) => r.forms(),
        ResolveOutcome::Unresolved { reason, .. } => {
            if !is_read || snapshot.blocks_host_reads() {
                return Err(format!(
                    "Smart Explorer Projektschutz: Ziel `{}` nicht sicher auflösbar ({reason}) – Zugriff verweigert.",
                    target.display()
                ));
            }
            return Ok(());
        }
    };
    for area in snapshot.matching_areas(&forms, reach, None) {
        if is_read {
            if area.mode.blocks_host_read() {
                return Err(format!(
                    "Smart Explorer Projektschutz (`strict`): Lesezugriff auf `{}` im geschützten Projekt `{}` ist außerhalb von Smart Explorer / offener Sicht verweigert.",
                    target.display(),
                    area.name
                ));
            }
        } else if area.mode >= min_mode {
            return Err(refusal_text(area, &target.display().to_string(), min_mode));
        }
    }
    Ok(())
}
