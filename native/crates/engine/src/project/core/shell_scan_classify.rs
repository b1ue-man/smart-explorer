//! Command-argument effect classification, archive direction, embedded script
//! detection and wrapper skipping for `shell_scan.rs` (OS-free).
use super::{CandidateKind, PathCandidate, ScanReport, ShellDialect};

pub(super) fn classify_command_args(
    prog: &str,
    args: &[String],
    arg_skip: &[bool],
    cmd_dirs: &[String],
    report: &mut ScanReport,
) {
    if prog == "tar" {
        classify_tar(args, arg_skip, cmd_dirs, report);
        return;
    }
    if matches!(prog, "unzip" | "7z" | "7za" | "7zz") {
        classify_archive_extract(prog, args, arg_skip, cmd_dirs, report);
        return;
    }
    if matches!(prog, "cp" | "rsync" | "copy-item") {
        classify_copy(args, arg_skip, cmd_dirs, report);
        return;
    }
    if matches!(
        prog,
        "echo" | "printf" | "true" | "false" | "pwd" | "whoami" | "id" | "uname" | "date"
    ) {
        return;
    }
    let default_kind = default_arg_kind(prog, args);
    let mut skip_next_text_flag = false;
    for (idx, a) in args.iter().enumerate() {
        if arg_skip[idx] {
            continue;
        }
        if skip_next_text_flag {
            skip_next_text_flag = false;
            continue;
        }
        if is_text_only_flag(prog, a) {
            skip_next_text_flag = true;
            continue;
        }
        if is_text_only_flag_eq(prog, a) {
            continue;
        }
        if let Some((key, val)) = a.split_once('=') {
            if !val.is_empty() {
                let kind = if matches!(
                    key,
                    "of" | "--output" | "--out" | "--dest" | "--target-directory"
                ) {
                    CandidateKind::WriteEntry
                } else if key == "if" {
                    CandidateKind::ReadEntry
                } else {
                    default_kind
                };
                report.candidates.push(PathCandidate {
                    base_dirs: cmd_dirs.to_vec(),
                    raw: strip_file_url(val),
                    kind,
                });
            }
            continue;
        }
        if a.starts_with('-') && a.len() > 2 && !a.starts_with("--") {
            let rest = &a[2..];
            if matches!(a.as_bytes()[1], b'o' | b'f' | b'i') && looks_path_like(rest) {
                report.candidates.push(PathCandidate {
                    base_dirs: cmd_dirs.to_vec(),
                    raw: strip_file_url(rest),
                    kind: if a.as_bytes()[1] == b'o' {
                        CandidateKind::WriteEntry
                    } else {
                        default_kind
                    },
                });
            }
            continue;
        }
        if a.starts_with('-') {
            continue;
        }
        report.candidates.push(PathCandidate {
            base_dirs: cmd_dirs.to_vec(),
            raw: strip_file_url(a),
            kind: default_kind,
        });
    }
}

fn classify_tar(args: &[String], arg_skip: &[bool], cmd_dirs: &[String], report: &mut ScanReport) {
    let extract = is_archive_extract("tar", args);
    let mut i = 0;
    while i < args.len() {
        if arg_skip[i] {
            i += 1;
            continue;
        }
        let a = &args[i];
        if a == "-f" || a == "--file" {
            if let Some(f) = args.get(i + 1) {
                report.candidates.push(PathCandidate {
                    base_dirs: cmd_dirs.to_vec(),
                    raw: strip_file_url(f),
                    kind: if extract {
                        CandidateKind::ReadEntry
                    } else {
                        CandidateKind::WriteEntry
                    },
                });
                i += 2;
                continue;
            }
        } else if let Some(f) = a.strip_prefix("--file=").or_else(|| a.strip_prefix("-f")) {
            if !f.is_empty() && !f.starts_with('-') {
                report.candidates.push(PathCandidate {
                    base_dirs: cmd_dirs.to_vec(),
                    raw: strip_file_url(f),
                    kind: if extract {
                        CandidateKind::ReadEntry
                    } else {
                        CandidateKind::WriteEntry
                    },
                });
            }
        } else if !a.starts_with('-') {
            report.candidates.push(PathCandidate {
                base_dirs: cmd_dirs.to_vec(),
                raw: strip_file_url(a),
                kind: if extract {
                    CandidateKind::WriteTree
                } else {
                    CandidateKind::ReadTree
                },
            });
        }
        i += 1;
    }
}

