//! Commands of a counterpart to its coordinator (plan C4 „Zustellung“):
//! one file per command, `<k>/outbox/<job-id>/<request_id>.json`, written
//! atomically by the surface that issues it; the host hands every pending
//! command to the coordinator until a result for it comes back (at least
//! once; the coordinator runs each `request_id` once, `RecentIds`). The
//! last 32 results per counterpart stay in `<k>/results/<job-id>.json` for
//! the surfaces (P-05).
use std::io;
use std::path::Path;

use super::store::{valid_job_id, PartnerStore};
use crate::partner::core::types::{PartnerAction, PartnerCommand, PartnerResult};

/// Open commands per counterpart (N-01).
pub const MAX_PENDING: usize = 32;
/// Results kept per counterpart.
pub const MAX_RESULTS: usize = 32;
const MAX_COMMAND_BYTES: u64 = 4 * 1024 * 1024;
const MAX_RESULTS_BYTES: u64 = 1024 * 1024;

/// A request ID: 16 hex characters.
pub fn valid_request_id(id: &str) -> bool {
    id.len() == 16 && id.bytes().all(|b| b.is_ascii_hexdigit())
}

fn new_request_id() -> io::Result<String> {
    let mut bytes = [0u8; 8];
    getrandom::getrandom(&mut bytes).map_err(|error| io::Error::other(error.to_string()))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Queues `action` for the coordinator of the counterpart (`device_id`,
/// `job_id`). Refused without that counterpart and with 32 open commands.
pub fn enqueue(
    store: &PartnerStore,
    device_id: &str,
    job_id: &str,
    action: PartnerAction,
    now_ms: i64,
) -> Result<PartnerCommand, String> {
    enqueue_at(store, device_id, job_id, action, now_ms, None)
}

/// Never rebase an open form or a local trigger onto an unseen folder pair.
/// The coordinator checks the original sequence against its route window.
pub(crate) fn enqueue_at(
    store: &PartnerStore,
    device_id: &str,
    job_id: &str,
    action: PartnerAction,
    now_ms: i64,
    basis: Option<(&str, u64)>,
) -> Result<PartnerCommand, String> {
    let _guard = store.lock().map_err(|error| error.to_string())?;
    let Some(record) = store.get(device_id, job_id)? else {
        return Err(format!("Kein Gegenstück {job_id} gefunden"));
    };
    let (epoch, seq) = basis.unwrap_or((&record.epoch, record.seq));
    if epoch != record.epoch || seq > record.seq {
        return Err("Gegenstück inzwischen geändert – bitte neu öffnen".into());
    }
    let open = pending(store, device_id, job_id).map_err(|error| error.to_string())?;
    if open.len() >= MAX_PENDING {
        return Err(format!(
            "zu viele offene Befehle für {}",
            record.coordinator.label
        ));
    }
    let command = PartnerCommand {
        basis: (epoch.to_owned(), seq),
        request_id: new_request_id().map_err(|error| error.to_string())?,
        action,
        issued_ms: now_ms,
    };
    let bytes = serde_json::to_vec(&command).map_err(|error| error.to_string())?;
    if bytes.len() as u64 > MAX_COMMAND_BYTES {
        return Err("Der Befehl für das Gegenstück ist zu groß".into());
    }
    let path = store
        .outbox_dir(device_id, job_id)
        .join(format!("{}.json", command.request_id));
    crate::support_dirs::write_private_atomic(&path, &bytes).map_err(|error| error.to_string())?;
    Ok(command)
}

/// The open commands of one counterpart, oldest first. Only complete files
/// count: a staging file of an atomic write (`.se-private-….tmp`) or any
/// other name is never read (UA-03).
pub fn pending(
    store: &PartnerStore,
    device_id: &str,
    job_id: &str,
) -> io::Result<Vec<PartnerCommand>> {
    if !valid_job_id(job_id) {
        return Ok(Vec::new());
    }
    let dir = store.outbox_dir(device_id, job_id);
    let entries = match std::fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(id) = name.strip_suffix(".json") else {
            continue;
        };
        if !valid_request_id(id) {
            continue;
        }
        match read_command(&entry.path()) {
            Ok(command) if command.request_id == id => out.push(command),
            Ok(_) => crate::worker_log::log(&format!(
                "partner outbox: {name} names another request; skipped"
            )),
            Err(error) => {
                crate::worker_log::log(&format!("partner outbox: {name} unreadable: {error}"))
            }
        }
    }
    out.sort_by(|a, b| (a.issued_ms, &a.request_id).cmp(&(b.issued_ms, &b.request_id)));
    Ok(out)
}

/// The open commands of one counterpart as the wire carries them: each as
/// its own JSON value (UA-15).
pub fn pending_values(
    store: &PartnerStore,
    device_id: &str,
    job_id: &str,
) -> io::Result<Vec<serde_json::Value>> {
    pending(store, device_id, job_id)?
        .iter()
        .map(|command| serde_json::to_value(command).map_err(io::Error::other))
        .collect()
}

fn read_command(path: &Path) -> Result<PartnerCommand, String> {
    let text = crate::support_dirs::read_private_text(path, MAX_COMMAND_BYTES)
        .map_err(|error| error.to_string())?;
    serde_json::from_str(&text).map_err(|error| error.to_string())
}

/// Takes the results the coordinator sent: each settles its command (the
/// outbox file goes) and joins the kept results, the newest last, at most
/// 32, one per request ID. A result with an invalid request ID is dropped.
pub fn settle(
    store: &PartnerStore,
    device_id: &str,
    job_id: &str,
    results: &[PartnerResult],
) -> io::Result<()> {
    if results.is_empty() || !valid_job_id(job_id) {
        return Ok(());
    }
    let _guard = store.lock()?;
    let mut settled = Vec::new();
    let mut kept = load_results(store, device_id, job_id);
    for result in results
        .iter()
        .filter(|result| valid_request_id(&result.request_id))
    {
        let path = store
            .outbox_dir(device_id, job_id)
            .join(format!("{}.json", result.request_id));
        if !path.try_exists()? || result.message.len() > 4096 {
            continue;
        }
        settled.push(path);
        kept.retain(|earlier| earlier.request_id != result.request_id);
        kept.push(result.clone());
    }
    if settled.is_empty() {
        return Ok(());
    }
    let excess = kept.len().saturating_sub(MAX_RESULTS);
    kept.drain(..excess);
    let bytes = serde_json::to_vec(&kept).map_err(io::Error::other)?;
    // Keep the command retryable until its result is durable.
    crate::support_dirs::write_private_atomic(&store.results_path(device_id, job_id), &bytes)?;
    for path in settled {
        match std::fs::remove_file(&path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    Ok(())
}

/// The kept results of one counterpart, the newest last; an unreadable
/// file counts as none (it only feeds the display).
pub fn results(store: &PartnerStore, device_id: &str, job_id: &str) -> Vec<PartnerResult> {
    if !valid_job_id(job_id) {
        return Vec::new();
    }
    load_results(store, device_id, job_id)
}

fn load_results(store: &PartnerStore, device_id: &str, job_id: &str) -> Vec<PartnerResult> {
    let path = store.results_path(device_id, job_id);
    match crate::support_dirs::read_private_text(&path, MAX_RESULTS_BYTES) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_else(|error| {
            crate::worker_log::log(&format!(
                "partner results {}: unreadable, started anew: {error}",
                path.display()
            ));
            Vec::new()
        }),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(error) => {
            crate::worker_log::log(&format!("partner results {}: {error}", path.display()));
            Vec::new()
        }
    }
}
