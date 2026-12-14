//! Command-argument effect classification, embedded script detection and
//! wrapper skipping for `shell_scan.rs` (OS-free; dedicated `tar`/`adb`/
//! archive/`cp` classifiers live in `shell_scan_special.rs`).
#[path = "shell_scan_search.rs"]
mod search;
#[path = "shell_scan_special.rs"]
mod special;

use super::{CandidateKind, PathCandidate, ScanReport, ShellDialect};
use search::classify_search_tool;
use special::{
    classify_adb, classify_archive_extract, classify_copy, classify_tar, tar_mode, TarMode,
};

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
    if prog == "adb" {
        classify_adb(args, arg_skip, cmd_dirs, report);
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
    if matches!(prog, "rg" | "grep" | "egrep" | "fgrep" | "ag") {
        let kind = default_arg_kind(prog, args);
        classify_search_tool(prog, args, arg_skip, cmd_dirs, kind, report);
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
        // UTF-8-safe short-flag prefix handling (Tor 2 T2-08).
        if !a.starts_with("--") {
            let mut chars = a.chars();
            if chars.next() == Some('-') {
                if let Some(flag) = chars.next() {
                    let rest = chars.as_str();
                    if !rest.is_empty() && matches!(flag, 'o' | 'f' | 'i') && looks_path_like(rest)
                    {
                        report.candidates.push(PathCandidate {
                            base_dirs: cmd_dirs.to_vec(),
                            raw: strip_file_url(rest),
                            kind: if flag == 'o' {
                                CandidateKind::WriteEntry
                            } else {
                                default_kind
                            },
                        });
                    }
                    continue;
                }
            }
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

/// Binds effective `cmd_dirs` for implicitly cwd-sensitive commands (`git`,
/// `cargo`, `npm`, `make`, unknown mutators) without blocking `cd /free && ...`
/// started inside a protected folder (Plan:185-187, Tor 2 R2-8).
/// Emits an implicit `"."` candidate at effective `cmd_dirs` for commands that
/// operate on the active working directory without explicit path arguments
/// (preserving recursive `ReadTree` reach vs non-recursive `ReadEntry`; Tor 2 R3-07).
pub(super) fn emit_implicit_cwd_candidate(
    prog: &str,
    args: &[String],
    has_new_cands: bool,
    cmd_dirs: Vec<String>,
    report: &mut ScanReport,
) {
    let pure_stateless = matches!(
        prog,
        "echo"
            | "printf"
            | "true"
            | "false"
            | "pwd"
            | "whoami"
            | "id"
            | "uname"
            | "date"
            | "df"
            | "env"
            | "printenv"
            | "which"
            | "where"
            | "adb"
            | "se"
    );
    if pure_stateless {
        return;
    }
    let pure_read = matches!(
        prog,
        "ls" | "dir"
            | "cat"
            | "head"
            | "tail"
            | "stat"
            | "file"
            | "wc"
            | "rg"
            | "grep"
            | "find"
            | "tree"
    );
    if pure_read && !has_new_cands {
        let inferred = default_arg_kind(prog, args);
        let kind = match inferred {
            CandidateKind::ReadTree | CandidateKind::WriteTree => inferred,
            _ => CandidateKind::ReadEntry,
        };
        report.candidates.push(PathCandidate {
            base_dirs: cmd_dirs,
            raw: ".".into(),
            kind,
        });
    } else if !pure_read
        && (!has_new_cands
            || matches!(
                prog,
                "git"
                    | "cargo"
                    | "npm"
                    | "pnpm"
                    | "yarn"
                    | "make"
                    | "cmake"
                    | "gradle"
                    | "gradlew"
                    | "mvn"
                    | "go"
                    | "dotnet"
                    | "pytest"
            ))
    {
        report.candidates.push(PathCandidate {
            base_dirs: cmd_dirs,
            raw: ".".into(),
            kind: CandidateKind::WorkingDir,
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
        && args.iter().take_while(|a| a.as_str() != "--").any(|a| {
            matches!(
                a.as_str(),
                "-r" | "-R" | "--recursive" | "--dereference-recursive"
            ) || (a.starts_with('-')
                && !a.starts_with("--")
                && a[1..]
                    .chars()
                    .take_while(|c| !matches!(c, 'e' | 'f'))
                    .any(|c| matches!(c, 'r' | 'R')))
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
    prog == "tar" && tar_mode(args) == TarMode::Extract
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
            || arg.strip_prefix("-m").is_some_and(|r| !r.is_empty())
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
