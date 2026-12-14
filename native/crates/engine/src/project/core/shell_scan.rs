//! Platform-neutral shell command analyzer and central `se` administration
//! classifier for project folder protection (plan T1-10, T1-15, R2-F, R2-G).
#[path = "shell_scan_classify.rs"]
mod classify;
#[path = "shell_scan_parse.rs"]
mod parse;

pub use classify::base_program;
pub use parse::{ShellDialect, MAX_DIRS, MAX_NESTING};
use classify::{
    classify_command_args, embedded_script_body, is_archive_extract, looks_path_like,
    nested_shell_body, skip_wrappers, strip_file_url,
};
use parse::{parse_commands, Separator, SimpleCmd};
use std::collections::BTreeMap;

/// Input to the shell analyzer: either literal `argv` (no shell quoting) or a
/// shell command line with explicit dialect.
#[derive(Clone, Debug)]
pub enum ShellInput<'a> {
    Argv {
        program: &'a str,
        args: &'a [String],
    },
    Command {
        text: &'a str,
        dialect: ShellDialect,
    },
}

/// Effect classification of one extracted path candidate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CandidateKind {
    WorkingDir,
    WriteEntry,
    WriteTree,
    ReadTree,
    ReadEntry,
    EmbeddedScript,
}

/// One path or script candidate extracted from a command together with every
/// possible working directory active at that point in the command's control flow.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PathCandidate {
    pub base_dirs: Vec<String>,
    pub raw: String,
    pub kind: CandidateKind,
}

/// Output of analyzing one shell invocation.
#[derive(Clone, Debug, Default)]
pub struct ScanReport {
    pub candidates: Vec<PathCandidate>,
    pub command_words: Vec<Vec<String>>,
    /// True when the command defines shell state (alias/function/eval/source/export/set)
    /// that prevents static verification of subsequent commands in a persistent session.
    pub env_taints_session: bool,
    /// Set on budget overflow or unparseable complexity (fail-closed!).
    pub uncertain: Option<String>,
}

/// Analyzes `input` starting from `base_dirs` with `vars` (inherited + call `env`).
pub fn scan_shell(
    input: ShellInput<'_>,
    base_dirs: &[String],
    vars: &BTreeMap<String, String>,
) -> ScanReport {
    let mut report = ScanReport::default();
    let mut dirs = dedup_bounded(base_dirs.to_vec());
    match input {
        ShellInput::Argv { program, args } => {
            let mut words = Vec::with_capacity(args.len() + 1);
            words.push(program.to_string());
            words.extend(args.iter().cloned());
            let cmd = SimpleCmd {
                sep: Separator::Start,
                open_subshells: 0,
                close_subshells: 0,
                assignments: Vec::new(),
                words,
                redirs: Vec::new(),
                has_dynamic_sub: false,
            };
            let mut dir_stack = Vec::new();
            let mut prev_dirs = dirs.clone();
            analyze_cmd(&cmd, &mut dirs, &mut prev_dirs, &mut dir_stack, vars, 0, &mut report);
        }
        ShellInput::Command { text, dialect } => {
            scan_command_text(text, dialect, &mut dirs, vars, 0, &mut report);
        }
    }
    report
}

