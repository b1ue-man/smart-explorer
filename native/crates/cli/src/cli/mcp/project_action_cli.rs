//! Typed clap parser & subcommand guard for MCP `se <args>` invocations
//! (split from `project_action_guard.rs`, Tor 2 T2-01 & T2-09).
use super::{abs_local, check_guarded, join_relative, GuardedAction};
use crate::cli::project_cli::protect::ProtectSystemCommand;
use crate::cli::project_cli::{ProjectArgs, ProjectCommand};
use crate::project::{
    check_direct_access, control_planes, evaluate_shell, is_project_locator, parse_locator,
    se_admin_refusal, AccessKind, AccessReach, ProjectProtection, ProjectStore, ProtectionSnapshot,
    ShellDialect, ShellInput,
};
use clap::{error::ErrorKind, Parser};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Parser)]
#[command(name = "se project", no_binary_name = false)]
struct CliProjectParse {
    #[command(flatten)]
    args: ProjectArgs,
}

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
    if arguments.iter().any(|a| a == "--help" || a == "-h") {
        return Ok(());
    }
    let Some(sub_idx) = arguments.iter().position(|a| !a.starts_with('-')) else {
        return Ok(());
    };
    let sub = arguments[sub_idx].as_str();
    let tail = &arguments[sub_idx + 1..];
    if sub.eq_ignore_ascii_case("project") {
        let guarded = parse_cli_project_typed(tail)?;
        check_guarded(store, snapshot, guarded)?;
        check_stdin_if_enforcing(snapshot, stdin)?;
        return Ok(());
    }
    if matches!(sub, "shell" | "exec") {
        return check_se_shell_exec(snapshot, sub, tail, stdin);
    }
    if matches!(
        sub,
        "cp" | "mv" | "rm" | "mkdir" | "put" | "write" | "edit" | "replace" | "apply-patch"
    ) {
        if let Some(reason) = snapshot.unreadable_reason() {
            return Err(format!(
                "Smart Explorer Projektschutz (fail-closed): {reason} – `se {sub}` verweigert."
            ));
        }
        if snapshot.is_enforcing() {
            check_se_file_subcommand(store, snapshot, sub, tail)?;
            check_stdin_if_enforcing(snapshot, stdin)?;
        }
    }
    Ok(())
}

fn check_se_shell_exec(
    snapshot: &ProtectionSnapshot,
    sub: &str,
    tail: &[String],
    stdin: Option<&str>,
) -> Result<(), String> {
    if snapshot.unreadable_reason().is_some()
        || snapshot.max_effective_level() >= ProjectProtection::GhostOnly
    {
        return Err(format!(
            "Smart Explorer Projektschutz: `se {sub}` über das `se`-Tool ist bei aktivem Projektschutz verweigert – nutze das dedizierte MCP-Tool `{sub}`."
        ));
    }
    if !snapshot.is_enforcing() {
        return Ok(());
    }
    let (explicit_cwd, remote_target, cmd_tokens) = extract_se_shell_parts(sub, tail);
    if !remote_target && !cmd_tokens.is_empty() {
        let base_dirs: Vec<PathBuf> = match explicit_cwd {
            Some(c) => vec![abs_local(&c)?],
            None => std::env::current_dir().into_iter().collect(),
        };
        let dialect = if cfg!(windows) {
            ShellDialect::PowerShell
        } else {
            ShellDialect::Posix
        };
        let joined = cmd_tokens.join(" ");
        let input = if cmd_tokens.len() == 1 {
            ShellInput::Command {
                text: &joined,
                dialect,
            }
        } else {
            ShellInput::Argv {
                program: &cmd_tokens[0],
                args: &cmd_tokens[1..],
            }
        };
        let (refusal, _) = evaluate_shell(
            snapshot,
            input,
            &base_dirs,
            &BTreeMap::new(),
            ProjectProtection::SeOnly,
            true,
            None,
        );
        if let Some(reason) = refusal {
            return Err(reason);
        }
    }
    check_stdin_if_enforcing(snapshot, stdin)
}