fn classify_archive_extract(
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

fn classify_copy(args: &[String], arg_skip: &[bool], cmd_dirs: &[String], report: &mut ScanReport) {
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

fn default_arg_kind(prog: &str, args: &[String]) -> CandidateKind {
    if matches!(
        prog,
        "rm" | "rmdir"
            | "mv"
            | "chmod"
            | "chown"
            | "chgrp"
            | "del"
            | "rd"
            | "erase"
            | "remove-item"
            | "move-item"
            | "rename-item"
            | "clear-content"
            | "shred"
            | "unlink"
    ) {
        return CandidateKind::WriteTree;
    }
    if prog == "find"
        && args.iter().any(|a| {
            matches!(
                a.as_str(),
                "-delete" | "-exec" | "-execdir" | "-ok" | "-okdir"
            )
        })
    {
        return CandidateKind::WriteTree;
    }
    if prog == "git" && args.iter().any(|a| a == "clean") {
        return CandidateKind::WriteTree;
    }
    if matches!(prog, "sed" | "perl")
        && args
            .iter()
            .any(|a| a == "-i" || a.starts_with("-i") || a == "--in-place")
    {
        return CandidateKind::WriteTree;
    }
    if matches!(prog, "find" | "rg" | "fd" | "ag" | "tree" | "du" | "zip") {
        return CandidateKind::ReadTree;
    }
    if matches!(prog, "grep" | "egrep" | "fgrep")
        && args.iter().any(|a| {
            matches!(
                a.as_str(),
                "-r" | "-R" | "--recursive" | "--dereference-recursive"
            ) || (a.starts_with('-') && !a.starts_with("--") && a.contains(['r', 'R']))
        })
    {
        return CandidateKind::ReadTree;
    }
    if prog == "ls"
        && args.iter().any(|a| {
            a == "-R"
                || a == "--recursive"
                || (a.starts_with('-') && !a.starts_with("--") && a.contains('R'))
        })
    {
        return CandidateKind::ReadTree;
    }
    if (prog == "get-childitem" || prog == "gci")
        && args.iter().any(|a| a.eq_ignore_ascii_case("-recurse"))
    {
        return CandidateKind::ReadTree;
    }
    if prog == "dir" && args.iter().any(|a| a.eq_ignore_ascii_case("/s")) {
        return CandidateKind::ReadTree;
    }
    if matches!(
        prog,
        "ls" | "dir"
            | "stat"
            | "df"
            | "cat"
            | "head"
            | "tail"
            | "wc"
            | "file"
            | "readlink"
            | "realpath"
            | "grep"
            | "egrep"
            | "fgrep"
            | "get-childitem"
            | "gci"
            | "get-content"
            | "type"
            | "test"
            | "["
    ) {
        return CandidateKind::ReadEntry;
    }
    CandidateKind::WriteEntry
}

pub(super) fn is_archive_extract(prog: &str, args: &[String]) -> bool {
    prog == "tar"
        && args.iter().any(|a| {
            a == "-x"
                || a == "--extract"
                || a == "--get"
                || (a.starts_with('-') && !a.starts_with("--") && a.contains('x'))
                || (!a.starts_with('-') && a.contains('x') && !a.contains(['/', '\\', '.']))
        })
}

fn is_text_only_flag(prog: &str, arg: &str) -> bool {
    match prog {
        "git" => matches!(arg, "-m" | "--message" | "--author" | "--grep"),
        "rg" | "grep" | "egrep" | "fgrep" => matches!(arg, "-e" | "--regexp"),
        _ => false,
    }
}

fn is_text_only_flag_eq(prog: &str, arg: &str) -> bool {
    prog == "git"
        && (arg.starts_with("--message=")
            || (arg.starts_with("-m") && arg.len() > 2)
            || arg.starts_with("--author="))
}

pub(super) fn nested_shell_body<'a>(
    prog: &str,
    args: &'a [String],
) -> Option<(ShellDialect, &'a str)> {
    let dialect = match prog {
        "sh" | "bash" | "zsh" | "dash" | "ash" | "ksh" => ShellDialect::Posix,
        "pwsh" | "powershell" => ShellDialect::PowerShell,
        "cmd" => ShellDialect::Cmd,
        _ => return None,
    };
    for (i, a) in args.iter().enumerate() {
        let is_exec_flag = match dialect {
            ShellDialect::Posix => {
                a == "-c" || (a.starts_with('-') && !a.starts_with("--") && a.contains('c'))
            }
            ShellDialect::PowerShell => {
                a.eq_ignore_ascii_case("-c") || a.eq_ignore_ascii_case("-command")
            }
            ShellDialect::Cmd => a.eq_ignore_ascii_case("/c") || a.eq_ignore_ascii_case("/k"),
        };
        if is_exec_flag {
            if let Some(body) = args.get(i + 1) {
                return Some((dialect, body.as_str()));
            }
        }
    }
    None
}

pub(super) fn embedded_script_body<'a>(prog: &str, args: &'a [String]) -> Option<&'a str> {
    let flag = match prog {
        "python" | "python3" | "python2" | "py" => "-c",
        "node" | "nodejs" | "perl" | "ruby" | "php" | "deno" | "bun" => "-e",
        _ => return None,
    };
    for (i, a) in args.iter().enumerate() {
        if a == flag || (prog == "node" && a == "--eval") {
            return args.get(i + 1).map(String::as_str);
        }
    }
    None
}