fn scan_command_text(
    text: &str,
    dialect: ShellDialect,
    dirs: &mut Vec<String>,
    vars: &BTreeMap<String, String>,
    depth: usize,
    report: &mut ScanReport,
) {
    if depth >= MAX_NESTING {
        report.uncertain =
            Some("Verschachtelte Shell-Aufrufe überschreiten die Analysetiefe.".into());
        return;
    }
    let commands = match parse_commands(text, dialect, vars) {
        Ok(cmds) => cmds,
        Err(reason) => {
            report.uncertain = Some(reason);
            return;
        }
    };
    let mut subshell_saves: Vec<(Vec<String>, Vec<Vec<String>>)> = Vec::new();
    let mut dir_stack: Vec<Vec<String>> = Vec::new();
    let mut prev_dirs = dirs.clone();

    for cmd in &commands {
        if report.uncertain.is_some() {
            return;
        }
        for _ in 0..cmd.open_subshells {
            subshell_saves.push((dirs.clone(), dir_stack.clone()));
        }
        match cmd.sep {
            Separator::Start | Separator::And => {}
            Separator::Or => *dirs = prev_dirs.clone(),
            Separator::Seq => {
                if *dirs != prev_dirs {
                    let mut merged = prev_dirs.clone();
                    for d in dirs.iter() {
                        if !merged.contains(d) {
                            merged.push(d.clone());
                        }
                    }
                    if merged.len() > MAX_DIRS {
                        report.uncertain =
                            Some("Zu viele mögliche Arbeitsverzeichnisse im Shell-Befehl.".into());
                        return;
                    }
                    *dirs = merged;
                }
            }
        }
        prev_dirs = dirs.clone();
        analyze_cmd(cmd, dirs, &mut prev_dirs, &mut dir_stack, vars, depth, report);
        for _ in 0..cmd.close_subshells {
            if let Some((saved_dirs, saved_stack)) = subshell_saves.pop() {
                *dirs = saved_dirs;
                dir_stack = saved_stack;
                prev_dirs = dirs.clone();
            }
        }
    }
}

