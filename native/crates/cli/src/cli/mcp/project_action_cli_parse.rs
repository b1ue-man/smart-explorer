//! Typed clap parser wrappers and typed endpoint classification for
//! `project_action_cli.rs` (Tor 2 T2-09, R2-9, R4-08).
use super::super::GuardedAction;
use crate::cli::analyze::AnalyzeArgs;
use crate::cli::exec::ExecArgs;
use crate::cli::grep::GrepArgs;
use crate::cli::project_cli::protect::ProtectSystemCommand;
use crate::cli::project_cli::{ProjectArgs, ProjectCommand};
use crate::cli::replace::ReplaceArgs;
use crate::cli::shell::ShellArgs;
use crate::creds::{Protocol, SavedConnection};
use clap::{error::ErrorKind, Parser};

#[derive(Parser)]
#[command(name = "se project", no_binary_name = false)]
pub(super) struct CliProjectParse {
    #[command(flatten)]
    pub(super) args: ProjectArgs,
}

#[derive(Parser)]
#[command(name = "se shell", no_binary_name = false)]
pub(super) struct CliShellParse {
    #[command(flatten)]
    pub(super) args: ShellArgs,
}

#[derive(Parser)]
#[command(name = "se exec", no_binary_name = false)]
pub(super) struct CliExecParse {
    #[command(flatten)]
    pub(super) args: ExecArgs,
}

#[derive(Parser)]
#[command(name = "se replace", no_binary_name = false)]
pub(super) struct CliReplaceParse {
    #[command(flatten)]
    pub(super) args: ReplaceArgs,
}

#[derive(Parser)]
#[command(name = "se grep", no_binary_name = false)]
pub(super) struct CliGrepParse {
    #[command(flatten)]
    pub(super) args: GrepArgs,
}

#[derive(Parser)]
#[command(name = "se analyze", no_binary_name = false)]
pub(super) struct CliAnalyzeParse {
    #[command(flatten)]
    pub(super) args: AnalyzeArgs,
}

#[derive(Parser)]
#[command(name = "se transfer", no_binary_name = false)]
pub(super) struct CliTransferParse {
    pub(super) src: String,
    pub(super) dst: String,
    #[arg(short, long)]
    pub(super) recursive: bool,
    #[arg(short, long)]
    pub(super) force: bool,
    #[arg(long)]
    pub(super) conflict: Option<String>,
    #[arg(long)]
    pub(super) stats: bool,
    #[arg(long = "folder-conflict")]
    pub(super) folder_conflict: Option<String>,
    #[arg(long = "resume-job")]
    pub(super) resume_job: Option<String>,
}

#[derive(Parser)]
#[command(name = "se rm", no_binary_name = false)]
pub(super) struct CliRemoveParse {
    pub(super) target: String,
    #[arg(short, long)]
    pub(super) recursive: bool,
    #[arg(short, long)]
    pub(super) force: bool,
    #[arg(long = "no-preserve-root")]
    pub(super) no_preserve_root: bool,
}

#[derive(Parser)]
#[command(name = "se path", no_binary_name = false)]
pub(super) struct CliPathParse {
    pub(super) target: String,
}

#[derive(Parser)]
#[command(name = "se ls", no_binary_name = false)]
pub(super) struct CliLsParse {
    pub(super) target: String,
    #[arg(long, short = 'R')]
    pub(super) recursive: bool,
    #[arg(long)]
    pub(super) json: bool,
}

#[derive(Parser)]
#[command(name = "se search", no_binary_name = false)]
pub(super) struct CliSearchParse {
    pub(super) target: String,
    pub(super) query: String,
    #[arg(long)]
    pub(super) glob: bool,
    #[arg(long = "max-results", default_value_t = 0)]
    pub(super) max_results: u64,
    #[arg(long)]
    pub(super) dirs: bool,
    #[arg(long)]
    pub(super) sort: Option<String>,
    #[arg(long)]
    pub(super) gitignore: bool,
    #[arg(long)]
    pub(super) json: bool,
}

/// Typed classification of one CLI target/endpoint mirroring `cli::target` &
/// `connect::resolve_endpoint_for` without opening network sockets (Tor 2 R4-08):
/// saved `Protocol::Share` resolves to `LocalBackend`, never `PureRemote`;
/// unknown `@...`, unsaved URLs, and `vault://` fail closed as `Unresolved`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum EndpointClass {
    PureRemote,
    Local(String),
    ProjectLocator(String),
    Unresolved(String),
}

