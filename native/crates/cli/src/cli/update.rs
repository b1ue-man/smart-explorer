//! `se update`: check the configured update feed and install a newer version.
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use clap::Args;
use serde::{Deserialize, Serialize};

use crate::daemon::WorkerHandoff;
use crate::updater::{
    FeedCheck, HelperStart, Installation, ReplacedCli, UnsignedConsent, UnsignedFeed,
};

#[path = "update_background.rs"]
mod background;
#[path = "update_failure.rs"]
mod failure;
#[path = "update_report.rs"]
mod report;
#[cfg(test)]
use report::paused_line;
use report::print;

/// The replaced `se` must answer within this time, including a worker handoff.
const COMPLETION_TIMEOUT: Duration = Duration::from_secs(90);
const MAX_SOURCE_BYTES: usize = 4096;
const NO_FEED: &str = concat!(
    "no update feed is configured: set one with `se update --source <feed URL or folder>` ",
    "(the same setting as the app's UPDATE field) or reinstall with install-linux.sh"
);
const REINSTALL_DESKTOP: &str = concat!(
    "--reinstall applies to a terminal-only installation; next to the desktop app ",
    "se update installs newer versions through the app's updater"
);
const DESKTOP_NOTE: &str = concat!(
    "the updater replaces Smart Explorer, its updater and se after this command ",
    "exits and then starts Smart Explorer; close Smart Explorer if it is open"
);
const DESKTOP_BACKGROUND_NOTE: &str = concat!(
    "no graphical session; the updater replaces Smart Explorer, its updater and se ",
    "in the background after this command exits and restarts only the background ",
    "worker without opening a window"
);

const UPDATE_HELP: &str = "\
Checks the configured update feed (the same setting as the app's UPDATE field)
and installs a newer version.

Terminal-only installation (install-linux.sh --cli-only): se downloads the
feed's se, verifies its SHA-256 and replaces the installed file itself; a link
such as ~/.local/bin/se stays and keeps pointing to it. The copy is verified
again right before the swap and before it is started, and a hash-verified
backup is kept until then. If the new se does not start or reports another
version than the feed, or Ctrl+C interrupts the update, the previous file is
restored. A background worker that ran before the update runs again as the new
version after the commit; with no running worker none is started. One se update
at a time may replace a file.

Next to the desktop app, se update stages app, updater and se exactly like the
app's update check and starts the hash-bound updater. It replaces all three
after this command exits and then starts Smart Explorer, so close the app first.
On Linux without a graphical session it runs the updater in background mode,
restarting only the background worker without opening a window.

A signed release must verify. An unsigned release of the project's feed or an
unsigned http:// feed needs --allow-unsigned for this one update.

  se update --check --json
  se update
  se update --source https://github.com/OWNER/REPO
  se update --startup-check false --check";

#[derive(Args)]
#[command(long_about = UPDATE_HELP)]
pub(super) struct UpdateArgs {
    #[arg(
        long,
        help = "Only report current and available versions; change nothing"
    )]
    check: bool,
    #[arg(
        long,
        conflicts_with = "check",
        help = "Install the feed's version again although it is not newer (terminal-only)"
    )]
    reinstall: bool,
    #[arg(
        long,
        value_name = "URL|FOLDER",
        help = "Save this update feed first (the setting behind the app's UPDATE field)"
    )]
    source: Option<String>,
    #[arg(
        long,
        value_name = "true|false",
        help = "Save whether se updates itself automatically: a check at start and hourly, the install once nothing is in use (the app's \"Automatisch aktualisieren\"); combine with --check to change nothing else"
    )]
    startup_check: Option<bool>,
    #[arg(
        long,
        conflicts_with = "check",
        help = "Install this one update although its release is not signed (a release published before signing, a plain http:// feed); asked again for every update"
    )]
    allow_unsigned: bool,
    #[arg(long, help = "Print machine-readable JSON")]
    json: bool,
    // Run by the previous `se` right after it replaced this file, with the
    // version the feed promised; every later `se` keeps this contract.
    #[arg(
        long,
        hide = true,
        value_name = "VERSION",
        conflicts_with_all = ["check", "reinstall", "source", "startup_check", "allow_unsigned"]
    )]
    complete_install: Option<String>,
    // Run by the new `se` after the commit when a worker ran before the update.
    #[arg(long, hide = true, requires = "complete_install")]
    restart_worker: bool,
    // Started by a long-running se process for an automatic update (plan
    // 2026-12-03): check, stage, and install while nothing is in use.
    #[arg(
        long,
        hide = true,
        conflicts_with_all = ["check", "reinstall", "source", "startup_check", "allow_unsigned", "json", "complete_install"]
    )]
    background: bool,
    // With --background: the daemon or worker found itself idle.
    #[arg(long, hide = true, requires = "background")]
    apply: bool,
}

/// What the freshly installed `se` reports back to the one it replaced.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct CompletedInstall {
    version: String,
    worker: Option<WorkerHandoff>,
    worker_error: Option<String>,
}