fn analyze_cmd(
    cmd: &SimpleCmd,
    shell_dirs: &mut Vec<String>,
    prev_dirs: &mut Vec<String>,
    dir_stack: &mut Vec<Vec<String>>,
    vars: &BTreeMap<String, String>,
    depth: usize,
    report: &mut ScanReport,
) {
    if !cmd.assignments.is_empty() {
        report.env_taints_session = true;
        for (_, val) in &cmd.assignments {
            if looks_path_like(val) {
                report.candidates.push(PathCandidate {
                    base_dirs: shell_dirs.clone(),
                    raw: val.clone(),
                    kind: CandidateKind::WriteEntry,
                });
            }
        }
    }
    for redir in &cmd.redirs {
        if !redir.target.is_empty() && !redir.target.starts_with('&') && redir.target != "/dev/null"
        {
            report.candidates.push(PathCandidate {
                base_dirs: shell_dirs.clone(),
                raw: strip_file_url(&redir.target),
                kind: if redir.is_write {
                    CandidateKind::WriteEntry
                } else {
                    CandidateKind::ReadEntry
                },
            });
        }
    }
    if cmd.words.is_empty() {
        return;
    }
    report.command_words.push(cmd.words.clone());

    let prog_idx = skip_wrappers(&cmd.words);
    if prog_idx >= cmd.words.len() {
        return;
    }
    let raw_prog = &cmd.words[prog_idx];
    let prog = base_program(raw_prog);
    let args = &cmd.words[prog_idx + 1..];

    if raw_prog.contains(['/', '\\']) {
        report.candidates.push(PathCandidate {
            base_dirs: shell_dirs.clone(),
            raw: strip_file_url(raw_prog),
            kind: CandidateKind::WriteEntry,
        });
    }
    if matches!(
        prog.as_str(),
        "alias" | "unalias" | "function" | "eval" | "source" | "." | "export" | "set" | "unset"
            | "set-alias" | "new-alias" | "invoke-expression" | "iex"
    ) {
        report.env_taints_session = true;
    }
    if matches!(prog.as_str(), "cd" | "chdir" | "set-location" | "sl") {
        let target = args
            .iter()
            .find(|a| !a.starts_with('-') || a.as_str() == "-")
            .cloned()
            .unwrap_or_else(|| "~".into());
        report.candidates.push(PathCandidate {
            base_dirs: shell_dirs.clone(),
            raw: target.clone(),
            kind: CandidateKind::WorkingDir,
        });
        let next = advance_dirs(shell_dirs, &target);
        if next.len() > MAX_DIRS {
            report.uncertain = Some("Zu viele Zielverzeichnisse nach cd.".into());
            return;
        }
        *prev_dirs = shell_dirs.clone();
        *shell_dirs = next;
        return;
    }
    if matches!(prog.as_str(), "pushd" | "push-location") {
        dir_stack.push(shell_dirs.clone());
        if let Some(target) = args.iter().find(|a| !a.starts_with('-')) {
            report.candidates.push(PathCandidate {
                base_dirs: shell_dirs.clone(),
                raw: target.clone(),
                kind: CandidateKind::WorkingDir,
            });
            let next = advance_dirs(shell_dirs, target);
            if next.len() > MAX_DIRS {
                report.uncertain = Some("Zu viele Zielverzeichnisse nach pushd.".into());
                return;
            }
            *prev_dirs = shell_dirs.clone();
            *shell_dirs = next;
        }
        return;
    }
    if matches!(prog.as_str(), "popd" | "pop-location") {
        if let Some(restored) = dir_stack.pop() {
            *prev_dirs = shell_dirs.clone();
            *shell_dirs = restored;
        }
        return;
    }

    let mut cmd_dirs = shell_dirs.clone();
    let mut arg_skip = vec![false; args.len()];
    let mut local_dir_flags = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if let Some(val) = a
            .strip_prefix("--chdir=")
            .or_else(|| a.strip_prefix("--cwd="))
            .or_else(|| a.strip_prefix("--work-tree="))
            .or_else(|| a.strip_prefix("--git-dir="))
            .or_else(|| a.strip_prefix("--directory="))
        {
            arg_skip[i] = true;
            local_dir_flags.push(val.to_string());
        } else if matches!(
            a.as_str(),
            "-C" | "--chdir" | "--cwd" | "--work-tree" | "--git-dir" | "--directory"
        ) {
            arg_skip[i] = true;
            if let Some(next) = args.get(i + 1) {
                arg_skip[i + 1] = true;
                local_dir_flags.push(next.clone());
                i += 1;
            }
        } else if a.starts_with("-C") && a.len() > 2 {
            arg_skip[i] = true;
            local_dir_flags.push(a[2..].to_string());
        }
        i += 1;
    }
    for dir_arg in &local_dir_flags {
        let kind = if is_archive_extract(&prog, args) {
            CandidateKind::WriteTree
        } else {
            CandidateKind::WorkingDir
        };
        report.candidates.push(PathCandidate {
            base_dirs: cmd_dirs.clone(),
            raw: strip_file_url(dir_arg),
            kind,
        });
        let next = advance_dirs(&cmd_dirs, dir_arg);
        if next.len() > MAX_DIRS {
            report.uncertain = Some("Zu viele Zielverzeichnisse nach -C.".into());
            return;
        }
        cmd_dirs = next;
    }

    if let Some((sub_dialect, body)) = nested_shell_body(&prog, args) {
        let mut sub_dirs = cmd_dirs.clone();
        scan_command_text(body, sub_dialect, &mut sub_dirs, vars, depth + 1, report);
        return;
    }
    if let Some(body) = embedded_script_body(&prog, args) {
        report.candidates.push(PathCandidate {
            base_dirs: cmd_dirs.clone(),
            raw: body.to_string(),
            kind: CandidateKind::EmbeddedScript,
        });
    }
    classify_command_args(&prog, args, &arg_skip, &cmd_dirs, report);
}

/// Extracts quoted string literals from an embedded script (e.g.
/// `open('CreativeToolsHub/a','w')`) so relative script paths can be checked
/// against `cmd_dirs` (plan T1-10).
pub fn extract_script_path_tokens(script: &str) -> Vec<String> {
    let mut out = Vec::new();
    let chars: Vec<char> = script.chars().collect();
    let mut i = 0;
    while i < chars.len() && out.len() < 128 {
        if matches!(chars[i], '\'' | '"' | '`') {
            let quote = chars[i];
            i += 1;
            let mut buf = String::new();
            while i < chars.len() && chars[i] != quote {
                if chars[i] == '\\' && i + 1 < chars.len() {
                    buf.push(chars[i + 1]);
                    i += 2;
                    continue;
                }
                buf.push(chars[i]);
                i += 1;
            }
            if i < chars.len() {
                i += 1;
            }
            let trimmed = buf.trim();
            if !trimmed.is_empty() && !trimmed.contains('\n') && looks_path_like(trimmed) {
                out.push(strip_file_url(trimmed));
            }
        } else {
            i += 1;
        }
    }
    out
}

