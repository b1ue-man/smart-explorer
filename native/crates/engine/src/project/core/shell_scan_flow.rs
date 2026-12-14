//! Directory-state transitions, `PWD` dialect synchronization, and directory
//! built-in handling (`cd`, `pushd`, `popd`, `Set-Location`) for `shell_scan.rs`
//! (OS-free; Tor 2 R3-07, R5-05).
use std::collections::BTreeMap;

use super::classify::strip_file_url;
use super::parse::{ShellDialect, MAX_DIRS};
use super::{CandidateKind, PathCandidate, ScanReport};

pub(super) fn sync_pwd_for_dialect(
    dialect: ShellDialect,
    pwd: Option<&str>,
    env_vars: &mut BTreeMap<String, String>,
    ps_vars: &mut BTreeMap<String, String>,
) {
    match (dialect, pwd) {
        (ShellDialect::Posix, Some(d)) => {
            env_vars.insert("PWD".into(), d.to_string());
        }
        (ShellDialect::Posix, None) => {
            env_vars.remove("PWD");
        }
        (ShellDialect::PowerShell, Some(d)) => {
            ps_vars.insert("PWD".into(), d.to_string());
        }
        (ShellDialect::PowerShell, None) => {
            ps_vars.remove("PWD");
        }
        (ShellDialect::Cmd, _) => {}
    }
}

/// Handles `cd`/`chdir`/`Set-Location`/`sl`/`pushd`/`popd`. Returns `true` when
/// handled so the caller stops further argument classification on this command.
pub(super) fn handle_dir_builtin(
    prog: &str,
    args: &[String],
    dialect: ShellDialect,
    shell_dirs: &mut Vec<String>,
    prev_dirs: &mut Vec<String>,
    dir_stack: &mut Vec<Vec<String>>,
    report: &mut ScanReport,
) -> bool {
    if matches!(prog, "cd" | "chdir" | "set-location" | "sl") {
        let target = args
            .iter()
            .find(|a| !a.starts_with('-') || a.as_str() == "-")
            .cloned()
            .unwrap_or_else(|| "~".into());
        report.candidates.push(PathCandidate {
            base_dirs: shell_dirs.clone(),
            raw: strip_file_url(&target),
            kind: CandidateKind::WorkingDir,
        });
        let next = advance_dirs(shell_dirs, &target, dialect);
        if next.len() > MAX_DIRS {
            report.uncertain = Some("Zu viele Zielverzeichnisse nach cd.".into());
            return true;
        }
        *prev_dirs = shell_dirs.clone();
        *shell_dirs = next;
        return true;
    }
    if matches!(prog, "pushd" | "push-location") {
        dir_stack.push(shell_dirs.clone());
        if let Some(target) = args.iter().find(|a| !a.starts_with('-')) {
            report.candidates.push(PathCandidate {
                base_dirs: shell_dirs.clone(),
                raw: strip_file_url(target),
                kind: CandidateKind::WorkingDir,
            });
            let next = advance_dirs(shell_dirs, target, dialect);
            if next.len() > MAX_DIRS {
                report.uncertain = Some("Zu viele Zielverzeichnisse nach pushd.".into());
                return true;
            }
            *prev_dirs = shell_dirs.clone();
            *shell_dirs = next;
        }
        return true;
    }
    if matches!(prog, "popd" | "pop-location") {
        if let Some(restored) = dir_stack.pop() {
            *prev_dirs = shell_dirs.clone();
            *shell_dirs = restored;
        }
        return true;
    }
    false
}

pub(super) fn advance_dirs(current: &[String], target: &str, dialect: ShellDialect) -> Vec<String> {
    if target.is_empty() || target == "-" {
        return current.to_vec();
    }
    let win = dialect != ShellDialect::Posix;
    let abs = target.starts_with('/')
        || target.starts_with('~')
        || (win
            && (target.starts_with('\\')
                || (target.as_bytes().len() >= 2 && target.as_bytes()[1] == b':')));
    if abs {
        return vec![target.to_string()];
    }
    let mut next = Vec::with_capacity(current.len());
    for base in current {
        let (sep, b) = if win && base.contains('\\') && !base.contains('/') {
            ('\\', base.trim_end_matches(['/', '\\']))
        } else if win {
            ('/', base.trim_end_matches(['/', '\\']))
        } else {
            ('/', base.trim_end_matches('/'))
        };
        let joined = if b.is_empty() {
            format!("{sep}{target}")
        } else {
            format!("{b}{sep}{target}")
        };
        if !next.contains(&joined) {
            next.push(joined);
        }
    }
    next
}

pub(super) fn dedup_dirs(list: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for item in list {
        if !out.contains(item) {
            out.push(item.clone());
        }
    }
    out
}
