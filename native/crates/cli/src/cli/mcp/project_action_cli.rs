//! Typed clap subcommand guard for MCP `se <args>` invocations
//! (split from `project_action_guard.rs`, Tor 2 T2-01, T2-09 & R2-9).
//!
//! Uses real `crate::cli` clap definitions (`ProjectArgs`, `ShellArgs`,
//! `ExecArgs`, `ReplaceArgs`, `GrepArgs`, `AnalyzeArgs`) plus 1:1 typed
//! mirrors (`project_action_cli_parse.rs`) so every flag (`--env`, `--shell`,
//! `--shell-kind`, `--cwd`, `--resume-job`, `--dry-run`, `--undo`,
//! `--history`) is parsed identically to `se`. Because `cli_tool.rs` spawns a
//! raw `se` child process without a handle-bound `GuardedBackend`, local
//! mutating file/shell operations are directed to dedicated handle-bound MCP
//! tools whenever `GhostOnly`/`Strict`/`Unreadable` is active, while
//! remote-only, read-only, and `SeOnly` MCP operations remain allowed
//! (plan §2.5, Plan:42/161/177).
#[path = "project_action_cli_parse.rs"]
mod parse;

use self::parse::{
    default_dialect, is_local_or_project, is_remote_selector, parse_cli_project_typed,
    parse_env_pairs, parse_typed, CliAnalyzeParse, CliExecParse, CliGrepParse, CliLsParse,
    CliPathParse, CliRemoveParse, CliReplaceParse, CliSearchParse, CliShellParse, CliTransferParse,
};
use super::{abs_local, check_guarded, join_relative};
use crate::cli::mcp::shell_protect::check_local_stdin;
use crate::project::{
    check_direct_access, evaluate_shell, is_project_locator, parse_locator, se_admin_refusal,
    AccessKind, AccessReach, ProjectProtection, ProjectStore, ProtectionSnapshot, ShellDialect,
    ShellInput,
};
use std::path::{Path, PathBuf};

/// Checks an MCP `se <arguments>` invocation (with optional `stdin`).
pub(in crate::cli::mcp) fn check_se_cli_args(
    store: &ProjectStore,
    snapshot: &ProtectionSnapshot,
    arguments: &[String],
    stdin: Option<&str>,
) -> Result<(), String> {
    let mut words = Vec::with_capacity(arguments.len() + 1);
    words.push("se".to_string());
    words.extend(arguments.iter().cloned());
    if let Some(reason) = se_admin_refusal(&words, snapshot.is_enforcing(), true) {
        return Err(reason);
    }
    let Some(first) = arguments.first() else {
        return Ok(());
    };
    if first.starts_with('-') {
        return Ok(());
    }
    let sub = first.to_ascii_lowercase();
    let tail = &arguments[1..];
    if sub == "project" {
        let guarded = parse_cli_project_typed(tail)?;
        check_guarded(store, snapshot, guarded)?;
        check_stdin(snapshot, stdin)?;
        return Ok(());
    }
    if !snapshot.is_enforcing() && snapshot.unreadable_reason().is_none() {
        return Ok(());
    }
    match sub.as_str() {
        "shell" => check_se_shell(snapshot, tail, stdin),
        "exec" => check_se_exec(snapshot, tail, stdin),
        "cp" | "get" | "put" => check_se_copy(store, snapshot, &sub, tail, stdin),
        "mv" => check_se_move(store, snapshot, tail, stdin),
        "rm" => check_se_remove(store, snapshot, tail, stdin),
        "mkdir" => check_se_mkdir(store, snapshot, tail, stdin),
        "replace" => check_se_replace(store, snapshot, tail, stdin),
        "ls" | "stat" | "cat" | "search" | "grep" | "analyze" => {
            check_se_read_subcommand(store, snapshot, &sub, tail)
        }
        _ => Ok(()),
    }
}

