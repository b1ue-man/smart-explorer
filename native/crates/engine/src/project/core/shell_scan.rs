//! Platform-neutral shell command analyzer and central `se` administration
//! classifier for project folder protection (plan T1-10, T1-15, R2-F, R2-G).
#[path = "shell_scan_admin.rs"]
mod admin;
#[path = "shell_scan_classify.rs"]
mod classify;
#[path = "shell_scan_parse.rs"]
mod parse;

pub use admin::{extract_script_path_tokens, se_admin_refusal};
pub use classify::base_program;
use classify::{
    classify_command_args, embedded_script_body, is_archive_extract, looks_path_like,
    nested_shell_body, skip_wrappers, strip_file_url,
};
use parse::{parse_commands, ScanBudget, Separator, SimpleCmd};
pub use parse::{ShellDialect, MAX_DIRS, MAX_NESTING};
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
/// Enforces a single unified budget over `base_dirs`, `argv`, nested shells and
/// command substitutions (Tor 2 T2-08).
pub fn scan_shell(
    input: ShellInput<'_>,
    base_dirs: &[String],
    vars: &BTreeMap<String, String>,
) -> ScanReport {
    let mut report = ScanReport::default();
    let mut dirs = dedup_dirs(base_dirs);
    if dirs.len() > MAX_DIRS {
        report.uncertain = Some(
            "Ausgangsverzeichnisse überschreiten das Analysebudget (zu viele Verzeichnisse)."
                .into(),
        );
        return report;
    }
    let mut budget = ScanBudget::default();
    if let Err(reason) = budget.charge_initial_vars(vars) {
        report.uncertain = Some(reason);
        return report;
    }
    match input {
        ShellInput::Argv { program, args } => {
            if let Err(reason) = budget
                .charge_tokens(args.len().saturating_add(1))
                .and_then(|()| budget.charge_command())
            {
                report.uncertain = Some(reason);
                return report;
            }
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
                first_word_has_sub: false,
                sub_commands: Vec::new(),
            };
            let mut dir_stack = Vec::new();
            let mut prev_dirs = dirs.clone();
            analyze_cmd(
                &cmd,
                ShellDialect::Posix,
                &mut dirs,
                &mut prev_dirs,
                &mut dir_stack,
                vars,
                0,
                &mut budget,
                &mut report,
            );
        }
        ShellInput::Command { text, dialect } => {
            scan_command_text(text, dialect, &mut dirs, vars, 0, &mut budget, &mut report);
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
    budget: &mut ScanBudget,
    report: &mut ScanReport,
) {
    if depth >= MAX_NESTING {
        report.uncertain =
            Some("Verschachtelte Shell-Aufrufe überschreiten die Analysetiefe.".into());
        return;
    }
    let commands = match parse_commands(text, dialect, vars, budget) {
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
        analyze_cmd(
            cmd,
            dialect,
            dirs,
            &mut prev_dirs,
            &mut dir_stack,
            vars,
            depth,
            budget,
            report,
        );
        for _ in 0..cmd.close_subshells {
            if let Some((saved_dirs, saved_stack)) = subshell_saves.pop() {
                *dirs = saved_dirs;
                dir_stack = saved_stack;
                prev_dirs = dirs.clone();
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn analyze_cmd(
    cmd: &SimpleCmd,
    dialect: ShellDialect,
    shell_dirs: &mut Vec<String>,
    prev_dirs: &mut Vec<String>,
    dir_stack: &mut Vec<Vec<String>>,
    vars: &BTreeMap<String, String>,
    depth: usize,
    budget: &mut ScanBudget,
    report: &mut ScanReport,
) {
    for sub in &cmd.sub_commands {
        let mut sub_dirs = shell_dirs.clone();
        scan_command_text(sub, dialect, &mut sub_dirs, vars, depth + 1, budget, report);
        if report.uncertain.is_some() {
            return;
        }
    }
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
        if cmd.has_dynamic_sub {
            report.uncertain = Some(
                "Dynamische Befehls-Substitution (`$(...)`/Backticks) kann nicht sicher statisch geprüft werden.".into(),
            );
        }
        return;
    }
    report.command_words.push(cmd.words.clone());

    let prog_idx = skip_wrappers(&cmd.words);
    if prog_idx >= cmd.words.len() {
        if cmd.has_dynamic_sub {
            report.uncertain = Some(
                "Dynamische Befehls-Substitution (`$(...)`/Backticks) kann nicht sicher statisch geprüft werden.".into(),
            );
        }
        return;
    }
    let raw_prog = &cmd.words[prog_idx];
    let prog = base_program(raw_prog);
    let args = &cmd.words[prog_idx + 1..];

    if cmd.has_dynamic_sub {
        let pure_output = cmd.assignments.is_empty()
            && cmd.redirs.is_empty()
            && !cmd.first_word_has_sub
            && prog_idx == 0
            && matches!(prog.as_str(), "echo" | "printf" | "true" | "false");
        if !pure_output {
            report.uncertain = Some(
                "Dynamische Befehls-Substitution (`$(...)`/Backticks) in datei-/verzeichnisbezogenem Befehl kann nicht sicher statisch geprüft werden.".into(),
            );
            return;
        }
    }

    if raw_prog.contains(['/', '\\']) {
        report.candidates.push(PathCandidate {
            base_dirs: shell_dirs.clone(),
            raw: strip_file_url(raw_prog),
            kind: CandidateKind::WriteEntry,
        });
    }
    if matches!(
        prog.as_str(),
        "alias"
            | "unalias"
            | "function"
            | "eval"
            | "source"
            | "."
            | "export"
            | "set"
            | "unset"
            | "set-alias"
            | "new-alias"
            | "invoke-expression"
            | "iex"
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
        let next = advance_dirs(shell_dirs, &target, dialect);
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
            let next = advance_dirs(shell_dirs, target, dialect);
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
        } else if let Some(rest) = a.strip_prefix("-C") {
            if !rest.is_empty() {
                arg_skip[i] = true;
                local_dir_flags.push(rest.to_string());
            }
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
        let next = advance_dirs(&cmd_dirs, dir_arg, dialect);
        if next.len() > MAX_DIRS {
            report.uncertain = Some("Zu viele Zielverzeichnisse nach -C.".into());
            return;
        }
        cmd_dirs = next;
    }

    if let Some((sub_dialect, body)) = nested_shell_body(&prog, args) {
        let mut sub_dirs = cmd_dirs.clone();
        scan_command_text(
            body,
            sub_dialect,
            &mut sub_dirs,
            vars,
            depth + 1,
            budget,
            report,
        );
        return;
    }
    if let Some(body) = embedded_script_body(&prog, args) {
        report.candidates.push(PathCandidate {
            base_dirs: cmd_dirs.clone(),
            raw: body.to_string(),
            kind: CandidateKind::EmbeddedScript,
        });
    }
    let before_cands = report.candidates.len();
    classify_command_args(&prog, args, &arg_skip, &cmd_dirs, report);
    classify::emit_implicit_cwd_candidate(
        &prog,
        args,
        report.candidates.len() > before_cands,
        cmd_dirs,
        report,
    );
}

fn advance_dirs(current: &[String], target: &str, dialect: ShellDialect) -> Vec<String> {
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

fn dedup_dirs(list: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for item in list {
        if !out.contains(item) {
            out.push(item.clone());
        }
    }
    out
}
