mod analyze;
mod background;
mod completions;
mod completions_access;
mod completions_requests;
mod completions_screen;
mod connections;
mod desktop;
mod doctor;
mod drive;
mod elevated;
mod engine_copy;
mod folder_conflict;
mod grep;
mod hook;
pub(crate) use folder_conflict::{RecoveredCommandTask, SavedCommandsCatalog};
mod apps;
#[cfg(test)]
mod engine_copy_tests;
mod entry_kind;
mod exec;
mod exec_peer;
mod exec_ssh;
mod file_rule;
mod host_key_prompt;
mod integration;
mod languages;
mod licenses;
mod link_paths;
#[cfg(test)]
mod links_task_backends;
#[cfg(test)]
mod links_task_tests;
mod login;
mod ls_recursive;
mod masks_cli;
mod mcp;
mod ops;
#[cfg(test)]
mod ops_safety_tests;
#[cfg(test)]
mod ops_search_tests;
#[cfg(test)]
mod ops_transfer_tests;
mod os;
mod plugin;
mod private_file;
mod project_cli;
mod rdp;
mod replace;
mod screen;
mod search;
mod setup;
mod share;
mod shell;
mod shell_session;
mod sync_jobs;
mod target;
mod tcp;
mod transfer;
mod transfer_recovery_panel;
mod tree_apply;
mod tree_destination;
mod tree_engine;
mod tree_guard;
mod tree_observer;
mod tree_ops;
mod tree_plan;
#[cfg(test)]
mod tree_preflight_tests;
mod tree_remove;
mod tree_spool;
mod update;
mod update_copy;
mod vault;

/// Registers the CLI's panels in the explorer window (crate `smart_explorer_gui`
/// cannot name this crate): the saved terminal/MCP commands of the recovery
/// section. The programs call it before `run_gui`.
pub fn register_gui_panels() {
    crate::app::register_commands_panel(transfer_recovery_panel::render_commands);
}

use crate::share::OperationOrigin;
use clap::{Args, CommandFactory, Parser, Subcommand};
use std::io::{self, Write};

const CLI_HELP: &str = "\
Smart Explorer terminal access to the same saved remotes, Share peers,
credential store, and background worker used by the GUI.

Targets:
  @label:/path               saved connection shorthand
  sftp://user@host:22/path   saved endpoint (exact user/host/port match)
  webdav://user@host:443/path saved endpoint (exact user/host/port match)
  share://direct/id/path     Smart Explorer peer endpoint
  C:\\local\\path or ./path   local filesystem path

Examples:
  se connections list
  se connections add-peer --code SE-D3-... --name Laptop
  se sync list
  se sync edit Docs --trigger realtime
  se background status
  se desktop status --json
  se ls @prod:/srv
  se get @prod:/srv/report.txt .\\report.txt
  se cp -r @prod:/exports share://direct/peer-id/Drop
  se analyze @prod:/srv --sort allocated --files 20 --types --json
  se doctor --json
  se share status --json
  se share discoverable --minutes 5 --pin-stdin
  se update --check
  se shell @prod:/srv --attachable
  se plugin install
  se drive runtime
  se drive install-runtime
  se drive mount @prod:/srv --letter M
  se drive mount @prod:/srv --mount-point ~/SmartExplorer/prod
  se drive set <ID> --auto-remount on
  se drive devices status --json
  se vault list --json
  se vault unlock <SITE> --password-stdin
  se vault compare <JOB> --json
  se screen windows <DEVICE> --json
  source <(se completions bash)";

