//! `se sync`: own saved setups and counterparts coordinated by other devices.
//! Own drafts use the shared `JobEditor` and job files of the GUI.
#[path = "sync_jobs/compare.rs"]
mod compare;
#[path = "sync_jobs/options.rs"]
mod options;
#[path = "sync_jobs/output.rs"]
mod output;
#[path = "sync_jobs/recovery.rs"]
mod recovery;

#[cfg(test)]
#[path = "sync_partner_tests.rs"]
mod partner_tests;
#[path = "sync_partners.rs"]
mod partners;
#[path = "sync_requests.rs"]
mod requests;

use clap::{Args, Subcommand};
use clap_complete::ArgValueCandidates;

use crate::partner::RunAction;
use crate::syncjobs::editor::JobEditor;
use crate::syncjobs::SyncJob;
use partners::Selected;

const SYNC_HELP: &str = "\
Manage the saved sync setups of the GUI (desktop \"Sync-Setups\", Android
\"Sync\"). The background worker runs them on their trigger. Every setting of
the desktop editor is an option of `add` and `edit`; option names are the keys
of `se sync show --json`. Values are checked exactly like in the GUI.

A job is selected by its id, its exact name, or an id prefix of at least four
characters (`se sync list` shows them). Counterparts are listed separately
with `se sync partners` and use @<device>/<exact-job-id>. Use `run` and
`cancel` to request work, `confirm` to confirm the displayed safety stop,
and `remove @<device>/<id> --local` to forget an eligible counterpart here.

Examples:
  se sync list
  se sync add --name Docs --source /home/alice/Docs --target @nas:/backup/docs --direction a2b
  se sync edit Docs --trigger calendar --cal-time 02:30 --cal-weekdays mon,thu
  se sync edit Docs --trigger realtime --rt-debounce-secs 10 --rt-poll-secs 300
  se sync edit Docs --ignore '**/*.tmp' --ignore 'node_modules/**'
  se sync show Docs --json
  se sync compare Docs --json
  se sync resolve Docs report.txt --keep a
  se sync versions Docs --json
  se sync restore Docs VERSION_ID
  se sync disable Docs
  se sync log Docs --verbose true
  se sync remove Docs";

#[derive(Args)]
#[command(long_about = SYNC_HELP)]
pub(super) struct SyncArgs {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    #[command(about = "List the saved sync setups with schedule and state")]
    List {
        #[arg(long, help = "Print machine-readable JSON")]
        json: bool,
    },
    #[command(about = "List counterparts of setups coordinated by other devices")]
    Partners {
        #[arg(long, help = "Print machine-readable JSON")]
        json: bool,
    },
    #[command(about = "Show every setting and the state of one setup")]
    Show(JobOutputArgs),
    #[command(about = "Save a new sync setup (defaults as in the GUI)")]
    Add(AddArgs),
    #[command(about = "Change settings of a sync setup; options not given stay")]
    Edit(EditArgs),
    #[command(about = "Remove a sync setup (its synchronization state and versions stay)")]
    Remove {
        #[command(flatten)]
        job: ActionArgs,
        #[arg(long, help = "Forget only the eligible counterpart on this device")]
        local: bool,
    },
    #[command(about = "Request a sync run from its coordinator's background worker")]
    Run(ActionArgs),
    #[command(about = "Request cancellation of the background worker's run")]
    Cancel(ActionArgs),
    #[command(about = "Confirm the current safety stop for the next run")]
    Confirm(ActionArgs),
    #[command(about = "Activate the schedule of a setup")]
    Enable(ActionArgs),
    #[command(about = "Pause the setup in the background worker")]
    Disable(ActionArgs),
    #[command(about = "Print the live log of a setup and set its detail level")]
    Log(LogArgs),
    #[command(
        about = "Compare both sides of a setup and print what a run would do, changing nothing"
    )]
    Compare(recovery::OwnOutput),
    /// List kept versions with stable ids for restore.
    Versions(recovery::OwnOutput),
    /// Restore one listed version, preserving any replaced file.
    Restore(recovery::Restore),
    /// Resolve one exact conflict from a fresh comparison.
    Resolve(recovery::Resolve),
}

