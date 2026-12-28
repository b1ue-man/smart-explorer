//! `se update --background [--apply]`: the automatic update a long-running se
//! process starts (`updater::auto::spawn_if_due`; plan
//! docs/plaene/2026-12-03-automatische-updates, E2–E4). It prints nothing; its
//! outcome is one line in `updater.log`.
use crate::updater::auto::{append_log, automatic_updates_on, main_window_open};
use crate::updater::{HelperStart, Installation, StagedUpdate, UnsignedConsent};
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub(super) struct InstallBlocker {
    pub code: &'static str,
    pub reason: &'static str,
}

/// Exit code 0: done or nothing to do now; 1: failed (reason in the log).
pub(super) fn run(apply: bool) -> i32 {
    match attempt(apply) {
        Ok(outcome) => {
            append_log(&format!("auto: {outcome}"));
            0
        }
        Err(error) => {
            append_log(&format!("auto: error: {}", error.replace('\n', " ")));
            1
        }
    }
}

fn attempt(apply: bool) -> Result<String, String> {
    let Some(_run) = RunLock::acquire() else {
        return Ok("another automatic update runs".into());
    };
    if !automatic_updates_on() {
        return Ok("automatic updates are off".into());
    }
    let installation = crate::updater::detect_installation()?;
    if installation
        .cli()
        .parent()
        .is_some_and(|root| !crate::updater::can_update_installation(root))
    {
        crate::updater::clear_deferred_update();
        return Ok(format!(
            "installation {} is not writable by this account; automatic update skipped",
            installation.cli().display()
        ));
    }
    let Some(check) = crate::updater::check_feed()? else {
        return Ok("no update feed is configured".into());
    };
    let version = check.feed_version.clone();
    // Never a downgrade (`is_newer(a, b)`: a is newer than b).
    if !check.update_available || crate::updater::is_newer(&check.current_version, &version) {
        crate::updater::clear_deferred_update();
        return Ok(format!("{} is current", check.current_version));
    }
    super::failure::preflight(&installation)?;
    let blocker = install_blocker(apply, &installation);
    match &installation {
        Installation::Desktop { .. } => {
            let bundle = staged_or_new(&version)?;
            if let Some(blocker) = blocker {
                return Ok(note_deferred(&version, "staged", blocker));
            }
            let start = HelperStart::Background;
            crate::updater::apply_staged_update_for_as(&bundle, &installation, start)?;
            crate::updater::clear_deferred_update();
            Ok(format!("{version} handed to the updater"))
        }
        Installation::TerminalOnly { cli } => {
            if let Some(blocker) = blocker {
                return Ok(note_deferred(&version, "available", blocker));
            }
            let installed = super::install_terminal_only(cli, &version, &UnsignedConsent::none())?;
            crate::updater::clear_deferred_update();
            Ok(format!(
                "{version} installed at {}",
                installed.target.display()
            ))
        }
    }
}

fn note_deferred(version: &str, state: &str, blocker: InstallBlocker) -> String {
    let report = crate::updater::record_deferred_update(version, blocker.code, blocker.reason);
    if report.long_deferred {
        let warning = format!(
            "WARNING: update {version} has been deferred for {}h ({} attempts) because: {}",
            report.deferred_seconds / 3600,
            report.attempts,
            blocker.reason
        );
        append_log(&format!("auto: {warning}"));
        crate::daemon::log_worker(&warning);
    }
    format!(
        "{version} {state}; installs later: {} (deferred {}s, attempt {})",
        blocker.reason, report.deferred_seconds, report.attempts
    )
}

/// The verified bundle of this version staged by an earlier run, else a new
/// download. A release that needs consent (unsigned) is not staged here; the
/// explorer window asks for it as before.
fn staged_or_new(version: &str) -> Result<StagedUpdate, String> {
    if let Ok(Some(bundle)) = crate::updater::load_staged_update() {
        if bundle.version() == version && crate::updater::verify_staged_update(&bundle).is_ok() {
            return Ok(bundle);
        }
    }
    crate::updater::stage_update(version, &UnsignedConsent::none())
}

/// Live blocker shown by `se update --check` (without the observer-only
/// worker deferral, since `--check` reports active resource holds).
pub(super) fn active_blocker(installation: &Installation) -> Option<InstallBlocker> {
    install_blocker(true, installation)
}

/// Why the update may not install now: a mounted Ghost view (any account), an
/// open explorer window, a running worker that did not report itself idle, a
/// running MCP call or job, or an open interactive `se shell` session.
fn install_blocker(apply: bool, installation: &Installation) -> Option<InstallBlocker> {
    if ghost_views_busy(installation) {
        return Some(InstallBlocker {
            code: "ghost_view_mounted",
            reason: "a Ghost view is mounted on this installation",
        });
    }
    if main_window_open() {
        return Some(InstallBlocker {
            code: "main_window_open",
            reason: "an explorer window is open",
        });
    }
    if !apply && crate::daemon::is_running() {
        return Some(InstallBlocker {
            code: "worker_busy",
            reason: "the background worker installs it when it is idle",
        });
    }
    if mcp_busy(installation) {
        return Some(InstallBlocker {
            code: "mcp_busy",
            reason: "an MCP call or job is running",
        });
    }
    // An interactive `se shell` terminal would end with the update; it
    // installs once the terminal closes. Sessions `se mcp` hosts are the
    // agent's and reopen on its next call.
    let terminals = crate::cli::shell_session::list_attachable();
    if terminals
        .iter()
        .any(|entry| entry.owner.starts_with("se shell"))
    {
        return Some(InstallBlocker {
            code: "shell_session_open",
            reason: "an se shell session is open",
        });
    }
    None
}

fn ghost_views_busy(installation: &Installation) -> bool {
    match installation.cli().parent() {
        Some(root) => crate::mcp_launcher::ghost_view_active_at(root),
        None => crate::mcp_launcher::ghost_view_active_in_current_installation(),
    }
}

/// `se mcp` holds `operations.lock` shared for each call and each background
/// job; the updater's drain needs it exclusively.
fn mcp_busy(installation: &Installation) -> bool {
    let Some(root) = installation.cli().parent() else {
        return false;
    };
    let Ok(mcp) = crate::mcp_launcher::Installation::load(root) else {
        return false;
    };
    matches!(mcp.lock("operations.lock", true), Err(error) if error.starts_with("lock_busy:"))
}

/// One automatic run per account at a time.
struct RunLock {
    _file: std::fs::File,
}

impl RunLock {
    fn acquire() -> Option<Self> {
        let path = crate::support_dirs::app_data_dir().join("auto_update.lock");
        let file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(path)
            .ok()?;
        file.try_lock().ok()?;
        Some(Self { _file: file })
    }
}