fn check_se_shell(
    snapshot: &ProtectionSnapshot,
    tail: &[String],
    stdin: Option<&str>,
) -> Result<(), String> {
    let Some(parsed) = parse_typed::<CliShellParse>("shell", tail)? else {
        return Ok(());
    };
    let args = parsed.args;
    if args.list {
        return Ok(());
    }
    if let Some(reason) = snapshot.unreadable_reason() {
        return Err(format!(
            "Smart Explorer Projektschutz (fail-closed): {reason} – `se shell` verweigert."
        ));
    }
    if args.attach.is_some() {
        return Err(
            "Smart Explorer Projektschutz: `se shell --attach` ist bei aktivem Projektschutz verweigert – nutze das dedizierte MCP-Tool `shell`."
                .into(),
        );
    }
    if args.target.as_deref().is_some_and(is_remote_selector) {
        return Ok(());
    }
    if snapshot.max_effective_level() >= ProjectProtection::GhostOnly {
        return Err(
            "Smart Explorer Projektschutz: `se shell` ohne explizites Remote-Ziel ist bei aktivem Projektschutz verweigert – nutze das dedizierte MCP-Tool `shell`."
                .into(),
        );
    }
    let env = parse_env_pairs(&args.env)?;
    let base_dirs = resolve_base_dirs(args.cwd.as_deref())?;
    let (refusal, _) = evaluate_shell(
        snapshot,
        ShellInput::Command {
            text: stdin.unwrap_or(""),
            dialect: default_dialect(),
        },
        &base_dirs,
        &env,
        ProjectProtection::GhostOnly,
        true,
        None,
    );
    if let Some(reason) = refusal {
        return Err(reason);
    }
    check_stdin(snapshot, stdin)
}

fn check_se_exec(
    snapshot: &ProtectionSnapshot,
    tail: &[String],
    stdin: Option<&str>,
) -> Result<(), String> {
    let Some(parsed) = parse_typed::<CliExecParse>("exec", tail)? else {
        return Ok(());
    };
    let args = parsed.args;
    if let Some(reason) = snapshot.unreadable_reason() {
        return Err(format!(
            "Smart Explorer Projektschutz (fail-closed): {reason} – `se exec` verweigert."
        ));
    }
    if args.target.as_deref().is_some_and(is_remote_selector) {
        return Ok(());
    }
    let env = parse_env_pairs(&args.env)?;
    let base_dirs = resolve_base_dirs(args.cwd.as_deref())?;
    let dialect = match args.shell_kind.as_deref() {
        Some("powershell") => ShellDialect::PowerShell,
        Some("cmd") => ShellDialect::Cmd,
        Some("sh") => ShellDialect::Posix,
        _ => default_dialect(),
    };
    let input = match (args.shell.as_deref(), args.argv.split_first()) {
        (Some(cmd), _) => ShellInput::Command { text: cmd, dialect },
        (None, Some((prog, rest))) => ShellInput::Argv {
            program: prog,
            args: rest,
        },
        (None, None) => ShellInput::Command { text: "", dialect },
    };
    let (refusal, _) = evaluate_shell(
        snapshot,
        input,
        &base_dirs,
        &env,
        ProjectProtection::GhostOnly,
        true,
        None,
    );
    if let Some(reason) = refusal {
        return Err(reason);
    }
    check_stdin(snapshot, stdin)?;
    if snapshot.max_effective_level() >= ProjectProtection::GhostOnly {
        return Err(
            "Smart Explorer Projektschutz: `se exec` ohne explizites Remote-Ziel ist bei aktivem Projektschutz verweigert – nutze das dedizierte MCP-Tool `exec` oder `shell`."
                .into(),
        );
    }
    Ok(())
}

fn check_se_copy(
    store: &ProjectStore,
    snapshot: &ProtectionSnapshot,
    sub: &str,
    tail: &[String],
    stdin: Option<&str>,
) -> Result<(), String> {
    let Some(args) = parse_typed::<CliTransferParse>(sub, tail)? else {
        return Ok(());
    };
    if let Some(reason) = snapshot.unreadable_reason() {
        return Err(format!(
            "Smart Explorer Projektschutz (fail-closed): {reason} – `se {sub}` verweigert."
        ));
    }
    if args.resume_job.is_some() && requires_bound_guard(snapshot) {
        return Err(format!(
            "Smart Explorer Projektschutz: `se {sub} --resume-job` ist bei aktivem Projektschutz verweigert – nutze das dedizierte MCP-Tool `copy`."
        ));
    }
    let src_reach = if args.recursive {
        AccessReach::Tree
    } else {
        AccessReach::Entry
    };
    check_cli_target(store, snapshot, &args.src, src_reach, AccessKind::Read)?;
    check_transfer_dst(store, snapshot, &args.src, &args.dst)?;
    if is_local_or_project(&args.dst) && requires_bound_guard(snapshot) {
        return Err(format!(
            "Smart Explorer Projektschutz: lokale Schreiboperation `se {sub}` hat keinen gebundenen Handle-Guard – nutze das dedizierte MCP-Tool `copy`."
        ));
    }
    check_stdin(snapshot, stdin)
}

