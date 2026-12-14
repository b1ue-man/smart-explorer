//! Control-plane glob and workspace hook-config glob checks (split from
//! `protect_control.rs` to stay well under 500 lines; Tor 2 T2-07/R2-7).
use std::path::Path;

use super::{all_hook_tails, control_planes, forms_inside_own_view, norm_sep, tail_dir_prefixes};
use crate::project::core::protect::{glob_could_overlap, AccessReach};
use crate::project::os::{agent, path_id, path_id::ResolveOutcome, platform};

/// Checks a glob pattern against all control planes AND workspace hook-config
/// tails/directories, checking all resolved prefix forms and dynamic wildcard
/// hook patterns (Tor 2 T2-07/R2-7).
pub fn check_control_plane_glob(
    pattern: &str,
    reach: AccessReach,
    exempt_view_work_dir: Option<&Path>,
) -> Result<(), String> {
    let fold = platform::fold_case();
    let views_work_root = agent::views_work_root();
    let in_own_view = match glob_static_dir(pattern, fold) {
        Some(prefix) => match path_id::resolve_path(&prefix, None, false) {
            ResolveOutcome::Resolved(res) => {
                forms_inside_own_view(&res.forms(), exempt_view_work_dir, &views_work_root, fold)
            }
            ResolveOutcome::Unresolved { .. } => false,
        },
        None => false,
    };
    for cp in control_planes() {
        if in_own_view && cp == views_work_root {
            continue;
        }
        let cp_resolved = path_id::plain_path(&path_id::resolve_best_effort(&cp))
            .to_string_lossy()
            .into_owned();
        let cp_lex = path_id::plain_path(&cp).to_string_lossy().into_owned();
        if glob_could_overlap(pattern, &cp_lex, reach, fold)
            || glob_could_overlap(pattern, &cp_resolved, reach, fold)
        {
            return Err(format!(
                "Smart Explorer Projektschutz: Muster `{pattern}` erfasst geschützte Steuerdatei/Konfiguration `{}`.",
                cp.display()
            ));
        }
    }
    check_workspace_hook_glob(pattern, reach, fold)
}

fn glob_static_dir(pattern: &str, fold: bool) -> Option<String> {
    let unified = norm_sep(pattern, fold);
    let meta = unified.find(['*', '?', '['])?;
    let slash = unified[..meta].rfind('/')?;
    Some(if slash == 0 {
        "/".into()
    } else {
        unified[..slash].to_string()
    })
}

fn check_workspace_hook_glob(pattern: &str, reach: AccessReach, fold: bool) -> Result<(), String> {
    let unified = norm_sep(pattern, fold);
    let cmp_pat = if fold {
        unified.to_lowercase()
    } else {
        unified.clone()
    };
    // Dynamic intermediate wildcard patterns (e.g. `/ws/*/hooks.json`, `/ws/*/.agents/*`,
    // `/ws/.claude*`) caught directly without relying only on static anchors (Tor 2 R2-7).
    for tail in all_hook_tails() {
        let tail_cmp = if fold {
            tail.to_lowercase()
        } else {
            tail.to_string()
        };
        let leaf = tail_cmp.rsplit('/').next().unwrap_or(&tail_cmp);
        let first_dir = tail_cmp.split('/').next().unwrap_or(&tail_cmp);
        let mentions_dir = cmp_pat.contains(&format!("/{first_dir}"))
            || cmp_pat.contains(&format!("/{first_dir}/"));
        let mentions_leaf = cmp_pat.ends_with(&format!("/{leaf}"));
        if mentions_dir || mentions_leaf {
            return Err(format!(
                "Smart Explorer Projektschutz: Muster `{pattern}` berührt Agenten-Konfigurationspfad `{tail}`."
            ));
        }
    }
    let Some(static_dir) = glob_static_dir(pattern, fold) else {
        return Ok(());
    };
    let first_meta = unified.find(['*', '?', '[']).unwrap_or(0);
    let wildcard_seg = unified[..first_meta].rsplit('/').next().unwrap_or("");
    let explicit_dot = wildcard_seg.starts_with('.');
    let mut anchors: Vec<String> = Vec::with_capacity(3);
    let mut cur = static_dir;
    for _ in 0..3 {
        if !anchors.contains(&cur) {
            anchors.push(cur.clone());
        }
        match cur.rfind('/') {
            None => break,
            Some(0) if cur != "/" => cur = "/".into(),
            Some(0) => break,
            Some(pos) => cur.truncate(pos),
        }
    }
    for anchor in &anchors {
        let base = anchor.trim_end_matches('/');
        let base_cmp = if fold {
            base.to_lowercase()
        } else {
            base.to_string()
        };
        let base_in_hook_dir = all_hook_tails().any(|t| {
            tail_dir_prefixes(t)
                .iter()
                .any(|p| base_cmp.ends_with(&format!("/{p}")))
        });
        for tail in all_hook_tails() {
            let first_seg = tail.split('/').next().unwrap_or(tail);
            if first_seg.starts_with('.')
                && !explicit_dot
                && !base_in_hook_dir
                && !fold
                && Path::new(anchor)
                    .join(first_seg)
                    .symlink_metadata()
                    .is_err()
            {
                continue;
            }
            let cand = if base.is_empty() {
                format!("/{tail}")
            } else {
                format!("{base}/{tail}")
            };
            if glob_could_overlap(pattern, &cand, reach, fold) {
                return Err(format!(
                    "Smart Explorer Projektschutz: Muster `{pattern}` erfasst Agenten-Konfigurationsdatei `{tail}`."
                ));
            }
            if reach == AccessReach::Tree {
                for prefix in tail_dir_prefixes(tail) {
                    let dir_cand = if base.is_empty() {
                        format!("/{prefix}")
                    } else {
                        format!("{base}/{prefix}")
                    };
                    if glob_could_overlap(pattern, &dir_cand, reach, fold) {
                        return Err(format!(
                            "Smart Explorer Projektschutz: Muster `{pattern}` erfasst Agenten-Konfigurationsordner `{prefix}`."
                        ));
                    }
                }
            }
        }
    }
    Ok(())
}

/// Expands a glob pattern's static prefix into all lexical + resolved +
/// dangling path forms (preserving platform syntax and failing closed on
/// unresolved prefixes; Tor 2 R2-7).
pub(in crate::project::os) fn resolve_glob_forms(
    pattern: &str,
    fold: bool,
) -> Result<Vec<String>, String> {
    let unified = norm_sep(pattern, fold);
    let Some(meta_pos) = unified.find(['*', '?', '[']) else {
        return Ok(vec![unified]);
    };
    let slash_pos = unified[..meta_pos].rfind('/').unwrap_or(0);
    if slash_pos == 0 {
        return Ok(vec![unified]);
    }
    let static_prefix = &unified[..slash_pos];
    let rest = &unified[slash_pos..];
    let mut forms = vec![unified.clone()];
    match path_id::resolve_path(static_prefix, None, false) {
        ResolveOutcome::Resolved(res) => {
            for f in res.forms() {
                let norm = norm_sep(&f, fold);
                let cand = format!("{}{rest}", norm.trim_end_matches('/'));
                if !forms.contains(&cand) {
                    forms.push(cand);
                }
            }
            Ok(forms)
        }
        ResolveOutcome::Unresolved { reason, .. } => Err(reason),
    }
}