fn extract_se_shell_parts(sub: &str, tail: &[String]) -> (Option<String>, bool, Vec<String>) {
    let mut cwd = None;
    let mut remote = false;
    let mut cmds = Vec::new();
    let mut i = 0;
    let mut after_dd = false;
    while i < tail.len() {
        let a = &tail[i];
        if !after_dd && a == "--" {
            after_dd = true;
            i += 1;
            continue;
        }
        if !after_dd {
            if let Some(v) = a.strip_prefix("--cwd=").or_else(|| a.strip_prefix("-C=")) {
                cwd = Some(v.to_string());
                i += 1;
                continue;
            }
            if matches!(a.as_str(), "--cwd" | "-C") {
                cwd = tail.get(i + 1).cloned();
                i += 2;
                continue;
            }
            if let Some(v) = a
                .strip_prefix("--target=")
                .or_else(|| a.strip_prefix("-t="))
            {
                remote = is_remote_selector(v);
                i += 1;
                continue;
            }
            if matches!(a.as_str(), "--target" | "-t") {
                remote = tail.get(i + 1).is_some_and(|v| is_remote_selector(v));
                i += 2;
                continue;
            }
            if matches!(
                a.as_str(),
                "--session" | "-s" | "--shell" | "--timeout" | "--env"
            ) {
                i += 2;
                continue;
            }
            if a.starts_with('-') {
                i += 1;
                continue;
            }
            if sub == "exec" && cmds.is_empty() && is_remote_selector(a) {
                remote = true;
                i += 1;
                continue;
            }
        }
        cmds.push(a.clone());
        i += 1;
    }
    (cwd, remote, cmds)
}

fn is_remote_selector(s: &str) -> bool {
    let t = s.trim();
    t.starts_with('@')
        || t.starts_with("sftp://")
        || t.starts_with("ssh://")
        || t.starts_with("share://")
}

fn check_se_file_subcommand(
    store: &ProjectStore,
    snapshot: &ProtectionSnapshot,
    sub: &str,
    tail: &[String],
) -> Result<(), String> {
    let mut recursive = false;
    let mut positionals: Vec<&str> = Vec::new();
    let mut i = 0;
    let mut after_dd = false;
    while i < tail.len() {
        let a = &tail[i];
        if !after_dd && a == "--" {
            after_dd = true;
            i += 1;
            continue;
        }
        if !after_dd {
            if matches!(a.as_str(), "-r" | "-R" | "--recursive") {
                recursive = true;
                i += 1;
                continue;
            }
            if matches!(
                a.as_str(),
                "--folder-conflict" | "--file-conflict" | "--resume" | "--encoding" | "--if-match"
            ) {
                i += 2;
                continue;
            }
            if a.starts_with('-') {
                i += 1;
                continue;
            }
        }
        positionals.push(a.as_str());
        i += 1;
    }
    match sub {
        "cp" if positionals.len() >= 2 => {
            let src_reach = if recursive {
                AccessReach::Tree
            } else {
                AccessReach::Entry
            };
            for src in &positionals[..positionals.len() - 1] {
                check_cli_target(store, snapshot, src, src_reach, AccessKind::Read)?;
            }
            check_transfer_dst(store, snapshot, &positionals)?;
        }
        "mv" if positionals.len() >= 2 => {
            for src in &positionals[..positionals.len() - 1] {
                check_cli_target(store, snapshot, src, AccessReach::Tree, AccessKind::Write)?;
            }
            check_transfer_dst(store, snapshot, &positionals)?;
        }
        _ => {
            let reach = if matches!(sub, "rm" | "mv" | "replace") {
                AccessReach::Tree
            } else {
                AccessReach::Entry
            };
            for arg in positionals {
                check_cli_target(store, snapshot, arg, reach, AccessKind::Write)?;
            }
        }
    }
    Ok(())
}