fn check_se_move(
    store: &ProjectStore,
    snapshot: &ProtectionSnapshot,
    tail: &[String],
    stdin: Option<&str>,
) -> Result<(), String> {
    let Some(args) = parse_typed::<CliTransferParse>("mv", tail)? else {
        return Ok(());
    };
    if let Some(reason) = snapshot.unreadable_reason() {
        return Err(format!(
            "Smart Explorer Projektschutz (fail-closed): {reason} – `se mv` verweigert."
        ));
    }
    if args.resume_job.is_some() && requires_bound_guard(snapshot) {
        return Err(
            "Smart Explorer Projektschutz: `se mv --resume-job` ist bei aktivem Projektschutz verweigert – nutze das dedizierte MCP-Tool `move`."
                .into(),
        );
    }
    check_cli_target(
        store,
        snapshot,
        &args.src,
        AccessReach::Tree,
        AccessKind::Write,
    )?;
    check_transfer_dst(store, snapshot, &args.src, &args.dst)?;
    if (is_local_or_project(&args.src) || is_local_or_project(&args.dst))
        && requires_bound_guard(snapshot)
    {
        return Err(
            "Smart Explorer Projektschutz: lokale Verschiebung `se mv` hat keinen gebundenen Handle-Guard – nutze das dedizierte MCP-Tool `move`."
                .into(),
        );
    }
    check_stdin(snapshot, stdin)
}

fn check_se_remove(
    store: &ProjectStore,
    snapshot: &ProtectionSnapshot,
    tail: &[String],
    stdin: Option<&str>,
) -> Result<(), String> {
    let Some(args) = parse_typed::<CliRemoveParse>("rm", tail)? else {
        return Ok(());
    };
    if let Some(reason) = snapshot.unreadable_reason() {
        return Err(format!(
            "Smart Explorer Projektschutz (fail-closed): {reason} – `se rm` verweigert."
        ));
    }
    check_cli_target(
        store,
        snapshot,
        &args.target,
        AccessReach::Tree,
        AccessKind::Write,
    )?;
    if is_local_or_project(&args.target) && requires_bound_guard(snapshot) {
        return Err(
            "Smart Explorer Projektschutz: lokales Löschen `se rm` hat keinen gebundenen Handle-Guard – nutze das dedizierte MCP-Tool `remove`."
                .into(),
        );
    }
    check_stdin(snapshot, stdin)
}

fn check_se_mkdir(
    store: &ProjectStore,
    snapshot: &ProtectionSnapshot,
    tail: &[String],
    stdin: Option<&str>,
) -> Result<(), String> {
    let Some(args) = parse_typed::<CliPathParse>("mkdir", tail)? else {
        return Ok(());
    };
    if let Some(reason) = snapshot.unreadable_reason() {
        return Err(format!(
            "Smart Explorer Projektschutz (fail-closed): {reason} – `se mkdir` verweigert."
        ));
    }
    check_cli_target(
        store,
        snapshot,
        &args.target,
        AccessReach::Entry,
        AccessKind::Write,
    )?;
    if is_local_or_project(&args.target) && requires_bound_guard(snapshot) {
        return Err(
            "Smart Explorer Projektschutz: lokales `se mkdir` hat keinen gebundenen Handle-Guard – nutze das dedizierte MCP-Tool `mkdir`."
                .into(),
        );
    }
    check_stdin(snapshot, stdin)
}

fn check_se_replace(
    store: &ProjectStore,
    snapshot: &ProtectionSnapshot,
    tail: &[String],
    stdin: Option<&str>,
) -> Result<(), String> {
    let Some(parsed) = parse_typed::<CliReplaceParse>("replace", tail)? else {
        return Ok(());
    };
    let args = parsed.args;
    if let Some(reason) = snapshot.unreadable_reason() {
        return Err(format!(
            "Smart Explorer Projektschutz (fail-closed): {reason} – `se replace` verweigert."
        ));
    }
    if args.history && args.undo.is_none() && args.discard.is_none() {
        return Ok(());
    }
    if args.undo.is_some() && requires_bound_guard(snapshot) {
        return Err(
            "Smart Explorer Projektschutz: `se replace --undo` hat keinen gebundenen Handle-Guard – nutze das dedizierte MCP-Tool `replace`."
                .into(),
        );
    }
    if let Some(target) = args.target.as_deref() {
        let access = if args.dry_run {
            AccessKind::Read
        } else {
            AccessKind::Write
        };
        check_cli_target(store, snapshot, target, AccessReach::Tree, access)?;
        if !args.dry_run && is_local_or_project(target) && requires_bound_guard(snapshot) {
            return Err(
                "Smart Explorer Projektschutz: lokales `se replace` hat keinen gebundenen Handle-Guard – nutze das dedizierte MCP-Tool `replace`."
                    .into(),
            );
        }
    }
    check_stdin(snapshot, stdin)
}

