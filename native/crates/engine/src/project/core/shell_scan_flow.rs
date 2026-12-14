//! Directory-state transitions, `PWD`/`OLDPWD` dialect synchronization, and
//! directory built-in handling (`cd`, `cd -`, `pushd`, `popd`, `Set-Location`)
//! for `shell_scan.rs` (OS-free; Tor 2 R3-07, R5-05, R6-04).
use std::collections::BTreeMap;

use super::classify::strip_file_url;
use super::parse::{Separator, ShellDialect, MAX_DIRS};
use super::{CandidateKind, PathCandidate, ScanReport};

/// Tracks active directories (`dirs`), separator-fallback state (`prev_dirs`,
/// `prev_old_dirs`), POSIX `OLDPWD` return history (`old_dirs`), and `pushd`
/// stack cleanly without conflating separator control flow and `cd -` (R6-04).
#[derive(Clone, Debug)]
pub(super) struct DirState {
    pub(super) dirs: Vec<String>,
    pub(super) prev_dirs: Vec<String>,
    pub(super) old_dirs: Option<Vec<String>>,
    pub(super) prev_old_dirs: Option<Vec<String>>,
    pub(super) old_dirs_uncertain: bool,
    pub(super) prev_old_uncertain: bool,
    pub(super) dir_stack: Vec<Vec<String>>,
}

impl DirState {
    pub(super) fn new(
        dirs: Vec<String>,
        dialect: ShellDialect,
        vars: &BTreeMap<String, String>,
    ) -> Self {
        let old_dirs = (dialect == ShellDialect::Posix)
            .then(|| vars.get("OLDPWD").filter(|v| !v.is_empty()).cloned())
            .flatten()
            .map(|v| vec![v]);
        Self {
            prev_dirs: dirs.clone(),
            dirs,
            prev_old_dirs: old_dirs.clone(),
            old_dirs,
            old_dirs_uncertain: false,
            prev_old_uncertain: false,
            dir_stack: Vec::new(),
        }
    }

    pub(super) fn apply_separator(&mut self, sep: Separator, report: &mut ScanReport) -> bool {
        match sep {
            Separator::Start | Separator::And => {}
            Separator::Or => {
                self.dirs = self.prev_dirs.clone();
                self.old_dirs = self.prev_old_dirs.clone();
                self.old_dirs_uncertain = self.prev_old_uncertain;
            }
            Separator::Seq => {
                if self.dirs != self.prev_dirs {
                    let mut merged = self.prev_dirs.clone();
                    for d in &self.dirs {
                        if !merged.contains(d) {
                            merged.push(d.clone());
                        }
                    }
                    if merged.len() > MAX_DIRS {
                        report.uncertain =
                            Some("Zu viele mögliche Arbeitsverzeichnisse im Shell-Befehl.".into());
                        return false;
                    }
                    self.dirs = merged;
                }
                if self.old_dirs != self.prev_old_dirs
                    || self.old_dirs_uncertain != self.prev_old_uncertain
                {
                    let merged = merge_old_dirs(&self.prev_old_dirs, &self.old_dirs);
                    if merged.is_none()
                        && (self.prev_old_dirs.is_some()
                            || self.old_dirs.is_some()
                            || self.prev_old_uncertain)
                    {
                        self.old_dirs_uncertain = true;
                    }
                    self.old_dirs = merged;
                }
            }
        }
        self.prev_dirs = self.dirs.clone();
        self.prev_old_dirs = self.old_dirs.clone();
        self.prev_old_uncertain = self.old_dirs_uncertain;
        true
    }
}

pub(super) fn merge_old_dirs(
    a: &Option<Vec<String>>,
    b: &Option<Vec<String>>,
) -> Option<Vec<String>> {
    let (Some(va), Some(vb)) = (a, b) else {
        return None;
    };
    let mut merged = va.clone();
    for d in vb {
        if !merged.contains(d) {
            merged.push(d.clone());
        }
    }
    (merged.len() <= MAX_DIRS).then_some(merged)
}

