//! Persisted visibility record for deferred automatic updates.
//!
//! When an automatic update defers (e.g., because a Ghost view is mounted, an
//! explorer window is open, or an MCP call is running), this record tracks the
//! version, reason, first deferral timestamp, and attempt count so `se update
//! --check`, `se mcp` status, and logs never leave a long deferral invisible.
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::config::appdata_dir;

const DEFERRED_FILE: &str = "deferred_update.json";
/// Threshold after which a deferred update emits a prominent warning.
pub const LONG_DEFERRAL_WARN: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeferredUpdate {
    pub version: String,
    pub code: String,
    pub reason: String,
    pub deferred_since: u64,
    pub last_checked: u64,
    pub attempts: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DeferredUpdateReport {
    pub version: String,
    pub code: String,
    pub reason: String,
    pub deferred_since: u64,
    pub last_checked: u64,
    pub attempts: u32,
    pub deferred_seconds: u64,
    pub long_deferred: bool,
}

impl DeferredUpdate {
    fn into_report(self, now: u64) -> DeferredUpdateReport {
        let deferred_seconds = now.saturating_sub(self.deferred_since);
        DeferredUpdateReport {
            version: self.version,
            code: self.code,
            reason: self.reason,
            deferred_since: self.deferred_since,
            last_checked: self.last_checked,
            attempts: self.attempts,
            deferred_seconds,
            long_deferred: deferred_seconds >= LONG_DEFERRAL_WARN.as_secs(),
        }
    }
}

pub fn record_deferred_update(version: &str, code: &str, reason: &str) -> DeferredUpdateReport {
    record_deferred_update_in(&appdata_dir(), now_secs(), version, code, reason)
}

pub fn record_deferred_update_in(
    dir: &Path,
    now: u64,
    version: &str,
    code: &str,
    reason: &str,
) -> DeferredUpdateReport {
    let existing = read_raw(dir);
    let (deferred_since, attempts) = match existing {
        Some(prev) if prev.version == version && prev.deferred_since <= now => {
            (prev.deferred_since, prev.attempts.saturating_add(1))
        }
        _ => (now, 1),
    };
    let record = DeferredUpdate {
        version: version.to_string(),
        code: code.to_string(),
        reason: reason.to_string(),
        deferred_since,
        last_checked: now,
        attempts,
    };
    if let Ok(bytes) = serde_json::to_vec_pretty(&record) {
        let _ = crate::support_dirs::write_private_atomic(&dir.join(DEFERRED_FILE), &bytes);
    }
    record.into_report(now)
}

pub fn load_deferred_update() -> Option<DeferredUpdateReport> {
    load_deferred_update_in(&appdata_dir(), now_secs())
}

pub fn load_deferred_update_in(dir: &Path, now: u64) -> Option<DeferredUpdateReport> {
    read_raw(dir).map(|record| record.into_report(now))
}

pub fn clear_deferred_update() {
    clear_deferred_update_in(&appdata_dir());
}

pub fn clear_deferred_update_in(dir: &Path) {
    let _ = std::fs::remove_file(dir.join(DEFERRED_FILE));
}

fn read_raw(dir: &Path) -> Option<DeferredUpdate> {
    let bytes = std::fs::read(dir.join(DEFERRED_FILE)).ok()?;
    if bytes.len() > 16 * 1024 {
        return None;
    }
    serde_json::from_slice(&bytes).ok()
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_ghost_safety_task_deferred_record_tracks_duration_and_long_warning() {
        let dir = tempfile::tempdir().unwrap();
        assert!(load_deferred_update_in(dir.path(), 1_000).is_none());

        let first = record_deferred_update_in(
            dir.path(),
            1_000,
            "0.5.233",
            "ghost_view_mounted",
            "a Ghost view is mounted",
        );
        assert_eq!(first.attempts, 1);
        assert_eq!(first.deferred_since, 1_000);
        assert_eq!(first.deferred_seconds, 0);
        assert!(!first.long_deferred);

        let later = record_deferred_update_in(
            dir.path(),
            1_000 + LONG_DEFERRAL_WARN.as_secs(),
            "0.5.233",
            "ghost_view_mounted",
            "a Ghost view is mounted",
        );
        assert_eq!(later.attempts, 2);
        assert_eq!(later.deferred_since, 1_000);
        assert!(later.long_deferred);

        let loaded = load_deferred_update_in(dir.path(), 1_000 + LONG_DEFERRAL_WARN.as_secs() + 60)
            .expect("deferred record readable");
        assert_eq!(loaded.version, "0.5.233");
        assert!(loaded.long_deferred);

        // Newer version resets deferral start and attempt count.
        let newer = record_deferred_update_in(
            dir.path(),
            200_000,
            "0.5.234",
            "mcp_busy",
            "an MCP call is running",
        );
        assert_eq!(newer.attempts, 1);
        assert_eq!(newer.deferred_since, 200_000);
        assert!(!newer.long_deferred);

        clear_deferred_update_in(dir.path());
        assert!(load_deferred_update_in(dir.path(), 200_001).is_none());
    }
}