struct Installed {
    target: PathBuf,
    sha256: String,
    completed: CompletedInstall,
    unsigned: Option<UnsignedFeed>,
}

struct Report<'a> {
    check: &'a FeedCheck,
    installation: &'a Installation,
    failure: Option<crate::updater::UpdateFailure>,
    can_apply: bool,
    active_blocker: Option<background::InstallBlocker>,
    deferred: Option<crate::updater::DeferredUpdateReport>,
}

/// Errors carry the German reason of a known code (field failure 2026-11-17).
pub(super) fn run(args: UpdateArgs) -> Result<i32, String> {
    run_update(args).map_err(failure::explained)
}

fn run_update(args: UpdateArgs) -> Result<i32, String> {
    if let Some(expected) = &args.complete_install {
        return complete_install(expected, args.restart_worker);
    }
    if args.background {
        return Ok(background::run(args.apply));
    }
    if let Some(enabled) = args.startup_check {
        crate::updater::set_startup_check(enabled)
            .map_err(|error| format!("save the start-up update check: {error}"))?;
    }
    if let Some(source) = &args.source {
        // Only a feed that answers replaces the source the app uses too.
        let source = validate_source(source)?;
        crate::updater::read_feed_version(source)
            .map_err(|error| format!("the update source {source} is not usable: {error}"))?;
        crate::updater::set_update_source(source)
            .map_err(|error| format!("save update source: {error}"))?;
    }
    let installation = crate::updater::detect_installation()?;
    let check = crate::updater::check_feed()?.ok_or_else(|| NO_FEED.to_string())?;
    let can_apply = installation
        .cli()
        .parent()
        .is_some_and(crate::updater::can_update_installation);
    let report = Report {
        check: &check,
        installation: &installation,
        failure: failure::current(&installation),
        can_apply,
        active_blocker: background::active_blocker(&installation),
        deferred: crate::updater::load_deferred_update(),
    };
    if args.check {
        let status = if check.update_available {
            "update_available"
        } else {
            "up_to_date"
        };
        print(&report, status, None, None, None, args.json)?;
        return Ok(0);
    }
    if !check.update_available && !args.reinstall {
        print(&report, "up_to_date", None, None, None, args.json)?;
        return Ok(0);
    }
    if !report.can_apply {
        return Err(format!(
            "installation_not_writable: {} cannot be modified by this account; run se update as the account that owns the installation",
            installation.cli().display()
        ));
    }
    if crate::updater::is_newer(&check.current_version, &check.feed_version) {
        let (offered, running) = (&check.feed_version, &check.current_version);
        return Err(format!(
            "the feed offers {offered}, older than this se {running}; se update does not downgrade"
        ));
    }
    // The consent covers exactly the version this run installs (E12).
    let consent = match args.allow_unsigned {
        true => UnsignedConsent::for_version(&check.feed_version),
        false => UnsignedConsent::none(),
    };
    match &installation {
        Installation::TerminalOnly { cli } => {
            failure::preflight(&installation)?;
            let installed = install_terminal_only(cli, &check.feed_version, &consent)?;
            let status = if check.update_available {
                "updated"
            } else {
                "reinstalled"
            };
            print(&report, status, Some(&installed), None, None, args.json)?;
        }
        Installation::Desktop { .. } => {
            if args.reinstall {
                return Err(REINSTALL_DESKTOP.to_string());
            }
            let start = desktop_helper_start(crate::updater::desktop_update_possible().is_ok());
            failure::preflight(&installation)?;
            let bundle = crate::updater::stage_update(&check.feed_version, &consent)?;
            crate::updater::apply_staged_update_for_as(&bundle, &installation, start)?;
            let signed = Some(bundle.unsigned().map_or("verified", UnsignedFeed::code));
            print(
                &report,
                "handed_to_updater",
                None,
                signed,
                Some(start),
                args.json,
            )?;
        }
    }
    Ok(0)
}

fn desktop_helper_start(graphical_session: bool) -> HelperStart {
    if graphical_session {
        HelperStart::Window
    } else {
        HelperStart::Background
    }
}

fn validate_source(source: &str) -> Result<&str, String> {
    let source = source.trim();
    let one_line = !source.chars().any(char::is_control);
    if source.is_empty() || source.len() > MAX_SOURCE_BYTES || !one_line {
        return Err("the update source must be one line: a feed URL or folder".to_string());
    }
    Ok(source)
}

