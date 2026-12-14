//! `se project`: Project Sync in the terminal (plan
//! `docs/plaene/2026-12-08-project-sync`, C7 „CLI“, M8). Every subcommand
//! calls the engine's project API; `--json` prints the engine's report,
//! otherwise a short German text (`project_cli_output.rs`). `wait` is an
//! agent step of the MCP tool and has no subcommand here.
#[path = "project_ghost.rs"]
mod ghost;
#[path = "project_cli_output.rs"]
mod output;
#[path = "project_protect_cli.rs"]
pub(in crate::cli) mod protect;
#[cfg(test)]
#[path = "project_cli_tests.rs"]
mod tests;

use std::io::{self, Write};
use std::path::{Component, Path};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
#[cfg(test)]
use std::time::Duration;

use clap::{Args, Subcommand};

use crate::project::{
    self, cleanup, members, Env, Keep, ProjectStatus, ProjectSummary, ResolveReport, StartReport,
    SubmitReport,
};

const PROJECT_HELP: &str = "\
Project Sync: ein Projektordner auf zwei oder mehr Geräten. Das Hauptgerät legt
das Projekt an (`create`), ein Mitglied tritt über den Direktkontakt des
Hauptgeräts bei (`join`), danach nimmt das Hauptgerät es auf (`add-member`).
Die aktiven Arbeitsordner gleichen laufend ab. `start` beginnt einen Auftrag:
die Arbeitsordner dieses Geräts werden eingefroren, die anderen Geräte schreiben
nicht mehr hinein; `submit` gleicht ab und meldet Konflikte, `resolve` löst
einen. Ein Projekt wird über seinen Namen, seine ID oder ein eindeutiges
ID-Präfix gewählt. `--json` gibt den Bericht der Aktion als JSON aus.

Beispiele:
  se project list
  se project create Demo /home/alice/Projekte/demo --work src --work docs
  se project join c-pc share://direct/c-pc/Projekte/demo /home/bob/Projekte/demo
  se project add-member Demo c-laptop
  se project start Demo --goal \"Parser umbauen\" --reason \"Fehler beim Einlesen\"
  se project submit Demo
  se project resolve Demo src/parser.rs --keep both
  se project status Demo --json";

const PROJECT_ARG_HELP: &str = "Name, ID oder eindeutiges ID-Präfix des Projekts";

#[derive(Args)]
#[command(long_about = PROJECT_HELP)]
pub(in crate::cli) struct ProjectArgs {
    #[command(subcommand)]
    pub(in crate::cli) command: ProjectCommand,
    #[arg(long, global = true, help = "Bericht als JSON ausgeben")]
    json: bool,
}