#[derive(Parser)]
#[command(
    name = "se",
    version,
    about = "Smart Explorer terminal remote operations",
    long_about = CLI_HELP
)]
#[command(propagate_version = true)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    #[command(about = "Diagnose terminal configuration without starting the GUI")]
    Doctor(doctor::DoctorArgs),
    #[command(about = "Configure and manage headless Smart Explorer Share")]
    Share(share::ShareArgs),
    #[command(
        about = "Mount selected remotes as drives (Windows drive letters, Linux folders over FUSE)"
    )]
    Drive(drive::DriveArgs),
    #[command(about = "Manage saved remotes and Share contacts")]
    Connections(connections::ConnectionsArgs),
    #[command(about = "Manage saved sync setups (every setting of the GUI editor)")]
    Sync(sync_jobs::SyncArgs),
    #[command(about = "Project Sync: ein Projekt auf mehreren Geräten")]
    Project(project_cli::ProjectArgs),
    #[command(about = "Background sync worker: login start, check interval, pause")]
    Background(background::BackgroundArgs),
    #[command(about = "Desktop integration settings (Windows Explorer context menu)")]
    Integration(integration::IntegrationArgs),
    #[command(
        about = "se Desktop: desktop surface with devices, rooms and vaults (Windows, Linux)"
    )]
    Desktop(desktop::DesktopArgs),
    #[command(about = "Screen of paired devices: devices, probe, measurement, sessions")]
    Screen(screen::ScreenArgs),
    #[command(about = "Authorized TCP tunnels to paired device services")]
    Tcp(tcp::TcpArgs),
    #[command(about = "Catalog-bound GUI application launch on paired devices")]
    Apps(apps::AppsArgs),
    #[command(about = "Authenticated RDP inventory and installed native clients")]
    Rdp(rdp::RdpArgs),
    #[command(about = "Explicit administrative machine login access")]
    Login(login::LoginArgs),
    #[command(about = "Cryptomator vaults: list, unlock, lock, create, sync, compare")]
    Vault(vault::VaultArgs),
    #[command(about = "Generate live shell completion setup")]
    Completions(completions::CompletionsArgs),
    #[command(about = "Check the update feed and install a newer se (and app)")]
    Update(update::UpdateArgs),
    #[command(about = "Serve Smart Explorer to AI agents over MCP (stdio; started by the agent)")]
    Mcp(mcp::McpArgs),
    #[command(about = "Install the Smart Explorer plugin into AI agents (Claude Code, Codex)")]
    Plugin(plugin::PluginArgs),
    #[command(
        about = "Lizenztexte aller eingebetteten Rust-Crates ausgeben (--json: Übersicht mit SHA-256 und Crate-Liste)"
    )]
    Licenses(LicensesArgs),
    #[command(about = "List a directory (--recursive: the whole tree, like the recursive view)")]
    Ls(LsArgs),
    #[command(about = "Show file or directory metadata")]
    Stat(PathArg),
    #[command(about = "Print a remote or local file")]
    Cat(PathArg),
    #[command(about = "Download from remote to local")]
    Get(CopyArgs),
    #[command(about = "Upload from local to remote")]
    Put(CopyArgs),
    #[command(
        about = "Copy between local, saved, endpoint, or Share targets",
        long_about = "Copy between local, saved, endpoint, or Share targets. A link named as source or destination is followed (directory links only on local paths); links and special files inside a copied directory are skipped and listed on stderr. `--stats` prints one stderr line with the rate and the resource that limited the copy."
    )]
    Cp(CopyArgs),
    #[command(
        about = "Move or rename between targets",
        long_about = "Move or rename between targets. Within one connection the entry is renamed (a link moves as itself); otherwise it is copied and the source removed. Links and special files inside a moved directory stay in the source, and so do the directories holding them; both are listed on stderr."
    )]
    Mv(MoveArgs),
    #[command(about = "Remove a file or directory")]
    Rm(RemoveArgs),
    #[command(about = "Create a directory")]
    Mkdir(PathArg),
    #[command(
        about = "Search names below a target",
        long_about = "Search names below a target. Prints `kind<TAB>size<TAB>relative path` per hit (with --json one JSON object per hit with path, relative, type, size, mtime_ms); kind is - (file), d (directory), l (link) or s (FIFO, socket, device). Links are found by name but never entered. A --glob with `/` or `**` matches the relative path (`src/**/*.rs`, `{a,b}`, `[a-z]`); --gitignore leaves out what .gitignore (in a Git work tree), .ignore, .git/info/exclude and Git's core.excludesFile exclude, as git does; --sort name or mtime (newest first) orders the hits, --max-results then counts after sorting."
    )]
    Search(SearchArgs),
    #[command(
        about = "Search file contents below a target (Notepad++ Find in Files, grep output)",
        long_about = "Search file contents below a folder, as Notepad++'s Find in Files: normal text, --extended escapes or --regex, filters, folder regexes. The search runs where the files are (locally, in the SSH agent, on the Share peer, otherwise by reading through the connection). Prints `rel:line:text` per hit, the totals on stderr; exit status 0 with hits, 1 without, 2 on an error."
    )]
    Grep(grep::GrepArgs),
    #[command(about = "Language packs of the text view: list, add, remove, folder")]
    Languages(languages::LanguagesArgs),
    #[command(
        about = "Replace text in files below a target (Notepad++ Replace in Files)",
        long_about = "Replace text in files below a folder, as Notepad++'s Replace in Files: the options of `se grep` plus the replacement (normal text, --extended escapes, or --regex with Notepad++'s substitution syntax). The search runs where the files are; each changed file is published only when complete and only if it did not change since it was read. The original of every changed file is kept encrypted for --undo. Asks before replacing unless --yes; --dry-run shows what would change."
    )]
    Replace(replace::ReplaceArgs),
    #[command(
        about = "Mask lists for AI agents: create, add entries, protect folders, lock (values are never printed)"
    )]
    Masks(masks_cli::MasksArgs),
    #[command(
        hide = true,
        about = "Agent host hook (Claude Code, Codex): decides a tool call while mask lists are active"
    )]
    Hook(hook::HookArgs),
    #[command(
        hide = true,
        about = "Elevated helper of the MCP shell tool (started by se itself)"
    )]
    Elevated(elevated::ElevatedArgs),
    #[command(
        about = "Storage analysis: size and occupied space (allocated) of a folder's entries",
        long_about = "Storage analysis of a folder, as in the explorer: every entry with its size (sum of file lengths) and the space it occupies on the volume (allocated: less for cloud placeholders, compressed and sparse files, a hard-linked file counted once). A remote folder is analysed by the device that holds it. `--sort allocated` (default where the source reports occupied space) or `--sort size`; where the source does not report it, the order is by size and allocated is shown as unknown. `--files N` adds the N largest files of the whole tree, `--types` the totals per file extension; files the analysis folded into one entry of a large folder count in neither and are named as aggregated."
    )]
    Analyze(analyze::AnalyzeArgs),
    #[command(
        about = "Run a command on another device within the access it granted (commands/terminal: off, ask or allow)."
    )]
    Exec(exec::ExecArgs),
    #[command(
        about = "Open a persistent shell on a Share peer or saved SSH remote, or join a running session"
    )]
    Shell(shell::ShellArgs),
}

