//! Typed clap subcommand guard for MCP `se <args>` invocations
//! (split from `project_action_guard.rs`, Tor 2 T2-01, T2-09, R2-9, R4-08).
//!
//! Uses real `crate::cli` clap definitions (`ProjectArgs`, `ShellArgs`,
//! `ExecArgs`, `ReplaceArgs`, `GrepArgs`, `AnalyzeArgs`) plus typed endpoint
//! classification (`project_action_cli_parse.rs`) so provably pure remote
//! commands remain allowed even under `Unreadable` (Plan:45/177), while saved
//! `Protocol::Share` connections (`LocalBackend`), `project://`, `vault://`,
//! unknown `@...`, and local targets stay guarded and fail closed.
#[path = "project_action_cli_parse.rs"]
mod parse;

use self::parse::{
    abs_cli_local, classify_endpoint, classify_exec_target, default_dialect,
    parse_cli_project_typed, parse_env_pairs, parse_typed, CliAnalyzeParse, CliExecParse,
    CliGrepParse, CliLsParse, CliPathParse, CliRemoveParse, CliReplaceParse, CliSearchParse,
    CliShellParse, CliTransferParse, EndpointClass,
};
use super::{check_guarded, join_relative};
use crate::cli::mcp::shell_protect::check_local_stdin;
use crate::creds::SavedConnection;
use crate::project::{
    check_direct_access, evaluate_shell, parse_locator, se_admin_refusal, AccessKind, AccessReach,
    ProjectProtection, ProjectStore, ProtectionSnapshot, ShellDialect, ShellInput,
};
use crate::share::ShareProfiles;
use std::path::{Path, PathBuf};

/// Checks an MCP `se <arguments>` invocation (with optional `stdin`).
pub(in crate::cli::mcp) fn check_se_cli_args(
    store: &ProjectStore,
    snapshot: &ProtectionSnapshot,
    arguments: &[String],
    stdin: Option<&str>,
) -> Result<(), String> {
    check_se_cli_args_with(store, snapshot, arguments, stdin, None, None)
}

pub(in crate::cli::mcp) fn check_se_cli_args_with(
    store: &ProjectStore,
    snapshot: &ProtectionSnapshot,
    arguments: &[String],
    stdin: Option<&str>,
    conns: Option<&[SavedConnection]>,
    profiles: Option<&ShareProfiles>,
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
        return check_stdin(snapshot, stdin);
    }
    if !snapshot.is_enforcing() && snapshot.unreadable_reason().is_none() {
        return Ok(());
    }
    match sub.as_str() {
        // A child reopens a mutable sync selector; no binding survives that boundary.
        "sync"
            if matches!(
                tail.first().map(String::as_str),
                Some("restore" | "resolve" | "versions")
            ) =>
        {
            Err(
                "Smart Explorer Projektschutz: Sync-Wiederherstellung direkt im Terminal aufrufen."
                    .into(),
            )
        }
        "shell" => check_se_shell(snapshot, tail, stdin, conns, profiles),
        "exec" => check_se_exec(snapshot, tail, stdin, conns, profiles),
        "cp" | "get" | "put" => check_se_transfer(store, snapshot, &sub, tail, stdin, conns, false),
        "mv" => check_se_transfer(store, snapshot, "mv", tail, stdin, conns, true),
        "rm" => {
            let Some(args) = parse_typed::<CliRemoveParse>("rm", tail)? else {
                return Ok(());
            };
            check_se_single_local(
                store,
                snapshot,
                "rm",
                "remove",
                &args.target,
                AccessReach::Tree,
                stdin,
                conns,
            )
        }
        "mkdir" => {
            let Some(args) = parse_typed::<CliPathParse>("mkdir", tail)? else {
                return Ok(());
            };
            check_se_single_local(
                store,
                snapshot,
                "mkdir",
                "mkdir",
                &args.target,
                AccessReach::Entry,
                stdin,
                conns,
            )
        }
        "replace" => check_se_replace(store, snapshot, tail, stdin, conns),
        "ls" | "stat" | "cat" | "search" | "grep" | "analyze" => {
            check_se_read_subcommand(store, snapshot, &sub, tail, conns)
        }
        _ => Ok(()),
    }
}