#[derive(Subcommand)]
pub(in crate::cli) enum ProjectCommand {
    #[command(about = "Projekte dieses Geräts mit Rolle, Zustand und Ordner")]
    List,
    #[command(about = "Zustand eines Projekts: Auftrag, Geräte, Paare, Konflikte, Freigaben")]
    Status(ProjectArg),
    #[command(about = "Projekt anlegen; dieses Gerät wird sein Hauptgerät")]
    Create(CreateArgs),
    #[command(about = "Einem Projekt über den Direktkontakt seines Hauptgeräts beitreten")]
    Join(JoinArgs),
    #[command(about = "Hauptgerät: ein beigetretenes Gerät als Mitglied aufnehmen")]
    AddMember(AddMemberArgs),
    #[command(about = "Hauptgerät: ein Mitglied mit seinen Sync-Setups entfernen")]
    RemoveMember(RemoveMemberArgs),
    #[command(about = "Projekt verlassen (Hauptgerät: Projekt auflösen); die Ordner bleiben")]
    Leave(ProjectArg),
    #[command(about = "Hauptgerät: die aktiven Arbeitsordner setzen")]
    Folders(FoldersArgs),
    #[command(about = "Hauptgerät: die Sync-Regeln in gitignore-Form setzen")]
    Rules(RulesArgs),
    #[command(about = "Hauptgerät: Lebensdauer einer gelesenen fremden Datei im Lesecache")]
    Cache(CacheArgs),
    #[command(about = "Verwaiste Sync-Setups und Sperrmarken ohne Grund entfernen")]
    Cleanup,
    #[command(
        about = "Auftrag starten: Arbeitsordner hier einfrieren, anderswo Schreiben sperren"
    )]
    Start(StartArgs),
    #[command(about = "Auftrag abgeben: abgleichen und Konflikte melden")]
    Submit(ProjectArg),
    #[command(about = "Einen Konflikt lösen: this, other oder both behalten")]
    Resolve(ResolveArgs),
    #[command(
        about = "Werkzeug in getrennter Linux-Ghost-Sicht starten: PROJEKT SICHT-ID -- PROGRAMM ..."
    )]
    ViewRun(ghost::Arguments),
    #[command(about = "Projektschutz für ein Projekt setzen (lokal und optional systemweit)")]
    Protect(protect::ProtectArgs),
    #[command(about = "Systemweite Projektschutzliste verwalten (list, add, remove)")]
    ProtectSystem(protect::ProtectSystemArgs),
    #[command(about = "Projektschutz-, Bindungs- und Hook-Diagnose über alle Agenten-Hosts")]
    ProtectStatus(protect::ProtectStatusArgs),
}

#[derive(Args)]
pub(in crate::cli) struct ProjectArg {
    #[arg(value_name = "PROJEKT", help = PROJECT_ARG_HELP)]
    pub(in crate::cli) project: String,
}

#[derive(Args)]
pub(in crate::cli) struct CreateArgs {
    #[arg(value_name = "NAME", help = "Name des Projekts (1 bis 80 Zeichen)")]
    pub(in crate::cli) name: String,
    #[arg(
        value_name = "ORDNER",
        help = "Projektordner auf diesem Gerät; fehlt er, wird er angelegt"
    )]
    pub(in crate::cli) folder: String,
    #[arg(
        long = "work",
        value_name = "ORDNER",
        num_args = 1..,
        help = "Aktiver Arbeitsordner relativ zum Projektordner (`.` = ganzer Ordner), mehrfach möglich"
    )]
    pub(in crate::cli) work: Vec<String>,
    #[arg(
        long = "protect",
        value_name = "STUFE",
        value_parser = ["off", "se-only", "ghost-only", "strict"],
        help = "Optionaler lokaler Projektschutz (off, se-only, ghost-only, strict)"
    )]
    pub(in crate::cli) protect: Option<String>,
}

#[derive(Args)]
pub(in crate::cli) struct JoinArgs {
    #[arg(
        value_name = "HUB-KONTAKT",
        help = "Kontakt-ID des Direktkontakts zum Hauptgerät"
    )]
    pub(in crate::cli) hub_contact: String,
    #[arg(
        value_name = "HUB-ORDNER",
        help = "Projektordner des Hauptgeräts: share://direct/<Kontakt>/<Freigabe>/<Pfad>"
    )]
    pub(in crate::cli) hub_folder: String,
    #[arg(
        value_name = "ORDNER",
        help = "Eigener Projektordner auf diesem Gerät; fehlt er, wird er angelegt"
    )]
    pub(in crate::cli) folder: String,
}

#[derive(Args)]
pub(in crate::cli) struct AddMemberArgs {
    #[arg(value_name = "PROJEKT", help = PROJECT_ARG_HELP)]
    pub(in crate::cli) project: String,
    #[arg(
        value_name = "KONTAKT",
        help = "Kontakt-ID des Direktkontakts zum neuen Mitglied"
    )]
    pub(in crate::cli) contact: String,
    #[arg(
        long,
        value_name = "ORT",
        help = "Projektordner des Mitglieds als share://direct/…; ohne: in seinen Freigaben gesucht"
    )]
    pub(in crate::cli) folder: Option<String>,
}