/// Replaces the installed `se`, lets the new file prove that it starts and
/// hands the worker over, and restores the previous file if it does not.
fn install_terminal_only(
    cli: &Path,
    version: &str,
    consent: &UnsignedConsent,
) -> Result<Installed, String> {
    // Probed before `replace_cli` stops the worker of the previous version (E24).
    let worker_was_running = worker_running_before_update();
    let replaced = crate::updater::replace_cli(cli, version, consent)?;
    let unsigned = replaced.unsigned();
    // The exact verified bytes, checked again right before they are started.
    if let Err(error) = replaced.verify_installed() {
        return Err(restore(replaced, error));
    }
    let completed = match run_completion(replaced.target(), version, false) {
        Ok(completed) if completed.version == version => completed,
        Ok(completed) => {
            let found = completed.version;
            let failure = format!("the new se reports {found} instead of {version}");
            return Err(restore(replaced, failure));
        }
        Err(error) => {
            let failure = format!("the new se did not start correctly: {error}");
            return Err(restore(replaced, failure));
        }
    };
    let target = replaced.target().to_path_buf();
    let sha256 = replaced.sha256().to_string();
    let restarted = replaced.commit_restart(worker_was_running, |installed| {
        restart_worker(installed, version)
    })?;
    crate::cli::plugin::refresh_generated_files();
    // A worker that does not start after the commit is reported like a failed
    // handoff (`worker_error`); the new se stays installed.
    let completed = match restarted {
        Ok(Some(worker)) => CompletedInstall {
            version: version.to_string(),
            worker: Some(worker),
            worker_error: None,
        },
        Ok(None) => completed,
        Err(error) => CompletedInstall {
            version: version.to_string(),
            worker: None,
            worker_error: Some(error),
        },
    };
    Ok(Installed {
        target,
        sha256,
        completed,
        unsigned,
    })
}

fn restore(replaced: ReplacedCli, failure: String) -> String {
    let backup = replaced.backup().display().to_string();
    match replaced.rollback() {
        Ok(()) => format!("{failure}; the previous se was restored"),
        Err(error) => format!(
            "{failure}; restoring the previous se failed: {error}; the previous se is {backup}"
        ),
    }
}

fn run_completion(
    target: &Path,
    version: &str,
    restart_worker: bool,
) -> Result<CompletedInstall, String> {
    let extra: &[&str] = if restart_worker {
        &["--restart-worker"]
    } else {
        &[]
    };
    let mut command = Command::new(target);
    command
        .args(["update", "--complete-install", version])
        .args(extra)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());
    crate::host::hide_console(&mut command);
    let mut child = command
        .spawn()
        .map_err(|error| format!("start {}: {error}", target.display()))?;
    let deadline = Instant::now() + COMPLETION_TIMEOUT;
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|error| error.to_string())? {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            let limit = COMPLETION_TIMEOUT.as_secs();
            return Err(format!("no answer within {limit} seconds"));
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let mut output = String::new();
    if let Some(mut stdout) = child.stdout.take() {
        stdout
            .read_to_string(&mut output)
            .map_err(|error| error.to_string())?;
    }
    if !status.success() {
        return Err(format!("it exited with {status}"));
    }
    serde_json::from_str(output.trim())
        .map_err(|error| format!("unreadable answer {output:?}: {error}"))
}

/// Runs in the new `se`: reports the installed version and, only when it is
/// the promised one, hands a worker of the previous version over to it. With
/// `restart_worker` (after the commit) it starts a worker of this version when
/// none runs. A mismatching file is rolled back by the caller and must not keep
/// a worker.
fn complete_install(expected: &str, restart_worker: bool) -> Result<i32, String> {
    let version = env!("CARGO_PKG_VERSION");
    let (worker, worker_error) = if version != expected {
        (
            None,
            Some(format!("not {expected}; the worker was left alone")),
        )
    } else {
        let handoff = if restart_worker {
            crate::daemon::ensure_worker_ready().map(|()| WorkerHandoff::Replaced)
        } else {
            crate::daemon::hand_off_running_worker()
        };
        match handoff {
            Ok(handoff) => (Some(handoff), None),
            Err(error) => (None, Some(error)),
        }
    };
    let completed = CompletedInstall {
        version: version.to_string(),
        worker,
        worker_error,
    };
    let answer = serde_json::to_string(&completed).map_err(|error| error.to_string())?;
    println!("{answer}");
    Ok(0)
}

/// Whether a worker answers before `se update` stops it (E24, E55). A worker of
/// any version that answers after the proof counts as running; the update starts
/// it again after the commit.
fn worker_running_before_update() -> bool {
    crate::daemon::worker_answers()
}

const WORKER_START_FAILED: &str =
    "the new se is installed, but its background worker did not start";

/// Starts the worker once more after the commit (E24). The installed file starts
/// it, because this process still runs the previous version.
fn restart_worker(installed: &Path, version: &str) -> Result<(), String> {
    let answer = run_completion(installed, version, true)
        .map_err(|error| format!("{WORKER_START_FAILED}: {error}"))?;
    match (answer.worker, answer.worker_error) {
        (Some(WorkerHandoff::Replaced), None) => Ok(()),
        (_, Some(error)) => Err(format!("{WORKER_START_FAILED}: {error}")),
        _ => Err(format!(
            "{WORKER_START_FAILED}: no replacement was reported"
        )),
    }
}

#[cfg(test)]
#[path = "update_tests.rs"]
mod tests;