pub(super) fn skip_wrappers(words: &[String]) -> usize {
    let mut i = 0;
    while i < words.len() {
        let p = base_program(&words[i]);
        if matches!(
            p.as_str(),
            "sudo" | "env" | "nice" | "ionice" | "nohup" | "time" | "command" | "builtin" | "exec"
        ) {
            i += 1;
            while i < words.len()
                && (words[i].starts_with('-')
                    || (p == "env" && words[i].contains('='))
                    || (matches!(p.as_str(), "nice" | "ionice" | "sudo")
                        && words
                            .get(i.saturating_sub(1))
                            .is_some_and(|prev| matches!(prev.as_str(), "-n" | "-u" | "-c"))))
            {
                i += 1;
            }
        } else {
            break;
        }
    }
    i
}

pub fn base_program(word: &str) -> String {
    let name = word.rsplit(['/', '\\']).next().unwrap_or(word);
    let lower = name.to_ascii_lowercase();
    lower.strip_suffix(".exe").unwrap_or(&lower).to_string()
}

pub(super) fn looks_path_like(s: &str) -> bool {
    s.contains(['/', '\\'])
        || s.starts_with('~')
        || s.starts_with("file://")
        || (s.as_bytes().len() >= 2 && s.as_bytes()[1] == b':')
        || s == "."
        || s == ".."
}

pub(super) fn strip_file_url(s: &str) -> String {
    if let Some(rest) = s.strip_prefix("file://localhost/") {
        format!("/{rest}")
    } else if let Some(rest) = s.strip_prefix("file:///") {
        if rest.as_bytes().get(1) == Some(&b':') {
            rest.to_string()
        } else {
            format!("/{rest}")
        }
    } else if let Some(rest) = s.strip_prefix("file://") {
        rest.to_string()
    } else {
        s.to_string()
    }
}
