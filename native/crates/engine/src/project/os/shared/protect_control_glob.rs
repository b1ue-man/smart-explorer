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

pub(in crate::project::os) fn glob_static_dir(pattern: &str, fold: bool) -> Option<String> {
    let unified = norm_sep(pattern, fold);
    let meta = unified.find(['*', '?', '['])?;
    let slash = unified[..meta].rfind('/')?;
    Some(if slash == 0 {
        "/".into()
    } else if is_drive_prefix(&unified[..slash], fold) {
        format!("{}/", &unified[..slash])
    } else {
        unified[..slash].to_string()
    })
}

fn check_workspace_hook_glob(pattern: &str, reach: AccessReach, fold: bool) -> Result<(), String> {
    let unified = norm_sep(pattern, fold);
    let pat_segs: Vec<&str> = unified
        .split('/')
        .filter(|s| !s.is_empty() && *s != ".")
        .collect();
    // Component-wise glob intersection against full hook tails & reach (Tor 2 R3-11):
    // catches `/ws/*/hooks.json`, `/ws/*/.agents/*`, `/ws/.claude*`, `/ws/**/*.json`
    // while preserving free siblings like `.claude/skills/*.md` and `.gemini/antigravity-cli/brain/*.md`.
    for tail in all_hook_tails() {
        let tail_segs: Vec<&str> = tail.split('/').filter(|s| !s.is_empty()).collect();
        if pattern_hits_tail(&pat_segs, &tail_segs, fold) {
            return Err(format!(
                "Smart Explorer Projektschutz: Muster `{pattern}` berührt Agenten-Konfigurationspfad `{tail}`."
            ));
        }
        if reach == AccessReach::Tree {
            for prefix in tail_dir_prefixes(tail) {
                let dir_segs: Vec<&str> = prefix.split('/').filter(|s| !s.is_empty()).collect();
                if pattern_hits_tail(&pat_segs, &dir_segs, fold) {
                    return Err(format!(
                        "Smart Explorer Projektschutz: Muster `{pattern}` erfasst Agenten-Konfigurationsordner `{prefix}`."
                    ));
                }
            }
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
        if is_drive_root(&cur, fold) {
            break;
        }
        match cur.rfind('/') {
            None => break,
            Some(0) if cur != "/" => cur = "/".into(),
            Some(0) => break,
            Some(pos) => {
                if is_drive_prefix(&cur[..pos], fold) {
                    cur = format!("{}/", &cur[..pos]);
                } else {
                    cur.truncate(pos);
                }
            }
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
    let raw_prefix = &unified[..slash_pos];
    let static_prefix: std::borrow::Cow<'_, str> = if is_drive_prefix(raw_prefix, fold) {
        std::borrow::Cow::Owned(format!("{raw_prefix}/"))
    } else {
        std::borrow::Cow::Borrowed(raw_prefix)
    };
    let rest = &unified[slash_pos..];
    let mut forms = vec![unified.clone()];
    match path_id::resolve_path(&static_prefix, None, false) {
        ResolveOutcome::Resolved(res) => {
            for f in res.forms() {
                let norm = norm_sep(&f, fold);
                let cand = join_glob_prefix(&norm, rest, fold);
                if !forms.contains(&cand) {
                    forms.push(cand);
                }
            }
            Ok(forms)
        }
        ResolveOutcome::Unresolved { reason, .. } => Err(reason),
    }
}

fn is_drive_prefix(s: &str, fold: bool) -> bool {
    fold && s.len() == 2 && s.as_bytes()[0].is_ascii_alphabetic() && s.as_bytes()[1] == b':'
}

fn is_drive_root(s: &str, fold: bool) -> bool {
    fold && s.len() == 3
        && s.as_bytes()[0].is_ascii_alphabetic()
        && s.as_bytes()[1] == b':'
        && s.ends_with('/')
}

fn join_glob_prefix(norm: &str, rest: &str, fold: bool) -> String {
    if norm == "/" || is_drive_root(norm, fold) {
        format!("{norm}{}", rest.trim_start_matches('/'))
    } else {
        format!("{}{rest}", norm.trim_end_matches('/'))
    }
}

fn pattern_hits_tail(pat_segs: &[&str], target_segs: &[&str], fold: bool) -> bool {
    if pat_segs.is_empty() || target_segs.is_empty() {
        return false;
    }
    if pat_segs.contains(&"**") {
        return segs_match_suffix_globstar(pat_segs, target_segs, fold);
    }
    let n = target_segs.len();
    if pat_segs.len() < n {
        return false;
    }
    let slice = &pat_segs[pat_segs.len() - n..];
    if n == 1 && is_generic_wildcard(slice[0]) {
        return false;
    }
    if slice.iter().all(|s| is_generic_wildcard(s)) {
        return false;
    }
    slice
        .iter()
        .zip(target_segs.iter())
        .all(|(p, t)| seg_glob_match(p, t, fold))
}

fn is_generic_wildcard(seg: &str) -> bool {
    !seg.starts_with('.') && seg.chars().all(|c| matches!(c, '*' | '?'))
}

fn segs_match_suffix_globstar(pat: &[&str], target: &[&str], fold: bool) -> bool {
    // Allow any prefix before `target` when `**` can consume directory levels.
    let m = pat.len();
    let n = target.len();
    let mut dp = vec![vec![false; n + 1]; m + 1];
    dp[0][0] = true;
    for i in 1..=m {
        if pat[i - 1] == "**" {
            for j in 0..=n {
                dp[i][j] = dp[i - 1][j] || (j > 0 && dp[i][j - 1]);
            }
        } else {
            for j in 1..=n {
                if dp[i - 1][j - 1] && seg_glob_match(pat[i - 1], target[j - 1], fold) {
                    dp[i][j] = true;
                }
            }
        }
        // Any prefix segment before matching `target[0]` can represent an ancestor workspace dir.
        if !dp[i][0] {
            dp[i][0] = true;
        }
    }
    dp[m][n]
}

fn seg_glob_match(pat: &str, text: &str, fold: bool) -> bool {
    let (p, t) = if fold {
        (pat.to_lowercase(), text.to_lowercase())
    } else {
        (pat.to_string(), text.to_string())
    };
    globset::GlobBuilder::new(&p)
        .literal_separator(true)
        .build()
        .map_or(true, |g| g.compile_matcher().is_match(&t))
}
