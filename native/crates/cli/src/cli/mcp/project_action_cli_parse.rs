//! Typed clap parser wrappers for `project_action_cli.rs` (split to keep
//! every CLI guard file well below 500 lines; Tor 2 T2-09 & R2-9).
use super::super::GuardedAction;
use crate::cli::analyze::AnalyzeArgs;
use crate::cli::exec::ExecArgs;
use crate::cli::grep::GrepArgs;
use crate::cli::project_cli::protect::ProtectSystemCommand;
use crate::cli::project_cli::{ProjectArgs, ProjectCommand};
use crate::cli::replace::ReplaceArgs;
use crate::cli::shell::ShellArgs;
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

pub(super) fn is_remote_selector(s: &str) -> bool {
    let t = s.trim();
    t.starts_with('@') || (t.contains("://") && !crate::project::is_project_locator(t))
}

pub(super) fn is_local_or_project(s: &str) -> bool {
    let t = s.trim();
    !t.is_empty() && !is_remote_selector(t)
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