#[derive(Args)]
pub(in crate::cli) struct RemoveMemberArgs {
    #[arg(value_name = "PROJEKT", help = PROJECT_ARG_HELP)]
    pub(in crate::cli) project: String,
    #[arg(value_name = "GERÄT", help = "Geräte-ID oder Name des Mitglieds")]
    pub(in crate::cli) device: String,
}

#[derive(Args)]
pub(in crate::cli) struct FoldersArgs {
    #[arg(value_name = "PROJEKT", help = PROJECT_ARG_HELP)]
    pub(in crate::cli) project: String,
    #[arg(
        value_name = "ORDNER",
        required = true,
        num_args = 1..,
        help = "Aktive Arbeitsordner relativ zum Projektordner (`.` = ganzer Ordner)"
    )]
    pub(in crate::cli) folders: Vec<String>,
}

#[derive(Args)]
pub(in crate::cli) struct RulesArgs {
    #[arg(value_name = "PROJEKT", help = PROJECT_ARG_HELP)]
    pub(in crate::cli) project: String,
    #[arg(
        value_name = "REGEL",
        required_unless_present = "clear",
        num_args = 1..,
        help = "Sync-Regeln in gitignore-Form; sie ersetzen die bisherigen"
    )]
    pub(in crate::cli) rules: Vec<String>,
    /// Empties the rules on purpose, as MCP `rules: []` does (Tor 2 R3-N-08).
    #[arg(long, conflicts_with = "rules", help = "Alle eigenen Regeln entfernen")]
    pub(in crate::cli) clear: bool,
}

#[derive(Args)]
pub(in crate::cli) struct CacheArgs {
    #[arg(value_name = "PROJEKT", help = PROJECT_ARG_HELP)]
    pub(in crate::cli) project: String,
    #[arg(value_name = "MINUTEN", help = "Lebensdauer im Lesecache in Minuten")]
    pub(in crate::cli) minutes: u32,
}

#[derive(Args)]
pub(in crate::cli) struct StartArgs {
    #[arg(value_name = "PROJEKT", help = PROJECT_ARG_HELP)]
    pub(in crate::cli) project: String,
    #[arg(long, value_name = "TEXT", help = "Ziel des Auftrags")]
    pub(in crate::cli) goal: String,
    #[arg(long, value_name = "TEXT", help = "Grund des Auftrags")]
    pub(in crate::cli) reason: String,
}

#[derive(Args)]
pub(in crate::cli) struct ResolveArgs {
    #[arg(value_name = "PROJEKT", help = PROJECT_ARG_HELP)]
    pub(in crate::cli) project: String,
    #[arg(
        value_name = "PFAD",
        help = "Pfad des Konflikts relativ zum Projektordner"
    )]
    pub(in crate::cli) path: String,
    #[arg(
        long,
        value_name = "WAHL",
        value_parser = ["this", "other", "both"],
        help = "Welche Fassung bleibt: this (dieses Gerät), other (das andere Gerät) oder both (beide)"
    )]
    keep: String,
    #[arg(
        long,
        value_name = "GERÄT",
        help = "Hauptgerät: Geräte-ID oder Name des anderen Geräts, wenn der Pfad mit mehreren im Konflikt steht"
    )]
    device: Option<String>,
}

/// Where a command takes its project context from.
enum Context {
    /// The Share identity and the project list of this device, loaded when a
    /// command needs them (`list` needs no Share identity).
    Default,
    /// Tests: a context over a temporary project list; `wait` bounds every
    /// wait of `start`, `submit` and `resolve`.
    #[cfg(test)]
    Given { env: Env, wait: Duration },
}

impl Context {
    fn store(&self) -> project::ProjectStore {
        match self {
            Context::Default => project::ProjectStore::open_default(),
            #[cfg(test)]
            Context::Given { env, .. } => env.store.clone(),
        }
    }

