//! Automatic updates (plan docs/plaene/2026-12-03-automatische-updates, E1–E3;
//! user 2026-12-03: „updates müssen automatisch bei den installationen
//! landen“). Every long-running se process (daemon, terminal worker, desktop
//! shell, `se mcp`, explorer window) calls [`spawn_if_due`] now and then. When
//! the last automatic check is older than [`CHECK_INTERVAL`], it starts
//! `se update --background` once, detached; that process checks the feed,
//! stages the verified files and installs them when nothing is in use.
use std::path::PathBuf;
use std::time::Duration;

use super::config::appdata_dir;
use super::os;

/// One check is one HTTPS read of the feed's `version.txt`. Hourly brings a
/// release to a running device within the hour at a negligible cost.
pub const CHECK_INTERVAL: Duration = Duration::from_secs(60 * 60);
/// A staged update the daemon could not install yet (an MCP call ran, the
/// window was open) is tried again after this time, not on every tick.
pub const RETRY_STAGED: Duration = Duration::from_secs(5 * 60);

const STAMP: &str = "auto_update_last.txt";
const WINDOW_LOCK: &str = "main_window.lock";

/// Who asks for an automatic update.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutoTrigger {
    /// The daemon or terminal worker, with no sync or exec job running: the
    /// update may install now (`--apply`).
    IdleWorker,
    /// Any other process: check and stage; install only while no worker runs.
    Observer,
}

/// Whether an automatic run is due. A stamp in the future (a clock set back)
/// counts as due.
pub fn due(now_secs: u64, last_secs: Option<u64>, interval: Duration) -> bool {
    match last_secs {
        None => true,
        Some(last) if last > now_secs => true,
        Some(last) => now_secs - last >= interval.as_secs(),
    }
}

/// The arguments of the started `se update`.
pub fn background_args(trigger: AutoTrigger) -> &'static [&'static str] {
    match trigger {
        AutoTrigger::IdleWorker => &["update", "--background", "--apply"],
        AutoTrigger::Observer => &["update", "--background"],
    }
}

/// Starts `se update --background` when an automatic run is due. Off while
/// „Automatisch aktualisieren“ is off or a rollback paused updates.
pub fn spawn_if_due(trigger: AutoTrigger) {
    if !os::AUTO_UPDATE_SUPPORTED {
        return;
    }
    // Cheap first: a daemon tick reads one small file and returns.
    let now = now_secs();
    let last = read_stamp();
    if !due(now, last, RETRY_STAGED) || !automatic_updates_on() {
        return;
    }
    // A staged or deferred update waits for an idle worker and no open window
    // or mounted Ghost view; without a worker any se process retries.
    let staged_waiting = || {
        (trigger == AutoTrigger::IdleWorker || !crate::daemon::is_running())
            && (matches!(super::staging::load_staged_update(), Ok(Some(_)))
                || super::deferred::load_deferred_update().is_some())
            && !main_window_open()
            && !crate::mcp_launcher::ghost_view_active_in_current_installation()
    };
    if !due(now, last, CHECK_INTERVAL) && !staged_waiting() {
        return;
    }
    write_stamp(now);
    let Some(cli) = installed_cli() else {
        append_log("auto: no se next to this program; automatic updates skipped");
        return;
    };
    if cli
        .parent()
        .is_some_and(|root| !os::can_update_installation(root))
    {
        return;
    }
    if let Err(error) = os::spawn_background(&cli, background_args(trigger)) {
        append_log(&format!("auto: {error}"));
    }
}

/// Whether [`spawn_if_due`] could start anything now (one small file read);
/// a caller with costly inputs asks first.
pub fn may_run_now() -> bool {
    os::AUTO_UPDATE_SUPPORTED && due(now_secs(), read_stamp(), RETRY_STAGED)
}

/// Automatic checks follow the existing switch and the rollback pause.
pub fn automatic_updates_on() -> bool {
    super::config::startup_check_enabled() && !super::archive::is_auto_update_paused()
}

/// The `se` of this installation: the one next to the app, the running `se`
/// itself, or for an MCP runtime copy the `se` of its installation.
fn installed_cli() -> Option<PathBuf> {
    let candidate = match crate::mcp_launcher::Installation::current() {
        Ok(Some(installation)) => {
            let name = os::installed_cli_path().ok()?.file_name()?.to_owned();
            installation.root.join(name)
        }
        _ => os::installed_cli_path().ok()?,
    };
    candidate.is_file().then_some(candidate)
}

/// Held by the explorer window while it is open, so an automatic update
/// waits for its close instead of closing it.
pub struct MainWindowPresence {
    _file: std::fs::File,
}

/// Mark this process as an open explorer window (shared: several windows).
pub fn hold_main_window() -> Option<MainWindowPresence> {
    hold_main_window_in(&appdata_dir())
}

/// Whether an explorer window of this account is open.
pub fn main_window_open() -> bool {
    main_window_open_in(&appdata_dir())
}

pub(super) fn hold_main_window_in(dir: &std::path::Path) -> Option<MainWindowPresence> {
    let file = open_window_lock(dir)?;
    file.lock_shared().ok()?;
    Some(MainWindowPresence { _file: file })
}

pub(super) fn main_window_open_in(dir: &std::path::Path) -> bool {
    let Some(file) = open_window_lock(dir) else {
        return false;
    };
    match file.try_lock() {
        Ok(()) => {
            let _ = file.unlock();
            false
        }
        Err(std::fs::TryLockError::WouldBlock) => true,
        Err(std::fs::TryLockError::Error(_)) => false,
    }
}

fn open_window_lock(dir: &std::path::Path) -> Option<std::fs::File> {
    std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(dir.join(WINDOW_LOCK))
        .ok()
}

fn read_stamp() -> Option<u64> {
    std::fs::read_to_string(appdata_dir().join(STAMP))
        .ok()?
        .trim()
        .parse()
        .ok()
}

fn write_stamp(now: u64) {
    let _ = crate::support_dirs::write_private_atomic(
        &appdata_dir().join(STAMP),
        now.to_string().as_bytes(),
    );
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0)
}

/// One line in the helper's `updater.log`, in its format.
pub fn append_log(message: &str) {
    use std::io::Write;
    let path = appdata_dir().join("updater.log");
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(file, "[{}] {message}", now_secs());
    }
}

#[cfg(test)]
#[path = "auto_tests.rs"]
mod tests;
