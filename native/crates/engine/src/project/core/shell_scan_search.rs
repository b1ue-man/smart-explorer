//! Dedicated search-tool argument classifier (`rg`, `grep`, `egrep`, `fgrep`,
//! `ag`) separating patterns, option values, pattern files, and explicit search
//! roots so positional patterns never suppress the implicit `ReadTree` cwd
//! search root (OS-free; Plan:192, Tor 2 R4-04).
use super::super::{CandidateKind, PathCandidate, ScanReport};
use super::strip_file_url;

pub(super) fn classify_search_tool(
    prog: &str,
    args: &[String],
    arg_skip: &[bool],
    cmd_dirs: &[String],
    default_kind: CandidateKind,
    report: &mut ScanReport,
) {
    let is_rg = prog == "rg";
    let mut has_pattern = false;
    let mut explicit_roots = 0usize;
    let mut after_dd = false;
    let mut i = 0;
    while i < args.len() {
        if arg_skip[i] {
            i += 1;
            continue;
        }
        let a = &args[i];
        if !after_dd && a == "--" {
            after_dd = true;
            i += 1;
            continue;
        }
        if !after_dd && a.starts_with('-') && a.len() > 1 {
            if is_rg && a == "--files" {
                has_pattern = true;
                i += 1;
                continue;
            }
            if matches!(a.as_str(), "-e" | "--regexp") {
                has_pattern = true;
                i += 2;
                continue;
            }
            if a.starts_with("--regexp=") {
                has_pattern = true;
                i += 1;
                continue;
            }
            if matches!(a.as_str(), "-f" | "--file") {
                has_pattern = true;
                if let Some(f) = args.get(i + 1) {
                    report.candidates.push(PathCandidate {
                        base_dirs: cmd_dirs.to_vec(),
                        raw: strip_file_url(f),
                        kind: CandidateKind::ReadEntry,
                    });
                }
                i += 2;
                continue;
            }
            if let Some(f) = a.strip_prefix("--file=").filter(|s| !s.is_empty()) {
                has_pattern = true;
                report.candidates.push(PathCandidate {
                    base_dirs: cmd_dirs.to_vec(),
                    raw: strip_file_url(f),
                    kind: CandidateKind::ReadEntry,
                });
                i += 1;
                continue;
            }
            if matches!(a.as_str(), "--ignore-file" | "--exclude-from") {
                if let Some(f) = args.get(i + 1) {
                    report.candidates.push(PathCandidate {
                        base_dirs: cmd_dirs.to_vec(),
                        raw: strip_file_url(f),
                        kind: CandidateKind::ReadEntry,
                    });
                }
                i += 2;
                continue;
            }
            if let Some(f) = a
                .strip_prefix("--ignore-file=")
                .or_else(|| a.strip_prefix("--exclude-from="))
                .filter(|s| !s.is_empty())
            {
                report.candidates.push(PathCandidate {
                    base_dirs: cmd_dirs.to_vec(),
                    raw: strip_file_url(f),
                    kind: CandidateKind::ReadEntry,
                });
                i += 1;
                continue;
            }
            if is_search_value_flag(prog, a) {
                i += 2;
                continue;
            }
            if a.starts_with("--") {
                i += 1;
                continue;
            }
            let mut chars = a[1..].chars();
            let mut consumed_next = false;
            while let Some(ch) = chars.next() {
                let rest = chars.as_str();
                if ch == 'e' {
                    has_pattern = true;
                    if rest.is_empty() {
                        consumed_next = true;
                    }
                    break;
                }
                if ch == 'f' {
                    has_pattern = true;
                    if !rest.is_empty() {
                        report.candidates.push(PathCandidate {
                            base_dirs: cmd_dirs.to_vec(),
                            raw: strip_file_url(rest),
                            kind: CandidateKind::ReadEntry,
                        });
                    } else if let Some(f) = args.get(i + 1) {
                        report.candidates.push(PathCandidate {
                            base_dirs: cmd_dirs.to_vec(),
                            raw: strip_file_url(f),
                            kind: CandidateKind::ReadEntry,
                        });
                        consumed_next = true;
                    }
                    break;
                }
                if matches!(
                    ch,
                    'A' | 'B' | 'C' | 'm' | 'g' | 't' | 'T' | 'E' | 'j' | 'M'
                ) || (is_rg && ch == 'r')
                {
                    if rest.is_empty() {
                        consumed_next = true;
                    }
                    break;
                }
            }
            i += if consumed_next { 2 } else { 1 };
            continue;
        }
        if !has_pattern {
            has_pattern = true;
        } else {
            explicit_roots += 1;
            if a != "-" {
                report.candidates.push(PathCandidate {
                    base_dirs: cmd_dirs.to_vec(),
                    raw: strip_file_url(a),
                    kind: default_kind,
                });
            }
        }
        i += 1;
    }
    if explicit_roots == 0 {
        report.candidates.push(PathCandidate {
            base_dirs: cmd_dirs.to_vec(),
            raw: ".".into(),
            kind: default_kind,
        });
    }
}

fn is_search_value_flag(prog: &str, arg: &str) -> bool {
    matches!(
        arg,
        "-A" | "-B"
            | "-C"
            | "-m"
            | "-g"
            | "-t"
            | "-T"
            | "-E"
            | "-j"
            | "-M"
            | "-d"
            | "-D"
            | "--after-context"
            | "--before-context"
            | "--context"
            | "--max-count"
            | "--glob"
            | "--iglob"
            | "--type"
            | "--type-not"
            | "--type-add"
            | "--type-clear"
            | "--encoding"
            | "--threads"
            | "--max-columns"
            | "--max-depth"
            | "--max-filesize"
            | "--replace"
            | "--color"
            | "--colors"
            | "--label"
            | "--directories"
            | "--devices"
            | "--binary-files"
            | "--include"
            | "--exclude"
            | "--exclude-dir"
            | "--sort"
            | "--sortr"
            | "--engine"
            | "--field-context-separator"
            | "--field-match-separator"
            | "--path-separator"
            | "--pre"
            | "--pre-glob"
    ) || (prog == "rg" && arg == "-r")
}