fn advance_dirs(current: &[String], target: &str) -> Vec<String> {
    if target.is_empty() || target == "-" {
        return current.to_vec();
    }
    let abs = target.starts_with(['/', '\\'])
        || target.starts_with('~')
        || (target.as_bytes().len() >= 2 && target.as_bytes()[1] == b':');
    if abs {
        return vec![target.to_string()];
    }
    let mut next = Vec::with_capacity(current.len());
    for base in current {
        let sep = if base.contains('\\') && !base.contains('/') { '\\' } else { '/' };
        let b = base.trim_end_matches(['/', '\\']);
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

fn dedup_bounded(list: Vec<String>) -> Vec<String> {
    let mut out = Vec::new();
    for item in list {
        if !out.contains(&item) {
            out.push(item);
        }
    }
    out
}

/// Central `se` administration classifier shared by `se hook`, `mcp/shell_tool_guard.rs`
/// and `mcp/cli_tool.rs` (plan T1-15, R2-F).
pub fn se_admin_refusal(
    words: &[String],
    protection_active: bool,
    mcp_context: bool,
) -> Option<String> {
    for (at, word) in words.iter().enumerate() {
        if base_program(word) != "se" {
            continue;
        }
        let help = words[at + 1..].iter().any(|w| w == "--help" || w == "-h");
        let rest: Vec<&str> = words[at + 1..]
            .iter()
            .map(String::as_str)
            .filter(|w| !w.starts_with('-') || *w == "--help" || *w == "-h")
            .take(3)
            .collect();
        match rest.as_slice() {
            ["masks", "list" | "status" | "--help" | "-h", ..] | ["masks"] if help => {}
            ["masks", "list" | "status"] => {}
            ["masks", ..] if !help => {
                return Some(
                    "`se masks` is for the user at a terminal or in the desktop app; use the `masks` tool to list lists and add lists, entries and guarded folders".into(),
                );
            }
            ["elevated", ..] => {
                return Some(
                    "`se elevated` is an internal helper of se; give `elevated: true` to run a command with administrator or root rights".into(),
                );
            }
            ["hook", ..] => {
                return Some("`se hook` is the agent host's hook, not a command".into());
            }
            ["plugin", "uninstall" | "retire-installation", ..] => {
                return Some(
                    "removing the agent plugin is for the user; run `se plugin uninstall` in a terminal".into(),
                );
            }
            ["plugin", "install", ..] if protection_active => {
                return Some(
                    "changing agent plugin hooks while Smart Explorer project protection is active is for the user in a terminal".into(),
                );
            }
            ["project", "view-run", ..] if mcp_context || protection_active => {
                return Some("Use project view_ghost, then shell in the bound MCP session".into());
            }
            ["project", "protect", ..] if !help => {
                return Some(
                    "`se project protect` is restricted to the user at a terminal; agents cannot alter project folder protection".into(),
                );
            }
            ["project", "protect-system", "list" | "--help" | "-h", ..] => {}
            ["project", "protect-system", ..] if !help => {
                return Some(
                    "`se project protect-system` is restricted to the administrator at a terminal; agents cannot alter the system protection registry".into(),
                );
            }
            ["project", "leave", ..] if protection_active && !mcp_context && !help => {
                return Some(
                    "`se project leave` in a shell is blocked while Smart Explorer project protection is active; manage protected projects in a user terminal".into(),
                );
            }
            _ => {}
        }
    }
    None
}
