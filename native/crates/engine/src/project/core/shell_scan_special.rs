//! Dedicated argument classifiers for archives (`tar`, `unzip`, `7z`),
//! `adb`, and copy tools (`cp`, `rsync`, `Copy-Item`) — split from
//! `shell_scan_classify.rs` (OS-free, Tor 2 T2-08).
use super::super::{CandidateKind, PathCandidate, ScanReport};
use super::{looks_path_like, strip_file_url};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum TarMode {
    Create,
    Extract,
    List,
}

pub(super) fn tar_mode(args: &[String]) -> TarMode {
    for (idx, a) in args.iter().enumerate() {
        if a == "--" {
            break;
        }
        if matches!(a.as_str(), "-x" | "--extract" | "--get") {
            return TarMode::Extract;
        }
        if matches!(a.as_str(), "-t" | "--list") {
            return TarMode::List;
        }
        if matches!(
            a.as_str(),
            "-c" | "-r" | "-u" | "-A" | "--create" | "--append" | "--update"
        ) {
            return TarMode::Create;
        }
        let cluster = if let Some(rest) = a.strip_prefix('-') {
            if rest.starts_with('-') {
                None
            } else {
                Some(rest)
            }
        } else if idx == 0
            && !a.contains(['/', '\\', '.'])
            && a.chars().all(|c| c.is_ascii_alphanumeric())
        {
            Some(a.as_str())
        } else {
            None
        };
        if let Some(flags) = cluster {
            for ch in flags.chars() {
                match ch {
                    'x' => return TarMode::Extract,
                    't' => return TarMode::List,
                    'c' | 'r' | 'u' => return TarMode::Create,
                    'f' | 'C' => break,
                    _ => {}
                }
            }
        }
    }
    TarMode::Create
}

pub(super) fn classify_tar(
    args: &[String],
    arg_skip: &[bool],
    cmd_dirs: &[String],
    report: &mut ScanReport,
) {
    let mode = tar_mode(args);
    let archive_kind = match mode {
        TarMode::Create => CandidateKind::WriteEntry,
        TarMode::Extract | TarMode::List => CandidateKind::ReadEntry,
    };
    let operand_kind = match mode {
        TarMode::Create => CandidateKind::ReadTree,
        TarMode::Extract => CandidateKind::WriteTree,
        TarMode::List => CandidateKind::ReadEntry,
    };
    let has_chdir = args.iter().any(|a| {
        a == "-C" || a == "--directory" || a.starts_with("--directory=") || a.starts_with("-C")
    });
    let mut i = 0;
    let mut after_double_dash = false;
    while i < args.len() {
        if arg_skip[i] {
            i += 1;
            continue;
        }
        let a = &args[i];
        if a == "--" && !after_double_dash {
            after_double_dash = true;
            i += 1;
            continue;
        }
        if !after_double_dash && (a == "-f" || a == "--file") {
            if let Some(f) = args.get(i + 1) {
                report.candidates.push(PathCandidate {
                    base_dirs: cmd_dirs.to_vec(),
                    raw: strip_file_url(f),
                    kind: archive_kind,
                });
                i += 2;
                continue;
            }
        } else if !after_double_dash && a.starts_with("--file=") {
            if let Some(f) = a.strip_prefix("--file=").filter(|s| !s.is_empty()) {
                report.candidates.push(PathCandidate {
                    base_dirs: cmd_dirs.to_vec(),
                    raw: strip_file_url(f),
                    kind: archive_kind,
                });
            }
            i += 1;
            continue;
        } else if !after_double_dash
            && ((a.starts_with('-') && !a.starts_with("--"))
                || (i == 0
                    && !a.contains(['/', '\\', '.'])
                    && a.chars().all(|c| c.is_ascii_alphanumeric())))
        {
            let flags = a.strip_prefix('-').unwrap_or(a.as_str());
            if let Some(pos) = flags.find('f') {
                let rest = &flags[pos + 1..];
                if !rest.is_empty() {
                    report.candidates.push(PathCandidate {
                        base_dirs: cmd_dirs.to_vec(),
                        raw: strip_file_url(rest),
                        kind: archive_kind,
                    });
                } else if let Some(f) = args.get(i + 1) {
                    report.candidates.push(PathCandidate {
                        base_dirs: cmd_dirs.to_vec(),
                        raw: strip_file_url(f),
                        kind: archive_kind,
                    });
                    i += 2;
                    continue;
                }
            }
            i += 1;
            continue;
        } else if !after_double_dash && a.starts_with('-') {
            i += 1;
            continue;
        }
        report.candidates.push(PathCandidate {
            base_dirs: cmd_dirs.to_vec(),
            raw: strip_file_url(a),
            kind: operand_kind,
        });
        i += 1;
    }
    if mode == TarMode::Extract && !has_chdir {
        report.candidates.push(PathCandidate {
            base_dirs: cmd_dirs.to_vec(),
            raw: ".".into(),
            kind: CandidateKind::WriteTree,
        });
    }
}