    fn env(&self) -> Result<Env, String> {
        match self {
            Context::Default => Env::load(),
            #[cfg(test)]
            Context::Given { env, .. } => Ok(env.clone()),
        }
    }

    fn list(&self) -> Result<Vec<ProjectSummary>, String> {
        match self {
            Context::Default => project::list(),
            #[cfg(test)]
            Context::Given { env, .. } => project::list_in(&env.store),
        }
    }

    fn status(&self, name: &str) -> Result<ProjectStatus, String> {
        match self {
            Context::Default => project::status(name),
            #[cfg(test)]
            Context::Given { env, .. } => project::status_in(env, name),
        }
    }

    fn start(
        &self,
        name: &str,
        goal: &str,
        reason: &str,
        cancel: &AtomicBool,
    ) -> Result<StartReport, String> {
        match self {
            Context::Default => project::start(name, goal, reason, cancel),
            #[cfg(test)]
            Context::Given { env, wait } => {
                let waits = project::StartWaits {
                    host: *wait,
                    pairs: *wait,
                    answer: *wait,
                };
                project::start_in(env, name, goal, reason, waits, cancel)
            }
        }
    }

    fn submit(&self, name: &str, cancel: &AtomicBool) -> Result<SubmitReport, String> {
        match self {
            Context::Default => project::submit(name, cancel),
            #[cfg(test)]
            Context::Given { env, wait } => project::submit_in(env, name, *wait, cancel),
        }
    }

    fn resolve(
        &self,
        name: &str,
        path: &str,
        keep: Keep,
        device: Option<&str>,
        cancel: &AtomicBool,
    ) -> Result<ResolveReport, String> {
        match self {
            Context::Default => project::resolve(name, path, keep, device, cancel),
            #[cfg(test)]
            Context::Given { env, wait } => {
                project::resolve_in(env, name, path, keep, device, *wait, cancel)
            }
        }
    }
}

pub(super) fn run(args: ProjectArgs) -> Result<i32, String> {
    let cancel = Arc::new(AtomicBool::new(false));
    if matches!(
        args.command,
        ProjectCommand::Start(_) | ProjectCommand::Submit(_) | ProjectCommand::Resolve(_)
    ) {
        let interrupted = cancel.clone();
        // Ctrl+C sets the cancel flag the engine checks while it waits.
        let _ = ctrlc::set_handler(move || interrupted.store(true, Ordering::SeqCst));
    }
    let mut out = io::stdout();
    run_in(args, &Context::Default, &cancel, &mut out)
}

