use super::platform;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::sync::atomic::{AtomicU64, Ordering};

/// Default tick (seconds) between schedule evaluations. Kept short so real-time
/// and on-connect jobs react within a few seconds; editable via `cadence.txt`.
const DEFAULT_TICK_SECS: u64 = 15;
/// Tick used while the cadence control cannot be read (scheduling blocked).
const FALLBACK_TICK_SECS: u64 = 15;
static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

pub fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn sync_dir() -> std::path::PathBuf {
    crate::support_dirs::sync_data_dir()
}

fn heartbeat_path() -> std::path::PathBuf {
    sync_dir().join("daemon.heartbeat")
}
pub(super) fn stop_path() -> std::path::PathBuf {
    sync_dir().join("daemon.stop")
}
fn log_path() -> std::path::PathBuf {
    sync_dir().join("daemon.log")
}
fn cadence_path() -> std::path::PathBuf {
    sync_dir().join("cadence.txt")
}
fn pause_path() -> std::path::PathBuf {
    sync_dir().join("pause.until")
}
fn autopause_path() -> std::path::PathBuf {
    sync_dir().join("autopause.txt")
}

/// Tick length in seconds (clamped 2..=3600). Editable by the GUI.
pub fn cadence_secs() -> io::Result<u64> {
    match read_optional(&cadence_path())? {
        Some(value) => parse_cadence(&value),
        None => Ok(DEFAULT_TICK_SECS),
    }
}

pub fn set_cadence_secs(v: u64) -> io::Result<()> {
    write_control(&cadence_path(), &v.clamp(2, 3600).to_string())
}

/// Pause all background syncs until `unix_ts` (0 or absent = not paused;
/// `i64::MAX` = indefinitely).
pub fn pause_until(unix_ts: i64) -> io::Result<()> {
    write_control(&pause_path(), &unix_ts.to_string())
}
pub fn pause_for_secs(secs: i64) -> io::Result<()> {
    let until = now_secs()
        .checked_add(secs.max(0))
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "pause duration overflow"))?;
    pause_until(until)
}
pub fn pause_indefinite() -> io::Result<()> {
    pause_until(i64::MAX)
}
pub fn resume() -> io::Result<()> {
    remove_control(&pause_path())
}
/// Seconds remaining on a manual pause (None = not paused; Some(i64::MAX) = forever).
pub fn pause_remaining() -> io::Result<Option<i64>> {
    let Some(value) = read_optional(&pause_path())? else {
        return Ok(None);
    };
    let ts = parse_i64_control(&value, "pause deadline")?;
    if ts == i64::MAX {
        return Ok(Some(i64::MAX));
    }
    let rem = ts.saturating_sub(now_secs());
    if rem > 0 {
        Ok(Some(rem))
    } else {
        Ok(None)
    }
}

/// Auto-pause toggles (`battery`, `metered`) persisted as `b,m` 0/1 flags.
pub fn autopause_flags() -> io::Result<(bool, bool)> {
    match read_optional(&autopause_path())? {
        Some(value) => parse_autopause(&value),
        None => Ok((false, false)),
    }
}
pub fn set_autopause_flags(battery: bool, metered: bool) -> io::Result<()> {
    write_control(
        &autopause_path(),
        &format!("{},{}", battery as u8, metered as u8),
    )
}

/// Which automatic-pause conditions this platform can observe; settings
/// offer only these toggles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AutopauseSupport {
    pub battery_saver: bool,
    pub metered: bool,
}

pub fn autopause_support() -> AutopauseSupport {
    let (battery_saver, metered) = platform::autopause_conditions_supported();
    AutopauseSupport {
        battery_saver,
        metered,
    }
}

/// Why background syncs currently hold off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PauseReason {
    Manual,
    BatterySaver,
    MeteredNetwork,
}

/// The active pause, if any: a manual pause first, then an enabled
/// auto-pause condition that currently holds.
pub fn pause_reason() -> io::Result<Option<PauseReason>> {
    if pause_remaining()?.is_some() {
        return Ok(Some(PauseReason::Manual));
    }
    let (battery, metered) = autopause_flags()?;
    if battery && platform::battery_saver_on() {
        return Ok(Some(PauseReason::BatterySaver));
    }
    if metered && platform::on_metered_network() {
        return Ok(Some(PauseReason::MeteredNetwork));
    }
    Ok(None)
}

/// Should background syncs hold off right now? (manual pause OR an enabled
/// auto-pause condition is currently true.)
pub fn paused() -> io::Result<bool> {
    Ok(pause_reason()?.is_some())
}

