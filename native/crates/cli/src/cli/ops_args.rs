//! File-operation and license CLI argument structs extracted from `cli/mod.rs`.

use clap::Args;

use super::{file_rule, folder_conflict};

#[derive(Args)]
pub(super) struct PathArg {
    #[arg(help = "Target path, endpoint, or @label:/path shorthand")]
    pub(super) target: String,
}

#[derive(Args)]
pub(super) struct StatArgs {
    #[arg(help = "Target path, endpoint, or @label:/path shorthand")]
    pub(super) target: String,
    #[arg(long, help = "Print metadata as JSON")]
    pub(super) json: bool,
}

#[derive(Args)]
pub(super) struct LsArgs {
    #[arg(help = "Target path, endpoint, or @label:/path shorthand")]
    pub(super) target: String,
    #[arg(
        long,
        short = 'R',
        help = "List every entry below the folder with size, time and relative path"
    )]
    pub(super) recursive: bool,
    #[arg(long, help = "Print the listing as JSON")]
    pub(super) json: bool,
}

#[derive(Args)]
pub(super) struct CopyArgs {
    #[arg(help = "Source target")]
    pub(super) src: String,
    #[arg(help = "Destination target")]
    pub(super) dst: String,
    #[arg(short, long, help = "Allow directory copy")]
    pub(super) recursive: bool,
    #[arg(short, long, help = "Allow overwriting an existing destination")]
    pub(super) force: bool,
    #[arg(
        long,
        value_enum,
        conflicts_with_all = ["force", "resume_job"],
        help = "Same-named files: update = insert missing files, replace older ones by newer ones (by modification time), skip equal ones, keep a newer destination, keep both when the time is equal and the size differs"
    )]
    pub(super) conflict: Option<file_rule::FileRule>,
    #[arg(long, help = "Print rate and limiting resource to stderr when done")]
    pub(super) stats: bool,
    #[arg(
        long,
        value_enum,
        help = "Selected folder collision: merge (default), keep-both, or fail (independent of --force)"
    )]
    pub(super) folder_conflict: Option<folder_conflict::FolderPolicy>,
    #[arg(
        long,
        help = "Resume this saved CLI job ID with its exact source, target, and decisions"
    )]
    pub(super) resume_job: Option<String>,
    #[arg(
        long,
        help = "Print destination, omissions, kept directories and update counts as JSON"
    )]
    pub(super) json: bool,
}

#[derive(Args)]
pub(super) struct MoveArgs {
    #[arg(help = "Source target")]
    pub(super) src: String,
    #[arg(help = "Destination target")]
    pub(super) dst: String,
    #[arg(short, long, help = "Allow moving directories recursively")]
    pub(super) recursive: bool,
    #[arg(short, long, help = "Allow overwriting an existing destination")]
    pub(super) force: bool,
    #[arg(
        long,
        value_enum,
        conflicts_with_all = ["force", "resume_job"],
        help = "Same-named files, local paths only: update = insert missing files, replace older ones by newer ones (by modification time), skip equal ones (they stay at the source), keep a newer destination, keep both when the time is equal and the size differs"
    )]
    pub(super) conflict: Option<file_rule::FileRule>,
    #[arg(
        long,
        value_enum,
        help = "Selected folder collision: merge (default), keep-both, or fail (independent of --force)"
    )]
    pub(super) folder_conflict: Option<folder_conflict::FolderPolicy>,
    #[arg(
        long,
        help = "Resume this saved CLI job ID with its exact source, target, and decisions"
    )]
    pub(super) resume_job: Option<String>,
    #[arg(
        long,
        help = "Print destination, omissions, kept directories and update counts as JSON"
    )]
    pub(super) json: bool,
}

#[derive(Args)]
pub(super) struct RemoveArgs {
    #[arg(help = "Target to remove")]
    pub(super) target: String,
    #[arg(short, long, help = "Allow directory delete")]
    pub(super) recursive: bool,
    #[arg(short, long, help = "Required for destructive delete")]
    pub(super) force: bool,
    #[arg(
        long,
        help = "Allow deleting a filesystem root or saved connection's configured root"
    )]
    pub(super) no_preserve_root: bool,
}

#[derive(Args)]
pub(super) struct SearchArgs {
    #[arg(help = "Directory target to search below")]
    pub(super) target: String,
    #[arg(help = "Search text or glob pattern")]
    pub(super) query: String,
    #[arg(long, help = "Treat query as a glob pattern")]
    pub(super) glob: bool,
    #[arg(
        long,
        default_value_t = 0,
        help = "Maximum result count; 0 means unlimited"
    )]
    pub(super) max_results: u64,
    #[arg(
        long,
        help = "Also return matching directories (files, links and special files always)"
    )]
    pub(super) dirs: bool,
    #[arg(
        long,
        value_name = "ORDER",
        help = "Order the hits: name (relative path) or mtime (newest first); default: as found"
    )]
    pub(super) sort: Option<String>,
    #[arg(
        long,
        help = "Leave out what .gitignore (in a Git work tree), .ignore, .git/info/exclude and Git's global excludes file (core.excludesFile) exclude"
    )]
    pub(super) gitignore: bool,
    #[arg(
        long,
        help = "Print one JSON object per hit (path, relative, type, size, mtime_ms)"
    )]
    pub(super) json: bool,
}

#[derive(Args)]
pub(super) struct LicensesArgs {
    #[arg(long, help = "Print machine-readable JSON")]
    pub(super) json: bool,
}