#[derive(Args)]
struct JobArgs {
    #[arg(
        value_name = "JOB",
        help = "Own id, exact name or id prefix, or @<device>/<exact-job-id> for a counterpart",
        add = ArgValueCandidates::new(partners::candidates)
    )]
    job: String,
}

#[derive(Args)]
struct ActionArgs {
    #[arg(value_name = "JOB", add = ArgValueCandidates::new(partners::candidates))]
    job: String,
    #[arg(long, help = "Print machine-readable JSON")]
    json: bool,
}

#[derive(Args)]
struct JobOutputArgs {
    #[command(flatten)]
    job: JobArgs,
    #[arg(long, help = "Print machine-readable JSON")]
    json: bool,
}

#[derive(Args)]
struct AddArgs {
    #[command(flatten)]
    options: options::JobOptions,
    #[arg(long, help = "Print the saved setup as JSON")]
    json: bool,
}

#[derive(Args)]
struct EditArgs {
    #[command(flatten)]
    job: JobArgs,
    #[command(flatten)]
    options: options::JobOptions,
    #[arg(
        long,
        help = "Print the saved setup or queued counterpart request as JSON"
    )]
    json: bool,
}

#[derive(Args)]
struct LogArgs {
    #[arg(value_name = "JOB", add = ArgValueCandidates::new(job_candidates))]
    job: String,
    #[arg(
        long,
        value_name = "OFFSET",
        help = "Print complete lines from this byte offset (default: the last page)"
    )]
    from: Option<u64>,
    #[arg(
        long,
        help = "Log unchanged entries one by one from the next run on (true/false), like the log window's setting"
    )]
    verbose: Option<bool>,
    #[arg(long, help = "Print text, next offset and size as JSON")]
    json: bool,
}

pub(super) fn run(args: SyncArgs) -> Result<i32, String> {
    match args.command.unwrap_or(Command::List { json: false }) {
        Command::List { json } => list(json),
        Command::Partners { json } => partners::list(json),
        Command::Show(args) => match partners::find(&args.job.job)? {
            Selected::Own(job) => print_job(&job, args.json),
            Selected::Partner(record) => partners::show(&record, args.json),
        },
        Command::Add(args) => {
            let (source, target) = match args.options.sides() {
                (Some(source), Some(target)) => (source.to_string(), target.to_string()),
                _ => return Err("se sync add needs --source and --target".into()),
            };
            let mut editor = JobEditor::blank(source, target);
            args.options.apply(&mut editor)?;
            let job = editor.build_sync_job(None)?;
            save(&job)?;
            print_saved("Saved sync setup", &job, args.json)
        }
        Command::Edit(args) => {
            let existing = match partners::find(&args.job.job)? {
                Selected::Own(job) => job,
                Selected::Partner(record) => {
                    return requests::edit(&record, args.options, args.json)
                }
            };
            refuse_while_running(&existing)?;
            let mut editor = JobEditor::from_job(&existing);
            args.options.apply(&mut editor)?;
            let job = editor
                .build_sync_job(Some(&existing))
                .map_err(|error| fixed_field_error(&existing, error))?;
            save(&job)?;
            print_saved("Saved sync setup", &job, args.json)
        }
        Command::Remove { job, local } => {
            requests::remove(partners::find(&job.job)?, local, job.json)
        }
        Command::Run(args) => requests::run(partners::find(&args.job)?, RunAction::Run, args.json),
        Command::Cancel(args) => {
            requests::run(partners::find(&args.job)?, RunAction::Cancel, args.json)
        }
        Command::Confirm(args) => requests::confirm(partners::find(&args.job)?, args.json),
        Command::Enable(args) => set_enabled(&args.job, true, args.json),
        Command::Disable(args) => set_enabled(&args.job, false, args.json),
        Command::Log(args) => log(args),
        Command::Versions(args) => recovery::versions(args),
        Command::Restore(args) => recovery::restore(args),
        Command::Resolve(args) => recovery::resolve(args),
        Command::Compare(args) => {
            let job = partners::find(&args.job)?.own_for("Vergleichen")?;
            compare::compare(&job, now_secs(), args.json)
        }
    }
}

