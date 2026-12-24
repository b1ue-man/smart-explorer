//! Run and cancel requests to the background service (plan C7): one file
//! per request, `<sync-data>/run-requests/<job-id>.[<sender>.]<request_id>.req`,
//! written atomically by the CLI (`se sync run`, `se sync cancel`) and by
//! the coordinator link for a counterpart's command. The service takes them
//! in every tick, oldest first, removes each file and acts on it; the
//! result of a counterpart's request waits in `results/<key>.<job-id>.<request_id>.json`
//! until the link sends it back (C4).
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::outbox::valid_request_id;
use super::store::valid_job_id;
use crate::partner::core::types::{PartnerResult, RunCauseWire};

/// Folder of the requests below the sync data folder.
pub const RUN_REQUESTS_DIR: &str = "run-requests";
const REQUEST_SUFFIX: &str = ".req";
const MAX_REQUEST_BYTES: u64 = 16 * 1024;
/// `from` of a request issued on this device.
pub const LOCAL: &str = "local";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunAction {
    Run,
    Cancel,
}

/// One request (C7).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunRequest {
    pub job_id: String,
    pub action: RunAction,
    #[serde(default)]
    pub cause: RunCauseWire,
    /// `local` or the device ID of the counterpart that asked.
    pub from: String,
    pub request_id: String,
    pub at_ms: i64,
    #[serde(default)]
    pub binding: String,
}

/// The result of a counterpart's request, for the link (C4).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestOutcome {
    pub job_id: String,
    pub from: String,
    pub result: PartnerResult,
}

/// `<sync-data>/run-requests`.
pub fn default_dir() -> PathBuf {
    crate::support_dirs::sync_data_dir().join(RUN_REQUESTS_DIR)
}

fn checked(request: &RunRequest) -> io::Result<()> {
    if !valid_job_id(&request.job_id) || !valid_request_id(&request.request_id) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Laufanforderung mit ungültiger Kennung",
        ));
    }
    Ok(())
}

// A peer may choose its request IDs; it must not replace another sender's file.
fn file_name(job: &str, from: &str, id: &str) -> String {
    if from == LOCAL {
        format!("{job}.{id}{REQUEST_SUFFIX}")
    } else {
        format!(
            "{job}.{}.{id}{REQUEST_SUFFIX}",
            super::store::coordinator_key(from)
        )
    }
}

pub(super) fn queued(job: &str, from: &str, id: &str) -> bool {
    default_dir()
        .join(file_name(job, from, id))
        .try_exists()
        .unwrap_or(true)
}

/// Writes one request; a request with the same IDs and sender is replaced.
pub fn write(dir: &Path, request: &RunRequest) -> io::Result<()> {
    checked(request)?;
    let bytes = serde_json::to_vec(request).map_err(io::Error::other)?;
    let name = file_name(&request.job_id, &request.from, &request.request_id);
    crate::support_dirs::write_private_atomic(&dir.join(name), &bytes)
}

/// Takes every request, oldest first: each file is removed whether it could
/// be read or not, so a broken file never blocks the others. A staging file
/// of an atomic write is no request and stays.
pub fn take_all(dir: &Path) -> Vec<Result<RunRequest, String>> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Vec::new(),
        Err(error) => return vec![Err(format!("run-requests: {error}"))],
    };
    let mut files: Vec<(String, PathBuf)> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            (name.ends_with(REQUEST_SUFFIX) && !name.starts_with('.')).then(|| (name, entry.path()))
        })
        .collect();
    files.sort();
    let mut taken: Vec<Result<RunRequest, String>> = files
        .into_iter()
        .map(|(name, path)| {
            let read = read_request(&path, &name);
            if let Err(error) = std::fs::remove_file(&path) {
                if error.kind() != io::ErrorKind::NotFound {
                    return Err(format!("{name}: nicht entfernt: {error}"));
                }
            }
            read
        })
        .collect();
    taken.sort_by_key(|request| {
        request
            .as_ref()
            .map(|request| request.at_ms)
            .unwrap_or(i64::MIN)
    });
    taken
}

fn read_request(path: &Path, name: &str) -> Result<RunRequest, String> {
    let text = crate::support_dirs::read_private_text(path, MAX_REQUEST_BYTES)
        .map_err(|error| format!("{name}: {error}"))?;
    let request: RunRequest =
        serde_json::from_str(&text).map_err(|error| format!("{name}: {error}"))?;
    checked(&request).map_err(|error| format!("{name}: {error}"))?;
    if name != file_name(&request.job_id, &request.from, &request.request_id) {
        return Err(format!("{name}: Inhalt passt nicht zum Dateinamen"));
    }
    Ok(request)
}

/// Keeps the result of a counterpart's request for the link.
pub fn record_outcome(dir: &Path, outcome: &RequestOutcome) -> io::Result<()> {
    let path = outcome_path(dir, outcome)?;
    let bytes = serde_json::to_vec(outcome).map_err(io::Error::other)?;
    let _guard = outcome_lock(dir)?;
    crate::support_dirs::write_private_atomic(&path, &bytes)
}

fn outcome_lock(dir: &Path) -> io::Result<std::fs::File> {
    let folder = dir.join("results");
    crate::support_dirs::ensure_private_dir(&folder)?;
    let lock = crate::support_dirs::open_private_lock(&folder.join(".lock"))?;
    lock.lock()?;
    Ok(lock)
}

fn outcome_path(dir: &Path, outcome: &RequestOutcome) -> io::Result<PathBuf> {
    if !valid_job_id(&outcome.job_id) || !valid_request_id(&outcome.result.request_id) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "ungültige Kennung",
        ));
    }
    Ok(dir.join("results").join(format!(
        "{}.{}.{}.json",
        super::store::coordinator_key(&outcome.from),
        outcome.job_id,
        outcome.result.request_id
    )))
}

/// Acknowledge only the saved value; another producer may have replaced
/// this request while the coordinator was writing the route.
pub fn ack_outcome(dir: &Path, outcome: &RequestOutcome) -> io::Result<()> {
    let path = outcome_path(dir, outcome)?;
    let _guard = outcome_lock(dir)?;
    let raw = match crate::support_dirs::read_private_text(&path, MAX_REQUEST_BYTES) {
        Ok(raw) => raw,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    if serde_json::from_str::<RequestOutcome>(&raw)? == *outcome {
        std::fs::remove_file(path)?;
    }
    Ok(())
}

/// Read pending results. Acknowledge each only after durable processing.
pub fn take_outcomes(dir: &Path) -> Vec<RequestOutcome> {
    let results = dir.join("results");
    let Ok(entries) = std::fs::read_dir(&results) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(id) = name.strip_suffix(".json") else {
            continue;
        };
        if !valid_request_id(id.rsplit('.').next().unwrap_or_default()) {
            continue;
        }
        let path = entry.path();
        match crate::support_dirs::read_private_text(&path, MAX_REQUEST_BYTES)
            .map_err(|error| error.to_string())
            .and_then(|text| {
                serde_json::from_str::<RequestOutcome>(&text).map_err(|error| error.to_string())
            }) {
            Ok(outcome) if outcome_path(dir, &outcome).is_ok_and(|p| p == path) => out.push(outcome),
            Ok(_) => crate::worker_log::log(&format!("run-requests result {name}: invalid identity")),
            Err(error) => crate::worker_log::log(&format!("run-requests result {name}: {error}")),
        }
    }
    out
}