/// Runs one subcommand in `context` and prints its report to `out`. Exit
/// code 0, or 1 when `resolve` refused (the report says why); a failure of
/// the action is `Err` with the engine's text.
fn run_in(
    args: ProjectArgs,
    context: &Context,
    cancel: &AtomicBool,
    out: &mut dyn Write,
) -> Result<i32, String> {
    let json = args.json;
    match args.command {
        ProjectCommand::ViewRun(args) => return ghost::run(args, json),
        ProjectCommand::Protect(args) => {
            let store = context.store();
            return protect::run_protect(&store, args, json, out);
        }
        ProjectCommand::ProtectSystem(args) => {
            return protect::run_protect_system(args, json, out, &absolute_folder);
        }
        ProjectCommand::ProtectStatus(args) => {
            let store = context.store();
            return protect::run_protect_status(&store, args, json, out);
        }
        ProjectCommand::List => {
            let projects = context.list()?;
            output::emit(out, json, &projects, |projects| {
                output::list_lines(projects)
            })?;
        }
        ProjectCommand::Status(args) => {
            let status = context.status(&args.project)?;
            output::emit(out, json, &status, output::status_lines)?;
        }
        ProjectCommand::Create(args) => {
            let folder = absolute_folder(&args.folder)?;
            let env = context.env()?;
            let mut record = members::create(&env, &args.name, &folder, args.work)?;
            if let Some(mode_str) = args.protect.as_deref() {
                let mode = project::ProjectProtection::parse(mode_str)?;
                if mode.is_active() {
                    let (_, updated) = project::set_local_protection(
                        &env.store,
                        &record.id,
                        mode,
                        &project::WeakeningAuth::default(),
                    )?;
                    record = updated;
                }
            }
            output::emit(out, json, &record, |record| {
                output::record_lines("Projekt angelegt", record)
            })?;
        }
        ProjectCommand::Join(args) => {
            let folder = absolute_folder(&args.folder)?;
            let env = context.env()?;
            let report = members::join(&env, &args.hub_contact, &args.hub_folder, &folder)?;
            output::emit(out, json, &report, output::join_lines)?;
        }
        ProjectCommand::AddMember(args) => {
            let env = context.env()?;
            let report =
                members::add_member(&env, &args.project, &args.contact, args.folder.as_deref())?;
            output::emit(out, json, &report, output::member_lines)?;
        }
        ProjectCommand::RemoveMember(args) => {
            let record = members::remove_member(&context.env()?, &args.project, &args.device)?;
            output::emit(out, json, &record, |record| {
                output::record_lines("Mitglied entfernt", record)
            })?;
        }
        ProjectCommand::Leave(args) => {
            let report = members::leave(&context.env()?, &args.project)?;
            output::emit(out, json, &report, |report| {
                output::leave_lines(&args.project, report)
            })?;
        }
        ProjectCommand::Folders(args) => {
            let env = context.env()?;
            let record = members::set_work_folders(&env, &args.project, args.folders)?;
            output::emit(out, json, &record, |record| {
                output::record_lines("Arbeitsordner gesetzt", record)
            })?;
        }
        ProjectCommand::Rules(args) => {
            // `--clear` leaves `rules` empty (clap refuses both together).
            let record = members::set_rules(&context.env()?, &args.project, args.rules)?;
            output::emit(out, json, &record, |record| {
                output::record_lines("Regeln gesetzt", record)
            })?;
        }
        ProjectCommand::Cache(args) => {
            let env = context.env()?;
            let record = members::set_cache_minutes(&env, &args.project, args.minutes)?;
            output::emit(out, json, &record, |record| {
                output::record_lines("Lesecache gesetzt", record)
            })?;
        }
        ProjectCommand::Cleanup => {
            let report = cleanup::cleanup(&context.env()?)?;
            output::emit(out, json, &report, output::cleanup_lines)?;
        }
        ProjectCommand::Start(args) => {
            let report = context.start(&args.project, &args.goal, &args.reason, cancel)?;
            output::emit(out, json, &report, output::start_lines)?;
        }
        ProjectCommand::Submit(args) => {
            let report = context.submit(&args.project, cancel)?;
            output::emit(out, json, &report, output::submit_lines)?;
        }
        ProjectCommand::Resolve(args) => {
            let keep = Keep::parse(&args.keep)?;
            let device = args.device.as_deref();
            let report = context.resolve(&args.project, &args.path, keep, device, cancel)?;
            output::emit(out, json, &report, output::resolve_lines)?;
            if !report.ok {
                return Ok(1);
            }
        }
    }
    Ok(0)
}

/// The engine takes only absolute project folders; a relative folder of the
/// terminal is below the current directory (`.` parts dropped, `..` kept so
/// the engine refuses it with its own text).
fn absolute_folder(folder: &str) -> Result<String, String> {
    let path = Path::new(folder.trim());
    if folder.trim().is_empty() || path.is_absolute() {
        return Ok(folder.to_owned());
    }
    let cwd = std::env::current_dir();
    let mut absolute = cwd.map_err(|error| format!("Aktueller Ordner nicht lesbar: {error}"))?;
    for part in path.components() {
        if part != Component::CurDir {
            absolute.push(part);
        }
    }
    Ok(absolute.to_string_lossy().into_owned())
}