pub(super) fn classify_adb(
    args: &[String],
    arg_skip: &[bool],
    cmd_dirs: &[String],
    report: &mut ScanReport,
) {
    let mut i = 0;
    while i < args.len() {
        if arg_skip[i] {
            i += 1;
            continue;
        }
        let a = &args[i];
        if matches!(a.as_str(), "-s" | "-t" | "-H" | "-P" | "-L") {
            i += 2;
            continue;
        }
        if a.starts_with('-') {
            i += 1;
            continue;
        }
        break;
    }
    let Some(sub) = args.get(i) else {
        return;
    };
    let rest: Vec<&String> = args[i + 1..]
        .iter()
        .enumerate()
        .filter(|(off, _)| !arg_skip[i + 1 + *off])
        .map(|(_, a)| a)
        .collect();
    match sub.as_str() {
        "devices"
        | "get-state"
        | "get-serialno"
        | "get-devpath"
        | "version"
        | "help"
        | "start-server"
        | "kill-server"
        | "connect"
        | "disconnect"
        | "pair"
        | "forward"
        | "reverse"
        | "wait-for-device"
        | "wait-for-any-device"
        | "reboot"
        | "shell"
        | "logcat"
        | "jdwp"
        | "track-devices"
        | "mdns"
        | "root"
        | "unroot"
        | "tcpip"
        | "usb"
        | "reconnect"
        | "get-product"
        | "get-model"
        | "get-device"
        | "emu" => {}
        "push" => {
            let pos: Vec<&String> = rest.into_iter().filter(|a| !a.starts_with('-')).collect();
            for src in pos.iter().take(pos.len().saturating_sub(1)) {
                report.candidates.push(PathCandidate {
                    base_dirs: cmd_dirs.to_vec(),
                    raw: strip_file_url(src),
                    kind: CandidateKind::ReadTree,
                });
            }
        }
        "install" | "install-multiple" | "install-multi-package" | "sideload" | "restore" => {
            for a in rest.into_iter().filter(|a| !a.starts_with('-')) {
                report.candidates.push(PathCandidate {
                    base_dirs: cmd_dirs.to_vec(),
                    raw: strip_file_url(a),
                    kind: CandidateKind::ReadEntry,
                });
            }
        }
        "pull" => {
            let pos: Vec<&String> = rest.into_iter().filter(|a| !a.starts_with('-')).collect();
            let dst = if pos.len() >= 2 {
                pos.last().map(|s| s.as_str()).unwrap_or(".")
            } else {
                "."
            };
            report.candidates.push(PathCandidate {
                base_dirs: cmd_dirs.to_vec(),
                raw: strip_file_url(dst),
                kind: CandidateKind::WriteTree,
            });
        }
        "bugreport" | "backup" => {
            let mut explicit = None;
            let mut j = 0;
            while j < rest.len() {
                if rest[j] == "-f" {
                    explicit = rest.get(j + 1).copied();
                    break;
                }
                if !rest[j].starts_with('-') {
                    explicit = Some(rest[j]);
                }
                j += 1;
            }
            report.candidates.push(PathCandidate {
                base_dirs: cmd_dirs.to_vec(),
                raw: strip_file_url(explicit.map(|s| s.as_str()).unwrap_or(".")),
                kind: CandidateKind::WriteEntry,
            });
        }
        _ => {
            for a in rest
                .into_iter()
                .filter(|a| !a.starts_with('-') && looks_path_like(a))
            {
                report.candidates.push(PathCandidate {
                    base_dirs: cmd_dirs.to_vec(),
                    raw: strip_file_url(a),
                    kind: CandidateKind::WriteEntry,
                });
            }
        }
    }
}

pub(super) fn classify_archive_extract(
    prog: &str,
    args: &[String],
    arg_skip: &[bool],
    cmd_dirs: &[String],
    report: &mut ScanReport,
) {
    let mut i = 0;
    while i < args.len() {
        if arg_skip[i] {
            i += 1;
            continue;
        }
        let a = &args[i];
        if a == "-d" {
            if let Some(dir) = args.get(i + 1) {
                report.candidates.push(PathCandidate {
                    base_dirs: cmd_dirs.to_vec(),
                    raw: strip_file_url(dir),
                    kind: CandidateKind::WriteTree,
                });
                i += 2;
                continue;
            }
        } else if let Some(dir) = a.strip_prefix("-o").or_else(|| a.strip_prefix("-d")) {
            if !dir.is_empty() {
                report.candidates.push(PathCandidate {
                    base_dirs: cmd_dirs.to_vec(),
                    raw: strip_file_url(dir),
                    kind: CandidateKind::WriteTree,
                });
            }
        } else if !a.starts_with('-') {
            report.candidates.push(PathCandidate {
                base_dirs: cmd_dirs.to_vec(),
                raw: strip_file_url(a),
                kind: CandidateKind::ReadEntry,
            });
        }
        i += 1;
    }
    if prog == "unzip"
        || args
            .first()
            .is_some_and(|s| matches!(s.as_str(), "x" | "e"))
    {
        report.candidates.push(PathCandidate {
            base_dirs: cmd_dirs.to_vec(),
            raw: ".".into(),
            kind: CandidateKind::WriteTree,
        });
    }
}

pub(super) fn classify_copy(
    args: &[String],
    arg_skip: &[bool],
    cmd_dirs: &[String],
    report: &mut ScanReport,
) {
    let recursive = args.iter().any(|a| {
        matches!(a.as_str(), "-r" | "-R" | "-a" | "--recursive" | "-Recurse")
            || (a.starts_with('-') && !a.starts_with("--") && a.contains(['r', 'R', 'a']))
    });
    let positionals: Vec<&String> = args
        .iter()
        .enumerate()
        .filter(|(idx, a)| !arg_skip[*idx] && !a.starts_with('-'))
        .map(|(_, a)| a)
        .collect();
    for (idx, pos) in positionals.iter().enumerate() {
        let is_dest = idx + 1 == positionals.len() && positionals.len() >= 2;
        let kind = match (is_dest, recursive) {
            (true, true) => CandidateKind::WriteTree,
            (true, false) => CandidateKind::WriteEntry,
            (false, true) => CandidateKind::ReadTree,
            (false, false) => CandidateKind::ReadEntry,
        };
        report.candidates.push(PathCandidate {
            base_dirs: cmd_dirs.to_vec(),
            raw: strip_file_url(pos),
            kind,
        });
    }
}