#[derive(Args)]
struct PathArg {
    #[arg(help = "Target path, endpoint, or @label:/path shorthand")]
    target: String,
}

#[derive(Args)]
struct LsArgs {
    #[arg(help = "Target path, endpoint, or @label:/path shorthand")]
    target: String,
    #[arg(
        long,
        short = 'R',
        help = "List every entry below the folder with size, time and relative path"
    )]
    recursive: bool,
    #[arg(
        long,
        requires = "recursive",
        help = "Print the recursive listing as JSON"
    )]
    json: bool,
}

#[derive(Args)]
struct CopyArgs {
    #[arg(help = "Source target")]
    src: String,
    #[arg(help = "Destination target")]
    dst: String,
    #[arg(short, long, help = "Allow directory copy")]
    recursive: bool,
    #[arg(short, long, help = "Allow overwriting an existing destination")]
    force: bool,
    #[arg(
        long,
        value_enum,
        conflicts_with_all = ["force", "resume_job"],
        help = "Same-named files: update = insert missing files, replace older ones by newer ones (by modification time), skip equal ones, keep a newer destination, keep both when the time is equal and the size differs"
    )]
    conflict: Option<file_rule::FileRule>,
    #[arg(long, help = "Print rate and limiting resource to stderr when done")]
    stats: bool,
    #[arg(
        long,
        value_enum,
        help = "Selected folder collision: merge (default), keep-both, or fail (independent of --force)"
    )]
    folder_conflict: Option<folder_conflict::FolderPolicy>,
    #[arg(
        long,
        help = "Resume this saved CLI job ID with its exact source, target, and decisions"
    )]
    resume_job: Option<String>,
}

