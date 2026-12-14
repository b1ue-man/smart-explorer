//! Shell-invocation evaluator against `ProtectionSnapshot` and control planes
//! (split from `protect.rs` to keep every file well below 500 lines).
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::path_id::{self, ResolveOutcome};
use super::protect::{
    check_control_plane_for, check_control_plane_glob, control_planes, refusal_text, same_root,
    ProtectionSnapshot,
};
use super::protect_control::resolve_glob_forms;
use crate::project::core::protect::{has_glob_meta, AccessKind, AccessReach};
use crate::project::core::shell_scan::{
    extract_script_path_tokens, scan_shell, se_admin_refusal, CandidateKind, ShellInput,
};
use crate::project::core::types::ProjectProtection;
use crate::project::os::platform;

/// Evaluates a shell invocation (`se hook` or `se mcp shell`/`exec`) against
/// `snapshot`, inheriting process path variables.
pub fn evaluate_shell(
    snapshot: &ProtectionSnapshot,
    input: ShellInput<'_>,
    base_dirs: &[PathBuf],
    extra_env: &BTreeMap<String, String>,
    min_mode: ProjectProtection,
    mcp_context: bool,
    exempt_ghost_root: Option<&str>,
) -> (Option<String>, bool) {
    evaluate_shell_with_env(
        snapshot,
        input,
        base_dirs,
        None,
        extra_env,
        min_mode,
        mcp_context,
        exempt_ghost_root,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn evaluate_shell_in_view(
    snapshot: &ProtectionSnapshot,
    input: ShellInput<'_>,
    base_dirs: &[PathBuf],
    extra_env: &BTreeMap<String, String>,
    min_mode: ProjectProtection,
    mcp_context: bool,
    exempt_ghost_root: Option<&str>,
    exempt_view_work_dir: Option<&Path>,
) -> (Option<String>, bool) {
    evaluate_shell_with_env(
        snapshot,
        input,
        base_dirs,
        None,
        extra_env,
        min_mode,
        mcp_context,
        exempt_ghost_root,
        exempt_view_work_dir,
    )
}

/// Like [`evaluate_shell_in_view`], but when `base_env` is `Some(env)` uses
/// that verified session/port environment instead of the ambient process
/// environment (Tor 2 T2-10).
#[allow(clippy::too_many_arguments)]
pub fn evaluate_shell_with_env(
    snapshot: &ProtectionSnapshot,
    input: ShellInput<'_>,
    base_dirs: &[PathBuf],
    base_env: Option<&BTreeMap<String, String>>,
    extra_env: &BTreeMap<String, String>,
    min_mode: ProjectProtection,
    mcp_context: bool,
    exempt_ghost_root: Option<&str>,
    exempt_view_work_dir: Option<&Path>,
) -> (Option<String>, bool) {
    let mut vars = match base_env {
        Some(env) => env.clone(),
        None => inherited_path_vars(),
    };
    for (k, v) in extra_env {
        vars.insert(k.clone(), v.clone());
    }
    let dir_strings: Vec<String> = base_dirs
        .iter()
        .map(|p| path_id::plain_path(p).to_string_lossy().into_owned())
        .collect();
    let report = scan_shell(input, &dir_strings, &vars);

    for words in &report.command_words {
        if let Some(reason) = se_admin_refusal(words, snapshot.is_enforcing(), mcp_context) {
            return (Some(reason), report.env_taints_session);
        }
    }
    if let Some(reason) = snapshot.unreadable_reason() {
        return (
            Some(format!(
                "Smart Explorer Projektschutz (fail-closed): {reason} – Shell-Ausführung verweigert."
            )),
            report.env_taints_session,
        );
    }
    if !snapshot.is_enforcing() {
        return (None, report.env_taints_session);
    }
    if let Some(uncertain) = report.uncertain {
        return (
            Some(format!(
                "Smart Explorer Projektschutz: {uncertain} – Befehl abgelehnt (fail-closed)."
            )),
            report.env_taints_session,
        );
    }
    if base_dirs.is_empty() {
        return (
            Some(
                "Smart Explorer Projektschutz: Arbeitsverzeichnis der Shell fehlt – Befehl abgelehnt (fail-closed)."
                    .into(),
            ),
            report.env_taints_session,
        );
    }
    let cp_paths = control_planes();
    let prot_paths = snapshot.protected_root_paths();
    let env_check = |k: &str, v: &str| -> Option<String> {
        if let Some(hit) = crate::masks::refers_to_any_path(v, &cp_paths) {
            return Some(format!(
                "Smart Explorer Projektschutz: Umgebungsvariable `{k}` verweist auf geschützte Steuerdatei `{}`.",
                hit.display()
            ));
        }
        if matches!(
            k.to_ascii_uppercase().as_str(),
            "GIT_DIR" | "GIT_WORK_TREE" | "GIT_COMMON_DIR" | "GIT_INDEX_FILE" | "PWD" | "CDPATH"
        ) {
            let p = Path::new(v);
            if p.is_absolute() {
                return check_shell_target(
                    snapshot,
                    p,
                    AccessReach::Entry,
                    min_mode,
                    AccessKind::Write,
                    exempt_ghost_root,
                    exempt_view_work_dir,
                );
            }
        }
        None
    };
    for (k, v) in extra_env {
        if let Some(reason) = env_check(k, v) {
            return (Some(reason), report.env_taints_session);
        }
    }
    if let Some(port_env) = base_env {
        for (k, v) in port_env {
            if matches!(
                k.to_ascii_uppercase().as_str(),
                "GIT_DIR" | "GIT_WORK_TREE" | "GIT_COMMON_DIR" | "GIT_INDEX_FILE" | "CDPATH"
            ) {
                if let Some(reason) = env_check(k, v) {
                    return (Some(reason), report.env_taints_session);
                }
            }
        }
    }

    for cand in &report.candidates {
        if cand.kind == CandidateKind::EmbeddedScript {
            if let Some(hit) = crate::masks::refers_to_any_path(&cand.raw, &cp_paths) {
                return (
                    Some(format!(
                        "Smart Explorer Projektschutz: Skript verweist auf geschützte Steuerdatei `{}`.",
                        hit.display()
                    )),
                    report.env_taints_session,
                );
            }
            if let Some(hit) = crate::masks::refers_to_any_path(&cand.raw, &prot_paths) {
                let hit_s = path_id::plain_path(&hit).to_string_lossy().into_owned();
                let exempt =
                    exempt_ghost_root.is_some_and(|e| same_root(&hit_s, e, platform::fold_case()));
                if !exempt {
                    if let Some(reason) = check_shell_target(
                        snapshot,
                        &hit,
                        AccessReach::Entry,
                        min_mode,
                        AccessKind::Write,
                        exempt_ghost_root,
                        exempt_view_work_dir,
                    ) {
                        return (Some(reason), report.env_taints_session);
                    }
                }
            }
            let tokens = match extract_script_path_tokens(&cand.raw) {
                Ok(t) => t,
                Err(reason) => {
                    return (
                        Some(format!(
                            "Smart Explorer Projektschutz: {reason} – Befehl abgelehnt (fail-closed)."
                        )),
                        report.env_taints_session,
                    );
                }
            };
            for tok in tokens {
                if let Some(reason) = check_candidate_path(
                    snapshot,
                    &cand.base_dirs,
                    &tok,
                    AccessReach::Entry,
                    min_mode,
                    AccessKind::Write,
                    exempt_ghost_root,
                    exempt_view_work_dir,
                ) {
                    return (Some(reason), report.env_taints_session);
                }
            }
            continue;
        }
        let (reach, access) = match cand.kind {
            CandidateKind::WorkingDir | CandidateKind::WriteEntry => {
                (AccessReach::Entry, AccessKind::Write)
            }
            CandidateKind::WriteTree => (AccessReach::Tree, AccessKind::Write),
            CandidateKind::ReadTree => (AccessReach::Tree, AccessKind::Read),
            CandidateKind::ReadEntry => (AccessReach::Entry, AccessKind::Read),
            CandidateKind::EmbeddedScript => unreachable!(),
        };
        if let Some(reason) = check_candidate_path(
            snapshot,
            &cand.base_dirs,
            &cand.raw,
            reach,
            min_mode,
            access,
            exempt_ghost_root,
            exempt_view_work_dir,
        ) {
            return (Some(reason), report.env_taints_session);
        }
    }
    (None, report.env_taints_session)
}

#[allow(clippy::too_many_arguments)]
fn check_candidate_path(
    snapshot: &ProtectionSnapshot,
    base_dirs: &[String],
    raw: &str,
    reach: AccessReach,
    min_mode: ProjectProtection,
    access: AccessKind,
    exempt_ghost_root: Option<&str>,
    exempt_view_work_dir: Option<&Path>,
) -> Option<String> {
    if has_glob_meta(raw) {
        return check_glob_candidate(
            snapshot,
            base_dirs,
            raw,
            reach,
            min_mode,
            access,
            exempt_ghost_root,
            exempt_view_work_dir,
        );
    }
    let bases: Vec<Option<PathBuf>> = if base_dirs.is_empty() {
        vec![None]
    } else {
        base_dirs.iter().map(|b| Some(PathBuf::from(b))).collect()
    };
    let is_write = access == AccessKind::Write;
    for base in bases {
        match path_id::resolve_path(raw, base.as_deref(), true) {
            ResolveOutcome::Resolved(resolved) => {
                let forms = resolved.forms();
                if is_write {
                    // Check EVERY form (canonical, lexical, dangling) against control planes (T2-07).
                    for form in &forms {
                        if let Err(reason) =
                            check_control_plane_for(Path::new(form), reach, exempt_view_work_dir)
                        {
                            return Some(reason);
                        }
                    }
                }
                for area in snapshot.matching_areas(&forms, reach, exempt_ghost_root) {
                    if !is_write {
                        if area.mode.blocks_host_read() {
                            return Some(format!(
                                "Smart Explorer Projektschutz (`strict`): Lese-/Suchzugriff auf `{raw}` im geschützten Projekt `{}` ist verweigert.",
                                area.name
                            ));
                        }
                    } else if area.mode >= min_mode {
                        return Some(refusal_text(area, raw, min_mode));
                    }
                }
            }
            ResolveOutcome::Unresolved { reason, .. } => {
                if is_write || snapshot.blocks_host_reads() {
                    return Some(format!(
                        "Smart Explorer Projektschutz: Pfad `{raw}` nicht sicher auflösbar ({reason}) – Befehl abgelehnt."
                    ));
                }
            }
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn check_glob_candidate(
    snapshot: &ProtectionSnapshot,
    base_dirs: &[String],
    raw: &str,
    reach: AccessReach,
    min_mode: ProjectProtection,
    access: AccessKind,
    exempt_ghost_root: Option<&str>,
    exempt_view_work_dir: Option<&Path>,
) -> Option<String> {
    let expanded = path_id::expand_tilde(raw);
    let expanded_str = expanded.to_string_lossy().into_owned();
    let raw_patterns: Vec<String> = if expanded.is_absolute() {
        vec![expanded_str]
    } else {
        base_dirs
            .iter()
            .map(|b| {
                Path::new(b)
                    .join(&expanded_str)
                    .to_string_lossy()
                    .into_owned()
            })
            .collect()
    };
    let is_write = access == AccessKind::Write;
    let fold = platform::fold_case();
    for raw_pat in raw_patterns {
        let forms = match resolve_glob_forms(&raw_pat, fold) {
            Ok(f) => f,
            Err(reason) => {
                if is_write || snapshot.blocks_host_reads() {
                    return Some(format!(
                        "Smart Explorer Projektschutz: Suchmuster `{raw}` nicht sicher auflösbar ({reason})."
                    ));
                }
                continue;
            }
        };
        for pat in forms {
            if is_write {
                if let Err(reason) = check_control_plane_glob(&pat, reach, exempt_view_work_dir) {
                    return Some(reason);
                }
            }
            for area in snapshot.matching_glob(&pat, reach, exempt_ghost_root) {
                if let Some(conflict) = &area.binding_conflict {
                    if is_write || area.mode.blocks_host_read() {
                        return Some(format!(
                            "Smart Explorer Projektschutz: widersprüchliche Projektbindung für `{}` ({conflict}) – Suchmuster `{raw}` verweigert.",
                            area.name
                        ));
                    }
                }
                if !is_write {
                    if area.mode.blocks_host_read() {
                        return Some(format!(
                            "Smart Explorer Projektschutz (`strict`): Suchmuster `{raw}` erfasst geschütztes Projekt `{}`.",
                            area.name
                        ));
                    }
                } else if area.mode >= min_mode {
                    return Some(refusal_text(area, raw, min_mode));
                }
            }
        }
    }
    None
}

fn check_shell_target(
    snapshot: &ProtectionSnapshot,
    target: &Path,
    reach: AccessReach,
    min_mode: ProjectProtection,
    access: AccessKind,
    exempt_ghost_root: Option<&str>,
    exempt_view_work_dir: Option<&Path>,
) -> Option<String> {
    let is_write = access == AccessKind::Write;
    if is_write {
        if let Err(reason) = check_control_plane_for(target, reach, exempt_view_work_dir) {
            return Some(reason);
        }
    }
    let forms = match path_id::resolve_absolute(target) {
        ResolveOutcome::Resolved(r) => r.forms(),
        ResolveOutcome::Unresolved { reason, .. } => {
            return Some(format!(
                "Smart Explorer Projektschutz: Pfad `{}` nicht sicher auflösbar ({reason}).",
                target.display()
            ));
        }
    };
    for area in snapshot.matching_areas(&forms, reach, exempt_ghost_root) {
        if let Some(conflict) = &area.binding_conflict {
            if is_write || area.mode.blocks_host_read() {
                return Some(format!(
                    "Smart Explorer Projektschutz: widersprüchliche Projektbindung für `{}` ({conflict}) – Zugriff auf `{}` verweigert.",
                    area.name,
                    target.display()
                ));
            }
        }
        if !is_write {
            if area.mode.blocks_host_read() {
                return Some(format!(
                    "Smart Explorer Projektschutz (`strict`): Lesezugriff auf `{}` im geschützten Projekt `{}` ist verweigert.",
                    target.display(),
                    area.name
                ));
            }
        } else if area.mode >= min_mode {
            return Some(refusal_text(area, &target.display().to_string(), min_mode));
        }
    }
    None
}

/// Snapshot of path-relevant environment variables of the current process.
pub fn inherited_path_vars() -> BTreeMap<String, String> {
    let mut vars = BTreeMap::new();
    for name in [
        "HOME",
        "USERPROFILE",
        "APPDATA",
        "LOCALAPPDATA",
        "XDG_DATA_HOME",
        "CLAUDE_CONFIG_DIR",
        "CODEX_HOME",
        "PROGRAMDATA",
        "PROGRAMFILES",
        "PWD",
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_COMMON_DIR",
        "GIT_INDEX_FILE",
        "CDPATH",
    ] {
        if let Ok(val) = std::env::var(name) {
            if !val.is_empty() {
                vars.insert(name.to_string(), val);
            }
        }
    }
    vars
}