fn check_se_shell(
    snapshot: &ProtectionSnapshot,
    tail: &[String],
    stdin: Option<&str>,
    conns: Option<&[SavedConnection]>,
    profiles: Option<&ShareProfiles>,
) -> Result<(), String> {
    let Some(parsed) = parse_typed::<CliShellParse>("shell", tail)? else {
        return Ok(());
    };
    let args = parsed.args;
    if args.list {
        return Ok(());
    }
    if args.attach.is_some() {
        fail_if_unreadable(snapshot, "shell --attach")?;
        return Err(
            "Smart Explorer Projektschutz: `se shell --attach` ist bei aktivem Projektschutz verweigert – nutze das dedizierte MCP-Tool `shell`."
                .into(),
        );
    }
    match classify_exec_target(args.target.as_deref(), conns, profiles) {
        EndpointClass::PureRemote => return Ok(()),
        EndpointClass::Unresolved(why) => {
            return Err(format!(
                "Smart Explorer Projektschutz: Ziel für `se shell` nicht als reines Remote-Ziel belegbar ({why})."
            ));
        }
        EndpointClass::Local { .. } | EndpointClass::ProjectLocator(_) => {}
    }
    fail_if_unreadable(snapshot, "shell")?;
    if snapshot.max_effective_level() >= ProjectProtection::GhostOnly {
        return Err(
            "Smart Explorer Projektschutz: `se shell` ohne belegtes reines Remote-Ziel ist bei aktivem Projektschutz verweigert – nutze das dedizierte MCP-Tool `shell`."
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
    conns: Option<&[SavedConnection]>,
    profiles: Option<&ShareProfiles>,
) -> Result<(), String> {
    let Some(parsed) = parse_typed::<CliExecParse>("exec", tail)? else {
        return Ok(());
    };
    let args = parsed.args;
    match classify_exec_target(args.target.as_deref(), conns, profiles) {
        EndpointClass::PureRemote => return Ok(()),
        EndpointClass::Unresolved(why) => {
            return Err(format!(
                "Smart Explorer Projektschutz: Ziel für `se exec` nicht als reines Remote-Ziel belegbar ({why})."
            ));
        }
        EndpointClass::Local { .. } | EndpointClass::ProjectLocator(_) => {}
    }
    fail_if_unreadable(snapshot, "exec")?;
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
            "Smart Explorer Projektschutz: `se exec` ohne belegtes reines Remote-Ziel ist bei aktivem Projektschutz verweigert – nutze das dedizierte MCP-Tool `exec` oder `shell`."
                .into(),
        );
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn check_se_transfer(
    store: &ProjectStore,
    snapshot: &ProtectionSnapshot,
    sub: &str,
    tail: &[String],
    stdin: Option<&str>,
    conns: Option<&[SavedConnection]>,
    is_move: bool,
) -> Result<(), String> {
    let Some(args) = parse_typed::<CliTransferParse>(sub, tail)? else {
        return Ok(());
    };
    let src_cls = classify_endpoint(&args.src, conns);
    let dst_cls = classify_endpoint(&args.dst, conns);
    if args.resume_job.is_none()
        && src_cls == EndpointClass::PureRemote
        && dst_cls == EndpointClass::PureRemote
    {
        return Ok(());
    }
    fail_if_unreadable(snapshot, sub)?;
    let mcp_tool = if is_move { "move" } else { "copy" };
    if args.resume_job.is_some() && requires_bound_guard(snapshot) {
        return Err(format!(
            "Smart Explorer Projektschutz: `se {sub} --resume-job` ist bei aktivem Projektschutz verweigert – nutze das dedizierte MCP-Tool `{mcp_tool}`."
        ));
    }
    let (src_reach, src_access) = if is_move {
        (AccessReach::Tree, AccessKind::Write)
    } else if args.recursive {
        (AccessReach::Tree, AccessKind::Read)
    } else {
        (AccessReach::Entry, AccessKind::Read)
    };
    check_endpoint_class(store, snapshot, &src_cls, src_reach, src_access)?;
    check_transfer_dst(store, snapshot, &args.src, &dst_cls)?;
    let local_mutation =
        dst_cls != EndpointClass::PureRemote || (is_move && src_cls != EndpointClass::PureRemote);
    if local_mutation && requires_bound_guard(snapshot) {
        return Err(format!(
            "Smart Explorer Projektschutz: lokale Operation `se {sub}` hat keinen gebundenen Handle-Guard – nutze das dedizierte MCP-Tool `{mcp_tool}`."
        ));
    }
    check_stdin(snapshot, stdin)
}

#[allow(clippy::too_many_arguments)]
fn check_se_single_local(
    store: &ProjectStore,
    snapshot: &ProtectionSnapshot,
    sub: &str,
    mcp_tool: &str,
    target: &str,
    reach: AccessReach,
    stdin: Option<&str>,
    conns: Option<&[SavedConnection]>,
) -> Result<(), String> {
    let target_cls = classify_endpoint(target, conns);
    if target_cls == EndpointClass::PureRemote {
        return Ok(());
    }
    fail_if_unreadable(snapshot, sub)?;
    check_endpoint_class(store, snapshot, &target_cls, reach, AccessKind::Write)?;
    if requires_bound_guard(snapshot) {
        return Err(format!(
            "Smart Explorer Projektschutz: lokales `se {sub}` hat keinen gebundenen Handle-Guard – nutze das dedizierte MCP-Tool `{mcp_tool}`."
        ));
    }
    check_stdin(snapshot, stdin)
}

fn check_se_replace(
    store: &ProjectStore,
    snapshot: &ProtectionSnapshot,
    tail: &[String],
    stdin: Option<&str>,
    conns: Option<&[SavedConnection]>,
) -> Result<(), String> {
    let Some(parsed) = parse_typed::<CliReplaceParse>("replace", tail)? else {
        return Ok(());
    };
    let args = parsed.args;
    if args.history && args.undo.is_none() && args.discard.is_none() {
        return Ok(());
    }
    let target_cls = args.target.as_deref().map(|t| classify_endpoint(t, conns));
    if args.undo.is_none()
        && args.discard.is_none()
        && target_cls.as_ref() == Some(&EndpointClass::PureRemote)
    {
        return Ok(());
    }
    fail_if_unreadable(snapshot, "replace")?;
    if args.undo.is_some() && requires_bound_guard(snapshot) {
        return Err(
            "Smart Explorer Projektschutz: `se replace --undo` hat keinen gebundenen Handle-Guard – nutze das dedizierte MCP-Tool `replace`."
                .into(),
        );
    }
    if let Some(cls) = &target_cls {
        let access = if args.dry_run {
            AccessKind::Read
        } else {
            AccessKind::Write
        };
        check_endpoint_class(store, snapshot, cls, AccessReach::Tree, access)?;
        if !args.dry_run && requires_bound_guard(snapshot) {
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
    conns: Option<&[SavedConnection]>,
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
    let cls = classify_endpoint(&target, conns);
    if cls == EndpointClass::PureRemote {
        return Ok(());
    }
    fail_if_unreadable(snapshot, sub)?;
    check_endpoint_class(store, snapshot, &cls, reach, AccessKind::Read)
}

fn check_transfer_dst(
    store: &ProjectStore,
    snapshot: &ProtectionSnapshot,
    src: &str,
    dst_cls: &EndpointClass,
) -> Result<(), String> {
    check_endpoint_class(
        store,
        snapshot,
        dst_cls,
        AccessReach::Entry,
        AccessKind::Write,
    )?;
    if let EndpointClass::Local { resolved, .. } = dst_cls {
        if let Ok(dst_path) = abs_cli_local(resolved) {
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

fn check_endpoint_class(
    store: &ProjectStore,
    snapshot: &ProtectionSnapshot,
    cls: &EndpointClass,
    reach: AccessReach,
    access: AccessKind,
) -> Result<(), String> {
    match cls {
        EndpointClass::PureRemote => Ok(()),
        EndpointClass::ProjectLocator(raw) => {
            let loc = parse_locator(raw)?;
            let record = store.find(&loc.project)?;
            let path = join_relative(Path::new(&record.root), &loc.path);
            check_direct_access(snapshot, &path, reach, ProjectProtection::GhostOnly, access)
        }
        EndpointClass::Local { resolved, raw } => {
            let path = abs_cli_local(resolved)?;
            check_direct_access(snapshot, &path, reach, ProjectProtection::GhostOnly, access)?;
            if !crate::project::fold_case() && raw != resolved {
                let literal = abs_cli_local(raw)?;
                check_direct_access(
                    snapshot,
                    &literal,
                    reach,
                    ProjectProtection::GhostOnly,
                    access,
                )?;
            }
            Ok(())
        }
        EndpointClass::Unresolved(why) => Err(format!(
            "Smart Explorer Projektschutz: Ziel nicht eindeutig als reines Remote- oder lokales Ziel klärbar ({why})."
        )),
    }
}

fn fail_if_unreadable(snapshot: &ProtectionSnapshot, sub: &str) -> Result<(), String> {
    if let Some(reason) = snapshot.unreadable_reason() {
        return Err(format!(
            "Smart Explorer Projektschutz (fail-closed): {reason} – `se {sub}` verweigert."
        ));
    }
    Ok(())
}

fn requires_bound_guard(snapshot: &ProtectionSnapshot) -> bool {
    snapshot.is_enforcing() || snapshot.unreadable_reason().is_some()
}

fn resolve_base_dirs(cwd: Option<&str>) -> Result<Vec<PathBuf>, String> {
    match cwd {
        Some(c) if !c.is_empty() => Ok(vec![abs_cli_local(c)?]),
        _ => Ok(std::env::current_dir().into_iter().collect()),
    }
}

fn check_stdin(snapshot: &ProtectionSnapshot, stdin: Option<&str>) -> Result<(), String> {
    if let Some(text) = stdin.filter(|s| !s.is_empty()) {
        check_local_stdin(snapshot, text, None, None)?;
    }
    Ok(())
}