#[derive(Args)]
struct MoveArgs {
    #[arg(help = "Source target")]
    src: String,
    #[arg(help = "Destination target")]
    dst: String,
    #[arg(short, long, help = "Allow moving directories recursively")]
    recursive: bool,
    #[arg(short, long, help = "Allow overwriting an existing destination")]
    force: bool,
    #[arg(
        long,
        value_enum,
        conflicts_with_all = ["force", "resume_job"],
        help = "Same-named files, local paths only: update = insert missing files, replace older ones by newer ones (by modification time), skip equal ones (they stay at the source), keep a newer destination, keep both when the time is equal and the size differs"
    )]
    conflict: Option<file_rule::FileRule>,
    #[arg(
        long,
        value_enum,
        help = "Selected folder collision: merge (default), keep-both, or fail (independent of --force)"
    )]
    folder_conflict: Option<folder_conflict::FolderPolicy>,
    #[arg(
        long,
        help = "Resume this saved CLI job ID with its exact source, target, and decisions"
    )]
    resume_job: Option<String>,
}

#[derive(Args)]
struct RemoveArgs {
    #[arg(help = "Target to remove")]
    target: String,
    #[arg(short, long, help = "Allow directory delete")]
    recursive: bool,
    #[arg(short, long, help = "Required for destructive delete")]
    force: bool,
    #[arg(
        long,
        help = "Allow deleting a filesystem root or saved connection's configured root"
    )]
    no_preserve_root: bool,
}

#[derive(Args)]
struct SearchArgs {
    #[arg(help = "Directory target to search below")]
    target: String,
    #[arg(help = "Search text or glob pattern")]
    query: String,
    #[arg(long, help = "Treat query as a glob pattern")]
    glob: bool,
    #[arg(
        long,
        default_value_t = 0,
        help = "Maximum result count; 0 means unlimited"
    )]
    max_results: u64,
    #[arg(
        long,
        help = "Also return matching directories (files, links and special files always)"
    )]
    dirs: bool,
    #[arg(
        long,
        value_name = "ORDER",
        help = "Order the hits: name (relative path) or mtime (newest first); default: as found"
    )]
    sort: Option<String>,
    #[arg(
        long,
        help = "Leave out what .gitignore (in a Git work tree), .ignore, .git/info/exclude and Git's global excludes file (core.excludesFile) exclude"
    )]
    gitignore: bool,
    #[arg(
        long,
        help = "Print one JSON object per hit (path, relative, type, size, mtime_ms)"
    )]
    json: bool,
}

#[derive(Args)]
struct LicensesArgs {
    #[arg(long, help = "Print machine-readable JSON")]
    json: bool,
}

pub fn run() -> i32 {
    // Completion registration and callbacks must run before argument parsing or
    // any other stdout output. The generated shell integration invokes this
    // same binary with COMPLETE=<shell> for live selector candidates.
    clap_complete::CompleteEnv::with_factory(Cli::command)
        .bin("se")
        .complete();
    match run_inner(Cli::parse()) {
        Ok(code) => code,
        Err(e) => {
            let _ = writeln!(io::stderr(), "se: {e}");
            1
        }
    }
}

