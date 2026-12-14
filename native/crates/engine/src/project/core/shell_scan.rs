//! Platform-neutral shell command analyzer and central `se` administration
//! classifier for project folder protection (plan T1-10, T1-15, R2-F, R2-G).
#[path = "shell_scan_admin.rs"]
mod admin;
#[path = "shell_scan_classify.rs"]
mod classify;
#[path = "shell_scan_flow.rs"]
mod flow;
#[path = "shell_scan_parse.rs"]
mod parse;

pub use admin::{extract_script_path_tokens, se_admin_refusal};
pub use classify::base_program;
use classify::{
    classify_command_args, embedded_script_body, is_archive_extract, looks_path_like,
    nested_shell_body, skip_wrappers, strip_file_url,
};
use flow::{advance_dirs, dedup_dirs, handle_dir_builtin, sync_pwd_for_dialect};
use parse::{
    expand_cmd, parse_raw_commands, raw_cmd_mentions_pwd, ScanBudget, Separator, SimpleCmd,
};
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
    let raw_commands = match parse_raw_commands(text, dialect, budget) {
        Ok(cmds) => cmds,
        Err(reason) => {
            report.uncertain = Some(reason);
            return;
        }
    };
    let mut env_vars = vars.clone();
    let mut ps_vars = BTreeMap::new();
    let mut subshell_saves: Vec<(
        Vec<String>,
        Vec<Vec<String>>,
        BTreeMap<String, String>,
        BTreeMap<String, String>,
    )> = Vec::new();
    let mut dir_stack: Vec<Vec<String>> = Vec::new();
    let mut prev_dirs = dirs.clone();

    for raw_cmd in &raw_commands {
        if report.uncertain.is_some() {
            return;
        }
        for _ in 0..raw_cmd.open_subshells {
            subshell_saves.push((
                dirs.clone(),
                dir_stack.clone(),
                env_vars.clone(),
                ps_vars.clone(),
            ));
        }
        match raw_cmd.sep {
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
        // Expand variables per command using live `dirs` for POSIX `PWD` / PowerShell `$PWD` (R5-05).
        if dirs.len() > 1 && raw_cmd_mentions_pwd(raw_cmd, dialect) {
            let start_dirs = dirs.clone();
            let mut merged_dirs = Vec::new();
            for d in &start_dirs {
                let mut branch_env = env_vars.clone();
                let mut branch_ps = ps_vars.clone();
                sync_pwd_for_dialect(dialect, Some(d), &mut branch_env, &mut branch_ps);
                let cmd =
                    match expand_cmd(raw_cmd, dialect, &mut branch_env, &mut branch_ps, budget) {
                        Ok(c) => c,
                        Err(reason) => {
                            report.uncertain = Some(reason);
                            return;
                        }
                    };
                let mut branch_dirs = vec![d.clone()];
                let mut branch_prev = branch_dirs.clone();
                if !cmd.assignments.is_empty() {
                    report.uncertain = Some(
                        "Variablenzuweisung mit mehrdeutigem PWD kann nicht sicher statisch geprüft werden."
                            .into(),
                    );
                    return;
                }
                analyze_cmd(
                    &cmd,
                    dialect,
                    &mut branch_dirs,
                    &mut branch_prev,
                    &mut dir_stack.clone(),
                    &branch_env,
                    depth,
                    budget,
                    report,
                );
                for nd in branch_dirs {
                    if !merged_dirs.contains(&nd) {
                        merged_dirs.push(nd);
                    }
                }
                if merged_dirs.len() > MAX_DIRS {
                    report.uncertain =
                        Some("Zu viele mögliche Arbeitsverzeichnisse im Shell-Befehl.".into());
                    return;
                }
            }
            if !merged_dirs.is_empty() {
                *dirs = merged_dirs;
            }
        } else {
            let single_pwd = (dirs.len() == 1).then(|| dirs[0].as_str());
            sync_pwd_for_dialect(dialect, single_pwd, &mut env_vars, &mut ps_vars);
            let cmd = match expand_cmd(raw_cmd, dialect, &mut env_vars, &mut ps_vars, budget) {
                Ok(c) => c,
                Err(reason) => {
                    report.uncertain = Some(reason);
                    return;
                }
            };
            analyze_cmd(
                &cmd,
                dialect,
                dirs,
                &mut prev_dirs,
                &mut dir_stack,
                &env_vars,
                depth,
                budget,
                report,
            );
        }
        for _ in 0..raw_cmd.close_subshells {
            if let Some((saved_dirs, saved_stack, saved_env, saved_ps)) = subshell_saves.pop() {
                *dirs = saved_dirs;
                dir_stack = saved_stack;
                env_vars = saved_env;
                ps_vars = saved_ps;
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
    if handle_dir_builtin(
        &prog, args, dialect, shell_dirs, prev_dirs, dir_stack, report,
    ) {
        return;
    }

    let mut cmd_dirs = shell_dirs.clone();
    let mut arg_skip = vec![false; args.len()];
    // Search tools use `-C` for context lines, NOT chdir (Tor 2 R5-04).
    let is_search_tool = matches!(prog.as_str(), "rg" | "grep" | "egrep" | "fgrep" | "ag");
    let mut local_dir_flags = Vec::new();
    let mut i = 0;
    while !is_search_tool && i < args.len() {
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