fn check_transfer_dst(
    store: &ProjectStore,
    snapshot: &ProtectionSnapshot,
    positionals: &[&str],
) -> Result<(), String> {
    let dst = positionals[positionals.len() - 1];
    check_cli_target(store, snapshot, dst, AccessReach::Entry, AccessKind::Write)?;
    if let Ok(dst_path) = abs_local(dst) {
        if dst_path.is_dir() && !dst.starts_with('@') && !dst.contains("://") {
            for src in &positionals[..positionals.len() - 1] {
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

fn parse_cli_project_typed(tail: &[String]) -> Result<GuardedAction, String> {
    let mut argv = Vec::with_capacity(tail.len() + 1);
    argv.push("project".to_string());
    argv.extend(tail.iter().cloned());
    let parsed = match CliProjectParse::try_parse_from(&argv) {
        Ok(p) => p.args.command,
        Err(err)
            if matches!(
                err.kind(),
                ErrorKind::DisplayHelp | ErrorKind::DisplayVersion
            ) =>
        {
            return Ok(GuardedAction::ReadOnly);
        }
        Err(err) => {
            return Err(format!(
                "Smart Explorer Projektschutz: `se project`-Argumente nicht typisiert lesbar ({err})."
            ));
        }
    };
    Ok(match parsed {
        ProjectCommand::List | ProjectCommand::ProtectStatus(_) => GuardedAction::ReadOnly,
        ProjectCommand::ProtectSystem(ps) => match ps.command {
            ProtectSystemCommand::List => GuardedAction::ReadOnly,
            _ => GuardedAction::AdminDenied(
                "Smart Explorer Projektschutz: `se project protect-system` darf nur direkt vom Nutzer im Terminal geändert werden."
                    .into(),
            ),
        },
        ProjectCommand::Protect(_) => GuardedAction::AdminDenied(
            "Smart Explorer Projektschutz: `se project protect` darf nur direkt vom Nutzer im Terminal geändert werden."
                .into(),
        ),
        ProjectCommand::ViewRun(_) => GuardedAction::AdminDenied(
            "Use project view_ghost, then shell in the bound MCP session".into(),
        ),
        ProjectCommand::Status(_)
        | ProjectCommand::Start(_)
        | ProjectCommand::Submit(_)
        | ProjectCommand::Cache(_)
        | ProjectCommand::Cleanup => GuardedAction::SyncFlow,
        ProjectCommand::Create(args) => {
            if args.protect.is_some() {
                GuardedAction::AdminDenied(
                    "Smart Explorer Projektschutz: `--protect` bei `se project create` darf nicht über Agenten-MCP gesetzt werden."
                        .into(),
                )
            } else {
                GuardedAction::Create {
                    folder: args.folder,
                    work_folders: args.work,
                }
            }
        }
        ProjectCommand::Join(args) => GuardedAction::Join {
            hub_folder: args.hub_folder,
            folder: args.folder,
        },
        ProjectCommand::Leave(args) => GuardedAction::Leave {
            project: args.project,
        },
        ProjectCommand::AddMember(args) => GuardedAction::AddMember {
            project: args.project,
            member_folder: args.folder,
        },
        ProjectCommand::RemoveMember(args) => GuardedAction::MutateProtected {
            project: args.project,
            extra_paths: Vec::new(),
        },
        ProjectCommand::Folders(args) => GuardedAction::MutateProtected {
            project: args.project,
            extra_paths: args.folders,
        },
        ProjectCommand::Rules(args) => GuardedAction::MutateProtected {
            project: args.project,
            extra_paths: Vec::new(),
        },
        ProjectCommand::Resolve(args) => GuardedAction::Resolve {
            project: args.project,
            path: args.path,
        },
    })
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
    if trimmed.starts_with('@') || trimmed.contains("://") {
        return Ok(());
    }
    let path = abs_local(trimmed)?;
    check_direct_access(snapshot, &path, reach, ProjectProtection::GhostOnly, access)
}

fn check_stdin_if_enforcing(
    snapshot: &ProtectionSnapshot,
    stdin: Option<&str>,
) -> Result<(), String> {
    let Some(text) = stdin.filter(|s| !s.is_empty()) else {
        return Ok(());
    };
    if !snapshot.is_enforcing() {
        return Ok(());
    }
    if let Some(hit) = crate::masks::refers_to_any_path(text, &control_planes()) {
        return Err(format!(
            "Smart Explorer Projektschutz: `stdin` verweist auf geschützte Steuerdatei `{}`.",
            hit.display()
        ));
    }
    Ok(())
}
