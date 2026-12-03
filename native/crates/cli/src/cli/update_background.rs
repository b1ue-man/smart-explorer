//! `se update --background [--apply]`: the automatic update a long-running se
//! process starts (`updater::auto::spawn_if_due`; plan
//! docs/plaene/2026-12-03-automatische-updates, E2–E4). It prints nothing; its
//! outcome is one line in `updater.log`.
use crate::updater::auto::{append_log, automatic_updates_on, main_window_open};
use crate::updater::{HelperStart, Installation, StagedUpdate, UnsignedConsent};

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
    let Some(check) = crate::updater::check_feed()? else {
        return Ok("no update feed is configured".into());
    };
    let version = check.feed_version.clone();
    // Never a downgrade (`is_newer(a, b)`: a is newer than b).
    if !check.update_available || crate::updater::is_newer(&check.current_version, &version) {
        return Ok(format!("{} is current", check.current_version));
    }
    super::failure::preflight(&installation)?;
    let blocker = install_blocker(apply, &installation);
    match &installation {
        Installation::Desktop { .. } => {
            let bundle = staged_or_new(&version)?;
            if let Some(reason) = blocker {
                return Ok(format!("{version} staged; installs later: {reason}"));
            }
            let start = HelperStart::Background;
            crate::updater::apply_staged_update_for_as(&bundle, &installation, start)?;
            Ok(format!("{version} handed to the updater"))
        }
        Installation::TerminalOnly { cli } => {
            if let Some(reason) = blocker {
                return Ok(format!("{version} available; installs later: {reason}"));
            }
            let installed = super::install_terminal_only(cli, &version, &UnsignedConsent::none())?;
            Ok(format!(
                "{version} installed at {}",
                installed.target.display()
            ))
        }
    }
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

/// Why the update may not install now: an open explorer window (it installs
/// when the window closes), a running worker that did not report itself idle,
/// a running MCP call or job, or an open interactive `se shell` session.
fn install_blocker(apply: bool, installation: &Installation) -> Option<&'static str> {
    if main_window_open() {
        return Some("an explorer window is open");
    }
    if !apply && crate::daemon::is_running() {
        return Some("the background worker installs it when it is idle");
    }
    if mcp_busy(installation) {
        return Some("an MCP call or job is running");
    }
    // An interactive `se shell` terminal would end with the update; it
    // installs once the terminal closes. Sessions `se mcp` hosts are the
    // agent's and reopen on its next call.
    let terminals = crate::cli::shell_session::list_attachable();
    if terminals
        .iter()
        .any(|entry| entry.owner.starts_with("se shell"))
    {
        return Some("an se shell session is open");
    }
    None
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