pub(super) fn classify_endpoint(
    raw: &str,
    conns_override: Option<&[SavedConnection]>,
) -> EndpointClass {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return EndpointClass::Unresolved("leeres Ziel".into());
    }
    if crate::project::is_project_locator(trimmed) {
        return EndpointClass::ProjectLocator(trimmed.to_string());
    }
    if trimmed.starts_with('@') {
        return match resolve_saved_shorthand(trimmed, conns_override, false) {
            Ok((conn, path)) if conn.protocol == Protocol::Share => EndpointClass::Local(path),
            Ok(_) => EndpointClass::PureRemote,
            Err(why) => EndpointClass::Unresolved(why),
        };
    }
    let normalized = trimmed.replace('\\', "/");
    let lower = normalized.to_ascii_lowercase();
    if crate::share::PeerOpenTarget::from_endpoint(&normalized).is_some()
        || lower.starts_with("gdrive://")
    {
        return EndpointClass::PureRemote;
    }
    if lower.starts_with("vault://") || lower.starts_with("vault-store://") {
        return EndpointClass::Unresolved(
            "Vault-Ziel kann lokalen Speicher berühren und ist kein reines Remote-Ziel".into(),
        );
    }
    if let Some(local) = strip_file_url(&normalized, &lower) {
        return EndpointClass::Local(local);
    }
    if lower.contains("://") {
        let conns = match load_connections(conns_override) {
            Ok(c) => c,
            Err(e) => return EndpointClass::Unresolved(e),
        };
        return match crate::connect::saved_location(&conns, &normalized) {
            Some((conn, path)) if conn.protocol == Protocol::Share => EndpointClass::Local(path),
            Some(_) => EndpointClass::PureRemote,
            None => EndpointClass::Unresolved(format!(
                "Adresse `{trimmed}` entspricht keiner gespeicherten reinen Remote-Verbindung"
            )),
        };
    }
    EndpointClass::Local(trimmed.to_string())
}

pub(super) fn classify_exec_target(
    target: Option<&str>,
    conns_override: Option<&[SavedConnection]>,
) -> EndpointClass {
    let Some(sel) = target.map(str::trim).filter(|s| !s.is_empty()) else {
        return EndpointClass::Local(String::new());
    };
    let normalized = sel.replace('\\', "/");
    if crate::share::PeerOpenTarget::from_endpoint(&normalized).is_some() {
        return EndpointClass::PureRemote;
    }
    if sel.starts_with('@') {
        return match resolve_saved_shorthand(sel, conns_override, true) {
            Ok((conn, _)) if conn.protocol == Protocol::Sftp => EndpointClass::PureRemote,
            Ok((conn, path)) if conn.protocol == Protocol::Share => EndpointClass::Local(path),
            Ok((conn, _)) => EndpointClass::Unresolved(format!(
                "gespeicherte Verbindung `{}` ({}) unterstützt keine Remote-Shell",
                conn.display(),
                conn.protocol.as_str()
            )),
            Err(why) => EndpointClass::Unresolved(why),
        };
    }
    if normalized.to_ascii_lowercase().starts_with("sftp://") {
        let conns = match load_connections(conns_override) {
            Ok(c) => c,
            Err(e) => return EndpointClass::Unresolved(e),
        };
        return match crate::connect::saved_location(&conns, &normalized) {
            Some((conn, _)) if conn.protocol == Protocol::Sftp => EndpointClass::PureRemote,
            _ => EndpointClass::Unresolved(format!(
                "SFTP-Ziel `{sel}` ist keiner gespeicherten SFTP-Verbindung zugeordnet"
            )),
        };
    }
    EndpointClass::Unresolved(format!("Ziel `{sel}` ist kein belegtes reines Remote-Ziel"))
}

fn load_connections(
    conns_override: Option<&[SavedConnection]>,
) -> Result<std::borrow::Cow<'_, [SavedConnection]>, String> {
    match conns_override {
        Some(slice) => Ok(std::borrow::Cow::Borrowed(slice)),
        None => crate::creds::load_connections_checked().map(std::borrow::Cow::Owned),
    }
}