pub(super) fn sync_pwd_for_dialect(
    dialect: ShellDialect,
    pwd: Option<&str>,
    oldpwd: Option<&str>,
    env_vars: &mut BTreeMap<String, String>,
    ps_vars: &mut BTreeMap<String, String>,
) {
    match dialect {
        ShellDialect::Posix => {
            if let Some(d) = pwd {
                env_vars.insert("PWD".into(), d.to_string());
            } else {
                env_vars.remove("PWD");
            }
            if let Some(old) = oldpwd {
                env_vars.insert("OLDPWD".into(), old.to_string());
            } else {
                env_vars.remove("OLDPWD");
            }
        }
        ShellDialect::PowerShell => {
            if let Some(d) = pwd {
                ps_vars.insert("PWD".into(), d.to_string());
            } else {
                ps_vars.remove("PWD");
            }
        }
        ShellDialect::Cmd => {}
    }
}

/// Handles `cd`/`chdir`/`Set-Location`/`sl`/`pushd`/`popd`. Returns `true` when
/// handled so the caller stops further argument classification on this command.
pub(super) fn handle_dir_builtin(
    prog: &str,
    args: &[String],
    dialect: ShellDialect,
    state: &mut DirState,
    report: &mut ScanReport,
) -> bool {
    if matches!(prog, "cd" | "chdir" | "set-location" | "sl") {
        let mut after_dd = false;
        let mut found: Option<(String, bool)> = None;
        for a in args {
            if !after_dd && a == "--" {
                after_dd = true;
                continue;
            }
            if after_dd || !a.starts_with('-') || a == "-" {
                found = Some((a.clone(), !after_dd && a == "-"));
                break;
            }
        }
        let (target, is_dash_return) = found.unwrap_or_else(|| ("~".into(), false));
        if is_dash_return {
            if let Some(prev_old) = state.old_dirs.take() {
                for dest in &prev_old {
                    report.candidates.push(PathCandidate {
                        base_dirs: state.dirs.clone(),
                        raw: dest.clone(),
                        kind: CandidateKind::WorkingDir,
                    });
                }
                state.old_dirs = Some(state.dirs.clone());
                state.dirs = prev_old;
            } else {
                report.uncertain = Some(
                    "Vorheriges Arbeitsverzeichnis für `cd -` ist nicht eindeutig belegbar.".into(),
                );
            }
            return true;
        }
        report.candidates.push(PathCandidate {
            base_dirs: state.dirs.clone(),
            raw: strip_file_url(&target),
            kind: CandidateKind::WorkingDir,
        });
        let next = advance_dirs(&state.dirs, &target, dialect);
        if next.len() > MAX_DIRS {
            report.uncertain = Some("Zu viele Zielverzeichnisse nach cd.".into());
            return true;
        }
        state.old_dirs = Some(state.dirs.clone());
        state.old_dirs_uncertain = false;
        state.dirs = next;
        return true;
    }
    if matches!(prog, "pushd" | "push-location") {
        state.dir_stack.push(state.dirs.clone());
        if let Some(target) = args.iter().find(|a| !a.starts_with('-')) {
            report.candidates.push(PathCandidate {
                base_dirs: state.dirs.clone(),
                raw: strip_file_url(target),
                kind: CandidateKind::WorkingDir,
            });
            let next = advance_dirs(&state.dirs, target, dialect);
            if next.len() > MAX_DIRS {
                report.uncertain = Some("Zu viele Zielverzeichnisse nach pushd.".into());
                return true;
            }
            state.dirs = next;
        }
        return true;
    }
    if matches!(prog, "popd" | "pop-location") {
        if let Some(restored) = state.dir_stack.pop() {
            state.dirs = restored;
        }
        return true;
    }
    false
}

pub(super) fn advance_dirs(current: &[String], target: &str, dialect: ShellDialect) -> Vec<String> {
    if target.is_empty() {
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