/// What the scheduling loop may do during one tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SchedulingControls {
    /// Jobs may run (no pause; every control was readable).
    pub(super) permit_mutation: bool,
    pub(super) tick_secs: u64,
    /// The host holds scheduled enqueues (`HostState::defer_scheduling`).
    /// Running jobs, queued jobs and catch-up runs are not affected.
    pub(super) defer_scheduling: bool,
}

/// How the startup pass of a worker start (or of enabling sync) proceeds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StartupPass {
    Run,
    /// Kept for the first tick the host no longer defers scheduling.
    Defer,
    /// Paused or blocked: skipped like before.
    Skip,
}

impl SchedulingControls {
    /// Scheduled work (startup, timer, real-time and on-connect jobs) may be
    /// enqueued now.
    pub(super) fn may_schedule(&self, sync_enabled: bool) -> bool {
        sync_enabled && self.permit_mutation && !self.defer_scheduling
    }

    pub(super) fn startup_pass(&self) -> StartupPass {
        if !self.permit_mutation {
            StartupPass::Skip
        } else if self.defer_scheduling {
            StartupPass::Defer
        } else {
            StartupPass::Run
        }
    }
}

pub(super) fn scheduling_controls() -> SchedulingControls {
    let defer_scheduling = super::host_state::host_state().defer_scheduling;
    let tick_secs = match cadence_secs() {
        Ok(value) => value,
        Err(error) => {
            log(&format!(
                "scheduled sync blocked: cadence control could not be read: {error}"
            ));
            return SchedulingControls {
                permit_mutation: false,
                tick_secs: FALLBACK_TICK_SECS,
                defer_scheduling,
            };
        }
    };
    match paused() {
        Ok(is_paused) => SchedulingControls {
            permit_mutation: !is_paused,
            tick_secs,
            defer_scheduling,
        },
        Err(error) => {
            log(&format!(
                "scheduled sync blocked: pause control could not be read: {error}"
            ));
            SchedulingControls {
                permit_mutation: false,
                tick_secs,
                defer_scheduling,
            }
        }
    }
}

pub fn write_heartbeat() {
    let _ = crate::support_dirs::write_private_atomic(
        &heartbeat_path(),
        now_secs().to_string().as_bytes(),
    );
    // Project Sync (plan C4 „Fassung des eigenen Dienstes“, N7-01): this
    // version's share host gate is in force.
    let _ = crate::project::host_gate::announce();
}

pub fn clear_heartbeat() {
    let _ = std::fs::remove_file(heartbeat_path());
}

/// Seconds since the daemon last beat (None = never / unreadable).
pub fn last_heartbeat_age() -> Option<i64> {
    let s = std::fs::read_to_string(heartbeat_path()).ok()?;
    let t: i64 = s.trim().parse().ok()?;
    Some((now_secs() - t).max(0))
}

/// Best-effort "is a background daemon alive?" - true if it beat within a couple
/// of tick cycles. Used by the GUI for its status line.
pub fn is_running() -> bool {
    let cadence = cadence_secs().unwrap_or(DEFAULT_TICK_SECS);
    last_heartbeat_age()
        .map(|a| a < (cadence as i64) * 2 + 30)
        .unwrap_or(false)
}

/// The last `lines` lines of the daemon log (for the GUI log viewer).
/// Reads a bounded tail window near EOF and decodes losslessly so a single
/// non-UTF-8 byte or multi-megabyte log never blanks out or stalls the viewer.
pub fn read_log_tail(lines: usize) -> String {
    read_log_tail_from(&log_path(), lines)
}

fn read_log_tail_from(path: &std::path::Path, lines: usize) -> String {
    let Ok(mut file) = std::fs::File::open(path) else {
        return "(noch kein Protokoll)".to_string();
    };
    if lines == 0 {
        return String::new();
    }
    let window = (lines.saturating_mul(512)).clamp(64 * 1024, 1024 * 1024) as u64;
    let Ok(end) = file.seek(SeekFrom::End(0)) else {
        return "(noch kein Protokoll)".to_string();
    };
    let start = end.saturating_sub(window);
    if file.seek(SeekFrom::Start(start)).is_err() {
        return "(noch kein Protokoll)".to_string();
    }
    let mut raw = Vec::new();
    if file
        .take(window.saturating_add(64 * 1024))
        .read_to_end(&mut raw)
        .is_err()
    {
        return "(noch kein Protokoll)".to_string();
    }
    let mut slice = raw.as_slice();
    if start > 0 {
        let mut skip = 0usize;
        while skip < 3 && skip < slice.len() && (slice[skip] & 0b1100_0000) == 0b1000_0000 {
            skip += 1;
        }
        slice = &slice[skip..];
    }
    let decoded = String::from_utf8_lossy(slice);
    let mut tail: Vec<&str> = decoded.lines().rev().take(lines).collect();
    tail.reverse();
    tail.join("\n")
}