fn check_se_read_subcommand(
    store: &ProjectStore,
    snapshot: &ProtectionSnapshot,
    sub: &str,
    tail: &[String],
) -> Result<(), String> {
    if snapshot.unreadable_reason().is_none()
        && snapshot.max_effective_level() < ProjectProtection::Strict
    {
        return Ok(());
    }
    let (target, reach) = match sub {
        "ls" => match parse_typed::<CliLsParse>(sub, tail)? {
            Some(a) => (
                a.target,
                if a.recursive {
                    AccessReach::Tree
                } else {
                    AccessReach::Entry
                },
            ),
            None => return Ok(()),
        },
        "stat" | "cat" => match parse_typed::<CliPathParse>(sub, tail)? {
            Some(a) => (a.target, AccessReach::Entry),
            None => return Ok(()),
        },
        "search" => match parse_typed::<CliSearchParse>(sub, tail)? {
            Some(a) => (a.target, AccessReach::Tree),
            None => return Ok(()),
        },
        "grep" => match parse_typed::<CliGrepParse>(sub, tail)? {
            Some(a) => (a.args.target, AccessReach::Tree),
            None => return Ok(()),
        },
        "analyze" => match parse_typed::<CliAnalyzeParse>(sub, tail)? {
            Some(a) => (a.args.target, AccessReach::Tree),
            None => return Ok(()),
        },
        _ => return Ok(()),
    };
    if let Some(reason) = snapshot.unreadable_reason() {
        return Err(format!(
            "Smart Explorer Projektschutz (fail-closed): {reason} – `se {sub}` verweigert."
        ));
    }
    check_cli_target(store, snapshot, &target, reach, AccessKind::Read)
}

fn check_transfer_dst(
    store: &ProjectStore,
    snapshot: &ProtectionSnapshot,
    src: &str,
    dst: &str,
) -> Result<(), String> {
    check_cli_target(store, snapshot, dst, AccessReach::Entry, AccessKind::Write)?;
    if !is_remote_selector(dst) && !is_project_locator(dst) {
        if let Ok(dst_path) = abs_local(dst) {
            if dst_path.is_dir() {
                if let Some(name) = Path::new(src).file_name() {
                    check_direct_access(
                        snapshot,
                        &dst_path.join(name),
                        AccessReach::Entry,
                        ProjectProtection::GhostOnly,
                        AccessKind::Write,
                    )?;
                }
            }
        }
    }
    Ok(())
}

fn check_cli_target(
    store: &ProjectStore,
    snapshot: &ProtectionSnapshot,
    raw: &str,
    reach: AccessReach,
    access: AccessKind,
) -> Result<(), String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    if is_project_locator(trimmed) {
        let loc = parse_locator(trimmed)?;
        let record = store.find(&loc.project)?;
        let path = join_relative(Path::new(&record.root), &loc.path);
        return check_direct_access(snapshot, &path, reach, ProjectProtection::GhostOnly, access);
    }
    if is_remote_selector(trimmed) {
        return Ok(());
    }
    let path = abs_local(trimmed)?;
    check_direct_access(snapshot, &path, reach, ProjectProtection::GhostOnly, access)
}

fn requires_bound_guard(snapshot: &ProtectionSnapshot) -> bool {
    snapshot.is_enforcing() || snapshot.unreadable_reason().is_some()
}

fn resolve_base_dirs(cwd: Option<&str>) -> Result<Vec<PathBuf>, String> {
    match cwd {
        Some(c) if !c.trim().is_empty() => Ok(vec![abs_local(c)?]),
        _ => Ok(std::env::current_dir().into_iter().collect()),
    }
}

fn check_stdin(snapshot: &ProtectionSnapshot, stdin: Option<&str>) -> Result<(), String> {
    if let Some(text) = stdin.filter(|s| !s.is_empty()) {
        check_local_stdin(snapshot, text, None, None)?;
    }
    Ok(())
}