fn run_inner(cli: Cli) -> Result<i32, String> {
    match cli.command {
        Command::Doctor(args) => doctor::run(args),
        Command::Share(args) => share::run(args),
        Command::Drive(args) => drive::run(args),
        Command::Connections(args) => connections::run(args),
        Command::Sync(args) => sync_jobs::run(args),
        Command::Project(args) => project_cli::run(args),
        Command::Background(args) => background::run(args),
        Command::Integration(args) => integration::run(args),
        Command::Desktop(args) => desktop::run(args),
        Command::Screen(args) => screen::run(args),
        Command::Tcp(args) => tcp::run(args),
        Command::Apps(args) => apps::run(args),
        Command::Rdp(args) => rdp::run(args, |target| {
            crate::daemon::apps_rdp_probe(target, None, || {})
        }),
        Command::Login(args) => login::run(args),
        Command::Vault(args) => vault::run(args),
        Command::Completions(args) => completions::run(args),
        Command::Update(args) => update::run(args),
        Command::Mcp(args) => mcp::run(args),
        Command::Plugin(args) => plugin::run(args),
        Command::Licenses(args) => Ok(licenses::run(args.json)),
        Command::Ls(args) => {
            let t = target::resolve_view(&args.target, OperationOrigin::User)?;
            if args.recursive {
                return ls_recursive::list(&t, args.json);
            }
            ops::list(&t)?;
            Ok(0)
        }
        Command::Stat(args) => {
            let t = target::resolve_view(&args.target, OperationOrigin::User)?;
            ops::stat(&t)?;
            Ok(0)
        }
        Command::Cat(args) => {
            let t = target::resolve_view(&args.target, OperationOrigin::User)?;
            ops::cat(&t)?;
            Ok(0)
        }
        Command::Get(args) | Command::Put(args) | Command::Cp(args) => {
            let src = target::resolve(&args.src, OperationOrigin::Job)?;
            let dst = target::resolve(&args.dst, OperationOrigin::Job)?;
            if args.conflict.is_some() {
                update_copy::run_cli(
                    &src,
                    &dst,
                    args.recursive,
                    crate::types::CopyMode::Copy,
                    args.folder_conflict.map(Into::into),
                    args.stats,
                )?;
                return Ok(0);
            }
            ops::copy_with_folder_stats(
                &src,
                &dst,
                args.recursive,
                args.force,
                args.stats,
                args.folder_conflict.map(Into::into),
                args.resume_job.as_deref(),
            )?;
            Ok(0)
        }
        Command::Mv(args) => {
            let src = target::resolve(&args.src, OperationOrigin::Job)?;
            let dst = target::resolve(&args.dst, OperationOrigin::Job)?;
            if args.conflict.is_some() {
                update_copy::run_cli(
                    &src,
                    &dst,
                    args.recursive,
                    crate::types::CopyMode::Move,
                    args.folder_conflict.map(Into::into),
                    false,
                )?;
                return Ok(0);
            }
            ops::move_with_folders(
                &src,
                &dst,
                args.recursive,
                args.force,
                args.folder_conflict.map(Into::into),
                args.resume_job.as_deref(),
            )?;
            Ok(0)
        }
        Command::Rm(args) => {
            let t = target::resolve(&args.target, OperationOrigin::User)?;
            ops::remove(&t, args.recursive, args.force, args.no_preserve_root)?;
            Ok(0)
        }
        Command::Mkdir(args) => {
            let t = target::resolve(&args.target, OperationOrigin::User)?;
            t.backend.mkdir_all(&t.path).map_err(|e| e.to_string())?;
            Ok(0)
        }
        Command::Search(args) => {
            let sort = match args.sort.as_deref() {
                None => search::SearchSort::Found,
                Some(text) => search::SearchSort::parse(text)
                    .ok_or_else(|| format!("unknown --sort `{text}`; use name or mtime"))?,
            };
            let options = search::SearchOptions {
                query: args.query,
                glob: args.glob,
                max_results: args.max_results,
                want_dirs: args.dirs,
                sort,
                gitignore: args.gitignore,
            };
            search::check_options(&options)?;
            let t = target::resolve(&args.target, OperationOrigin::User)?;
            search::search_cli(&t, &options, args.json)?;
            Ok(0)
        }
        Command::Grep(args) => grep::run(args),
        Command::Languages(args) => languages::run(args),
        Command::Replace(args) => replace::run(args),
        Command::Masks(args) => masks_cli::run(args),
        Command::Hook(args) => hook::run(args),
        Command::Elevated(args) => elevated::run(args),
        Command::Analyze(args) => analyze::run(args),
        Command::Exec(args) => exec::run(args),
        Command::Shell(args) => shell::run(args),
    }
}

#[cfg(test)]
#[path = "parse_tests.rs"]
mod tests;