pub fn request_stop() -> io::Result<()> {
    write_control(&stop_path(), "stop")
}

pub use crate::worker_log::log;

pub(super) fn read_optional(path: &std::path::Path) -> io::Result<Option<String>> {
    match std::fs::read_to_string(path) {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn parse_cadence(value: &str) -> io::Result<u64> {
    value
        .trim()
        .parse::<u64>()
        .map(|value| value.clamp(2, 3600))
        .map_err(|error| invalid_data("cadence", error))
}

fn parse_i64_control(value: &str, label: &str) -> io::Result<i64> {
    value
        .trim()
        .parse::<i64>()
        .map_err(|error| invalid_data(label, error))
}

fn parse_autopause(value: &str) -> io::Result<(bool, bool)> {
    let values: Vec<&str> = value.trim().split(',').collect();
    if values.len() != 2 || values.iter().any(|value| !matches!(*value, "0" | "1")) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "auto-pause flags must be exactly two comma-separated 0/1 values",
        ));
    }
    Ok((values[0] == "1", values[1] == "1"))
}

fn invalid_data(label: &str, error: impl std::fmt::Display) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("invalid {label}: {error}"),
    )
}

pub(super) fn write_control(path: &std::path::Path, value: &str) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "control path has no parent"))?;
    std::fs::create_dir_all(parent)?;
    let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let temp = parent.join(format!(
        ".{}.{}.{}.tmp",
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("control"),
        std::process::id(),
        sequence
    ));
    let result = (|| {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        file.write_all(value.as_bytes())?;
        file.flush()?;
        file.sync_all()?;
        drop(file);
        platform::atomic_replace(&temp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

fn remove_control(path: &std::path::Path) -> io::Result<()> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn malformed_controls_are_errors_instead_of_disabling_safety() {
        assert_eq!(
            parse_cadence("not-a-number").unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        assert_eq!(
            parse_i64_control("?", "pause deadline").unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        assert_eq!(
            parse_autopause("1").unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        assert_eq!(
            parse_autopause("1,maybe").unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
    }

    #[test]
    fn android_background_task_defer_scheduling_gates_only_scheduled_enqueues() {
        let open = SchedulingControls {
            permit_mutation: true,
            tick_secs: 15,
            defer_scheduling: false,
        };
        let deferred = SchedulingControls {
            defer_scheduling: true,
            ..open
        };
        let paused = SchedulingControls {
            permit_mutation: false,
            ..deferred
        };
        assert!(open.may_schedule(true));
        assert!(!open.may_schedule(false));
        assert_eq!(open.startup_pass(), StartupPass::Run);
        // Deferred: nothing scheduled is enqueued, the startup pass waits,
        // and running jobs / catch-up keep their `permit_mutation` gate.
        assert!(!deferred.may_schedule(true));
        assert!(deferred.permit_mutation);
        assert_eq!(deferred.startup_pass(), StartupPass::Defer);
        // A pause still skips the pass and blocks running jobs as before.
        assert!(!paused.may_schedule(true));
        assert_eq!(paused.startup_pass(), StartupPass::Skip);
    }

    #[test]
    fn control_replacement_preserves_complete_values() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("control");
        write_control(&path, "first").unwrap();
        write_control(&path, "second").unwrap();
        assert_eq!(std::fs::read_to_string(path).unwrap(), "second");
    }

    #[test]
    fn read_log_tail_tolerates_non_utf8_bytes_and_bounds_large_files() {
        let directory = tempfile::tempdir().unwrap();
        let missing = directory.path().join("absent.log");
        assert_eq!(read_log_tail_from(&missing, 10), "(noch kein Protokoll)");

        let log_file = directory.path().join("daemon.log");
        let mut bytes = Vec::new();
        for idx in 0..2000usize {
            bytes.extend_from_slice(format!("zeile-{idx:04}-äöü-padding-0123456789abcdef\n").as_bytes());
        }
        bytes.extend_from_slice(b"vorletzte-\xff\xfe-zeile\nletzte-zeile\n");
        std::fs::write(&log_file, &bytes).unwrap();
        assert!(bytes.len() > 64 * 1024);

        let tail = read_log_tail_from(&log_file, 3);
        let lines: Vec<&str> = tail.lines().collect();
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0], "zeile-1999-äöü-padding-0123456789abcdef");
        assert!(lines[1].starts_with("vorletzte-"));
        assert!(lines[1].ends_with("-zeile"));
        assert_eq!(lines[2], "letzte-zeile");
    }
}