fn list(json: bool) -> Result<i32, String> {
    let report =
        crate::syncjobs::load_report().map_err(|error| format!("load sync setups: {error}"))?;
    let states = crate::syncjobs::load_job_states(&report.jobs);
    let now = now_secs();
    if json {
        println!("{}", output::list_json(&report, &states, now)?);
        return Ok(0);
    }
    for job in &report.jobs {
        println!("{}", output::list_line(job, states.get(&job.id), now));
        if let Some(reason) = crate::partner::held_reason(job) {
            println!("{}\t{}", job.id, partners::one_line(&reason));
        }
    }
    for broken in &report.broken {
        println!(
            "{}\tbroken\t{}{}",
            broken.id,
            broken.error.replace(['\r', '\n'], " "),
            if output::is_vault_broken(broken) {
                "\tvault"
            } else {
                ""
            }
        );
    }
    if report.jobs.is_empty() && report.broken.is_empty() {
        println!("sync setups\t0");
    }
    partners::hint();
    Ok(0)
}

fn print_job(job: &SyncJob, json: bool) -> Result<i32, String> {
    let state = crate::syncjobs::load_job_state(&job.id)
        .map_err(|error| format!("load the state of {}: {error}", job.id))?;
    let value = output::job_value(job, Some(&state), now_secs());
    if json {
        println!("{}", pretty(&value)?);
    } else {
        for line in output::show_lines(&value) {
            println!("{line}");
        }
        for note in crate::partner::own_notes(job) {
            println!("{}", partners::one_line(&note));
        }
    }
    Ok(0)
}

fn print_saved(headline: &str, job: &SyncJob, json: bool) -> Result<i32, String> {
    if json {
        return print_job(job, true);
    }
    println!(
        "{headline} {}\t{}\t{}",
        job.id,
        job.name,
        output::schedule_text(job)
    );
    Ok(0)
}

fn save(job: &SyncJob) -> Result<(), String> {
    crate::syncjobs::upsert(job).map_err(|error| format!("save sync setup {}: {error}", job.id))
}

fn set_enabled(selector: &str, enabled: bool, json: bool) -> Result<i32, String> {
    let mut job = match partners::find(selector)? {
        Selected::Own(job) => job,
        Selected::Partner(record) => return requests::set_enabled(&record, enabled, json),
    };
    job.enabled = enabled;
    save(&job)?;
    if json {
        return requests::emit(serde_json::json!({"job_id":job.id,"enabled":enabled}));
    }
    println!(
        "{} sync setup {}\t{}",
        if enabled { "Enabled" } else { "Disabled" },
        job.id,
        job.name
    );
    Ok(0)
}

fn log(args: LogArgs) -> Result<i32, String> {
    let job = partners::find(&args.job)?.own_for("Protokoll")?;
    if let Some(verbose) = args.verbose {
        crate::bisync::set_job_log_verbose(&job.id, verbose)
            .map_err(|error| format!("save the log detail level: {error}"))?;
    }
    let chunk = crate::bisync::read_job_log(&job.id, args.from)
        .map_err(|error| format!("read the log of {}: {error}", job.id))?;
    if args.json {
        println!(
            "{}",
            pretty(&serde_json::json!({
                "text": chunk.text,
                "next": chunk.next,
                "size": chunk.size,
                "restarted": chunk.restarted,
                "verbose": crate::bisync::job_log_verbose(&job.id),
            }))?
        );
    } else {
        print!("{}", chunk.text);
        eprintln!(
            "se: log of {} up to offset {} (verbose {})",
            job.id,
            chunk.next,
            if crate::bisync::job_log_verbose(&job.id) {
                "on"
            } else {
                "off"
            }
        );
    }
    Ok(0)
}

/// The Android facade refuses changes to a job its worker is running; the
/// terminal does the same with the job's run mark.
fn refuse_while_running(job: &SyncJob) -> Result<(), String> {
    let state = crate::syncjobs::load_job_state(&job.id)
        .map_err(|error| format!("load the state of {}: {error}", job.id))?;
    if state.running_now(now_secs()).is_some() {
        return Err(format!(
            "sync setup {} is running right now; wait for it or cancel it first",
            job.id
        ));
    }
    Ok(())
}