fn resolve_saved_shorthand(
    spec: &str,
    conns_override: Option<&[SavedConnection]>,
    allow_bare: bool,
) -> Result<(SavedConnection, String), String> {
    if !allow_bare && conns_override.is_none() {
        return crate::cli::target::saved_shorthand(spec)?
            .ok_or_else(|| format!("unknown saved connection shorthand: {spec}"));
    }
    let Some(rest) = spec.strip_prefix('@') else {
        return Err(format!("not a saved connection shorthand: {spec}"));
    };
    let conns = load_connections(conns_override)?;
    if allow_bare {
        let exact: Vec<&SavedConnection> = conns
            .iter()
            .filter(|c| c.display() == rest || c.account() == rest)
            .collect();
        if exact.len() == 1 {
            return Ok((exact[0].clone(), exact[0].root.clone()));
        }
        if exact.len() > 1 {
            return Err(format!("saved connection label is ambiguous: {spec}"));
        }
    }
    let mut matches: Vec<(SavedConnection, String, usize)> = Vec::new();
    for c in conns.iter() {
        for key in [c.display(), c.account()] {
            let prefix = format!("{key}:");
            if let Some(suffix) = rest.strip_prefix(&prefix) {
                matches.push((c.clone(), join_under(&c.root, suffix)?, prefix.len()));
            }
        }
    }
    matches.sort_by_key(|(_, _, len)| std::cmp::Reverse(*len));
    let Some((_, _, longest)) = matches.first().cloned() else {
        return Err(format!("unknown saved connection shorthand: {spec}"));
    };
    matches.retain(|(_, _, len)| *len == longest);
    matches.dedup_by(|a, b| a.0.account() == b.0.account());
    if matches.len() > 1 {
        return Err(format!("saved connection label is ambiguous: {spec}"));
    }
    matches
        .pop()
        .map(|(c, p, _)| (c, p))
        .ok_or_else(|| format!("unknown saved connection shorthand: {spec}"))
}

fn join_under(root: &str, suffix: &str) -> Result<String, String> {
    let root = root.trim().replace('\\', "/");
    let suffix = suffix.trim().replace('\\', "/");
    let suffix = suffix.trim_start_matches('/');
    if suffix.split('/').any(|c| matches!(c, "." | "..")) || suffix.as_bytes().contains(&0) {
        return Err("saved connection shorthand contains forbidden path components".into());
    }
    if suffix.is_empty() {
        Ok(root)
    } else {
        Ok(format!("{}/{}", root.trim_end_matches('/'), suffix))
    }
}

fn strip_file_url(normalized: &str, lower: &str) -> Option<String> {
    if lower.starts_with("file://localhost/") {
        Some(format!("/{}", &normalized["file://localhost/".len()..]))
    } else if lower.starts_with("file:///") {
        let rest = &normalized["file:///".len()..];
        if rest.as_bytes().get(1) == Some(&b':') {
            Some(rest.to_string())
        } else {
            Some(format!("/{rest}"))
        }
    } else if lower.starts_with("file://") {
        Some(normalized["file://".len()..].to_string())
    } else {
        None
    }
}

pub(super) fn parse_typed<P: Parser>(sub: &str, tail: &[String]) -> Result<Option<P>, String> {
    let mut argv = Vec::with_capacity(tail.len() + 1);
    argv.push(sub.to_string());
    argv.extend(tail.iter().cloned());
    match P::try_parse_from(&argv) {
        Ok(parsed) => Ok(Some(parsed)),
        Err(err)
            if matches!(
                err.kind(),
                ErrorKind::DisplayHelp | ErrorKind::DisplayVersion
            ) =>
        {
            Ok(None)
        }
        Err(err) => Err(format!(
            "Smart Explorer Projektschutz: `se {sub}`-Argumente nicht typisiert lesbar ({err})."
        )),
    }
}

pub(super) fn parse_cli_project_typed(tail: &[String]) -> Result<GuardedAction, String> {
    let Some(parsed) = parse_typed::<CliProjectParse>("project", tail)? else {
        return Ok(GuardedAction::ReadOnly);
    };
    Ok(match parsed.args.command {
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

pub(super) fn parse_env_pairs(
    pairs: &[String],
) -> Result<std::collections::BTreeMap<String, String>, String> {
    let mut out = std::collections::BTreeMap::new();
    for entry in pairs {
        let Some((k, v)) = entry.split_once('=') else {
            return Err(format!(
                "Smart Explorer Projektschutz: ungültiges `--env`-Argument `{entry}` (erwartet NAME=WERT)."
            ));
        };
        if k.trim().is_empty() {
            return Err(format!(
                "Smart Explorer Projektschutz: leerer Variablenname in `--env {entry}`."
            ));
        }
        out.insert(k.trim().to_string(), v.to_string());
    }
    Ok(out)
}

pub(super) fn default_dialect() -> crate::project::ShellDialect {
    if cfg!(windows) {
        crate::project::ShellDialect::PowerShell
    } else {
        crate::project::ShellDialect::Posix
    }
}