/// A vault job keeps the values the vault plan fixes (C5.6); the editor's
/// own check names the rule, this puts the reason first.
fn fixed_field_error(existing: &SyncJob, error: String) -> String {
    if existing.is_vault() && error.contains("Tresor-Job") {
        format!("Dieses Feld ist bei Tresor-Jobs fest. {error}")
    } else {
        error
    }
}

fn job_candidates() -> Vec<clap_complete::CompletionCandidate> {
    crate::syncjobs::load_report()
        .map(|report| report.jobs)
        .unwrap_or_default()
        .iter()
        .map(|job| {
            let help = format!("{} · {}", job.name, output::schedule_text(job))
                .replace(['\t', '\r', '\n'], " ");
            clap_complete::CompletionCandidate::new(&job.id)
                .help(Some(clap::builder::StyledStr::from(help)))
        })
        .collect()
}

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

fn pretty(value: &serde_json::Value) -> Result<String, String> {
    serde_json::to_string_pretty(value).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::super::{Cli, Command as RootCommand};
    use super::{partners::select_job, Command};
    use crate::syncjobs::SyncJob;

    pub(super) fn parse(arguments: &[&str]) -> Result<Command, clap::Error> {
        let mut all = vec!["se", "sync"];
        all.extend_from_slice(arguments);
        Cli::try_parse_from(all).map(|cli| match cli.command {
            RootCommand::Sync(args) => args.command.expect("subcommand"),
            _ => panic!("wrong command"),
        })
    }

    #[test]
    fn luecken_task_sync_cli_parses_setup_commands() {
        assert!(Cli::try_parse_from(["se", "sync"]).is_ok());
        assert!(matches!(
            parse(&["list", "--json"]).unwrap(),
            Command::List { json: true }
        ));
        assert!(matches!(
            parse(&[
                "add",
                "--source",
                "/a",
                "--target",
                "/b",
                "--direction",
                "a2b",
                "--trigger",
                "realtime",
                "--rt-debounce-secs",
                "5",
                "--ignore",
                "*.tmp",
                "--ignore",
                "x/**",
                "--enabled",
                "false",
                "--json",
            ])
            .unwrap(),
            Command::Add(_)
        ));
        assert!(matches!(
            parse(&["edit", "Docs", "--verify", "true", "--max-delete-pct", "40"]).unwrap(),
            Command::Edit(_)
        ));
        let refused: [&[&str]; 4] = [
            &["add", "--direction", "sideways"],
            &["edit", "Docs", "--max-delete-pct", "300"],
            &["edit", "Docs", "--ignore", "a", "--clear-ignore"],
            &["edit", "Docs", "--verify", "maybe"],
        ];
        for bad in refused {
            assert!(parse(bad).is_err(), "{bad:?} must be refused");
        }
        match parse(&["log", "Docs", "--verbose", "true", "--from", "10"]).unwrap() {
            Command::Log(args) => {
                assert_eq!(args.verbose, Some(true));
                assert_eq!(args.from, Some(10));
            }
            _ => panic!("wrong subcommand"),
        }
        for command in ["remove", "enable", "disable", "show"] {
            assert!(parse(&[command, "Docs"]).is_ok(), "{command}");
        }
    }

    #[test]
    fn luecken_task_sync_cli_selects_by_id_name_or_prefix() {
        let mut first = SyncJob::new("Docs".into(), "/a".into(), "/b".into());
        first.id = "18a2f0c".into();
        let mut second = SyncJob::new("Photos".into(), "/c".into(), "/d".into());
        second.id = "18a2f9d".into();
        let jobs = vec![first, second];
        assert_eq!(select_job(&jobs, "Photos").unwrap().unwrap().id, "18a2f9d");
        assert_eq!(select_job(&jobs, "18a2f0c").unwrap().unwrap().name, "Docs");
        assert_eq!(select_job(&jobs, "18a2f9").unwrap().unwrap().name, "Photos");
        assert!(select_job(&jobs, "18a2").unwrap_err().contains("ambiguous"));
        assert!(select_job(&jobs, "18a").unwrap().is_none());
        assert!(select_job(&jobs, "").is_err());
    }
}
