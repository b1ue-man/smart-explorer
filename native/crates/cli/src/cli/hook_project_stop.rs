//! The `Stop` hook of Project Sync (plan 2026-12-08 C6): a session noted as
//! taking part in the work order of a project whose state holds sessions
//! (`Active`, `Submitting`, `Conflicts` without `waiting_for_hub`) is kept
//! working with a reason; `Submitted`, `Idle` and a resolve waiting for the
//! hub let it stop. After `project wait` the next stop passes once; after
//! [`MAX_STOP_BLOCKS`] blocks in a row without a project action one stop
//! passes (Codex has no limit of its own). A mark belongs to one order
//! (`SessionMark::order`, Tor 2 R3-B-01): only a mark of the order the state
//! concerns holds; a stop drops the session's own mark when it belongs to
//! no such order and every other mark of an earlier order, so the next
//! order holds only the sessions that take part in it.
//!
//! Claude Code runs a plugin's hook and the same hook of the managed
//! settings separately (CC-hooks „Hook handler fields“: „A plugin's or
//! skill's copy of the same handler stays separate“). That Codex likewise
//! runs the hooks of `config.toml` and of `requirements.toml` side by side
//! is an assumption (reference `project-sync-vorbilder-2026-12-08.md`
//! section 8: proven only between requirement layers). Every copy gets the
//! same input. The answer of one stop event is therefore kept under the
//! session (`<AD>/projects/stops/`) and given once more to a copy, so a copy
//! neither counts a second block nor uses up a free stop; if only one copy
//! runs, nothing is replayed.
use super::{session_id, LOCK_WAIT};
use crate::project::{self, ProjectStore, WorkFile, WorkState};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

/// Blocks in a row after which a session may stop once (C6 „Endlosschutz“).
pub(super) const MAX_STOP_BLOCKS: u32 = 8;
const STOPS_DIR: &str = "stops";
/// The copy of a stop event arrives within this time of the first.
const REPLAY_MS: i64 = 30_000;
/// Answers older than this are removed.
const RECORD_MAX_MS: u64 = 60 * 60 * 1000;

/// What one project answers to one stop.
#[derive(Clone, Debug, PartialEq, Eq)]
enum StopAnswer {
    /// The session may stop.
    Free,
    /// The session may stop once after [`MAX_STOP_BLOCKS`] blocks.
    Released,
    /// The session keeps working, with this reason.
    Block(String),
}

/// The block reason of the stop in `input`, or `None`.
pub(super) fn stop_in(store: &ProjectStore, input: &Value) -> Result<Option<String>, String> {
    let Some(session) = session_id(input) else {
        return Ok(None);
    };
    let load = store
        .load()
        .map_err(|error| format!("Projektliste: {error}"))?;
    let mut taking_part = Vec::new();
    for record in load.projects {
        match store.work_file(&record.id) {
            Ok(work) if work.sessions.iter().any(|mark| mark.session_id == session) => {
                taking_part.push(record);
            }
            Ok(_) => {}
            // An unreadable state holds nobody (C6: „Fehler im Hook → Stop erlaubt“).
            Err(error) => eprintln!(
                "Smart Explorer Project Sync (Stop): {}: {error}",
                record.name
            ),
        }
    }
    if taking_part.is_empty() {
        return Ok(None);
    }
    let _guard = store.lock_within(Some(LOCK_WAIT))?;
    let key = event_key(input);
    if let Some(answer) = replay(store, session, &key) {
        return Ok(answer);
    }
    let now = project::now_ms();
    let mut reasons = Vec::new();
    for record in &taking_part {
        match decide_locked(store, &record.id, &record.name, session, now) {
            Ok(StopAnswer::Block(reason)) => reasons.push(reason),
            Ok(StopAnswer::Released) => eprintln!(
                "Smart Explorer Project Sync: {}: {MAX_STOP_BLOCKS} Blockaden ohne Projektaktion – diese Sitzung stoppt einmal.",
                record.name
            ),
            Ok(StopAnswer::Free) => {}
            Err(error) => eprintln!("Smart Explorer Project Sync (Stop): {}: {error}", record.name),
        }
    }
    let answer = (!reasons.is_empty()).then(|| reasons.join("\n\n"));
    remember(store, session, &key, answer.as_deref(), now);
    Ok(answer)
}

/// [`stop_decision`] on the stored work file (the caller holds the lock).
fn decide_locked(
    store: &ProjectStore,
    id: &str,
    name: &str,
    session: &str,
    now_ms: i64,
) -> Result<StopAnswer, String> {
    let mut work = store.work_file(id)?;
    let before = work.clone();
    let answer = stop_decision(&mut work, session, name, now_ms);
    if work != before {
        store.set_work_file_locked(id, &work)?;
    }
    Ok(answer)
}

/// The stop of `session` for one project with `work` (changed in place).
fn stop_decision(work: &mut WorkFile, session: &str, project: &str, now_ms: i64) -> StopAnswer {
    prune(work, session, now_ms);
    let Some(index) = work
        .sessions
        .iter()
        .position(|mark| mark.session_id == session)
    else {
        return StopAnswer::Free;
    };
    if !work.holds(&work.sessions[index]) {
        // Kept only while its order may hold it again (a submitted order's
        // conflicts, a resolve waiting for the hub).
        let mark = &work.sessions[index];
        if mark.order <= 0 || work.order_key() != Some(mark.order) {
            work.sessions.remove(index);
        }
        return StopAnswer::Free;
    }
    let reason = stop_reason(project, &work.state);
    let mark = &mut work.sessions[index];
    mark.last_ms = now_ms;
    if mark.free_next_stop {
        mark.free_next_stop = false;
        return StopAnswer::Free;
    }
    if mark.stop_blocks >= MAX_STOP_BLOCKS {
        mark.stop_blocks = 0;
        mark.released_ms = now_ms;
        return StopAnswer::Released;
    }
    mark.stop_blocks += 1;
    StopAnswer::Block(reason)
}

/// Drops the marks of other sessions that belong to no order the state
/// concerns; the open mark of a start or submit stays for the engine's
/// `STARTING_MAX_MS` (`SessionMark::is_open`, the limit its start or submit
/// binds within; Tor 2 R32-N-02). A session that writes again is noted
/// again.
fn prune(work: &mut WorkFile, session: &str, now_ms: i64) {
    let key = work.order_key();
    work.sessions.retain(|mark| {
        mark.session_id == session
            || (mark.order > 0 && key == Some(mark.order))
            || mark.is_open(now_ms)
    });
}

/// The reason a held session reads (C6; `Submitting` and `Conflicts` name
/// their own next step).
fn stop_reason(project: &str, state: &WorkState) -> String {
    let tail = "braucht ihr den Nutzer: `project wait`. Nur die Sitzung, die den Auftrag gestartet hat oder an ihm schreibt, gibt ab.";
    match state {
        WorkState::Active { goal, .. } => format!(
            "{project}: Arbeitsauftrag „{goal}“ ist aktiv und diese Sitzung arbeitet daran – erst `project submit` (offene Konflikte mit `project resolve` lösen); {tail}"
        ),
        WorkState::Submitting { .. } => format!(
            "{project}: Die Abgabe des Arbeitsauftrags läuft und diese Sitzung arbeitet daran – Ergebnis mit `project status` abwarten (offene Konflikte mit `project resolve` lösen); {tail}"
        ),
        _ => format!(
            "{project}: Offene Konflikte aus dem Arbeitsauftrag, an dem diese Sitzung arbeitet – mit `project resolve` lösen; {tail}"
        ),
    }
}

/// The answer kept for the copy of one stop event.
#[derive(Debug, Serialize, Deserialize)]
struct StopRecord {
    key: String,
    at_ms: i64,
    answer: Option<String>,
    #[serde(default)]
    replayed: bool,
}

/// Identity of one stop event: its input and the length of its transcript
/// (a later stop of the same session has a longer one).
fn event_key(input: &Value) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.to_string().as_bytes());
    let length = input["transcript_path"]
        .as_str()
        .and_then(|path| std::fs::metadata(path).ok())
        .map_or(0, |meta| meta.len());
    hasher.update(length.to_le_bytes());
    format!("{:x}", hasher.finalize())
}

fn record_path(store: &ProjectStore, session: &str) -> PathBuf {
    let name: String = format!("{:x}", Sha256::digest(session.as_bytes()))
        .chars()
        .take(32)
        .collect();
    store.dir().join(STOPS_DIR).join(format!("{name}.json"))
}

/// The answer of the same stop event, once, while it is fresh.
fn replay(store: &ProjectStore, session: &str, key: &str) -> Option<Option<String>> {
    let path = record_path(store, session);
    let bytes = std::fs::read(&path).ok()?;
    let mut record: StopRecord = serde_json::from_slice(&bytes).ok()?;
    let age = project::now_ms().saturating_sub(record.at_ms);
    if record.key != key || record.replayed || !(0..REPLAY_MS).contains(&age) {
        return None;
    }
    record.replayed = true;
    if let Err(error) = write_record(&path, &record) {
        eprintln!("Smart Explorer Project Sync (Stop): {error}");
    }
    Some(record.answer)
}

fn remember(store: &ProjectStore, session: &str, key: &str, answer: Option<&str>, now: i64) {
    let path = record_path(store, session);
    let record = StopRecord {
        key: key.to_owned(),
        at_ms: now,
        answer: answer.map(str::to_owned),
        replayed: false,
    };
    if let Err(error) = write_record(&path, &record) {
        eprintln!("Smart Explorer Project Sync (Stop): {error}");
    }
    sweep(&store.dir().join(STOPS_DIR));
}

fn write_record(path: &Path, record: &StopRecord) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let bytes = serde_json::to_vec(record).map_err(std::io::Error::other)?;
    let stage = path.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&stage, bytes)?;
    std::fs::rename(&stage, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&stage);
    })
}

/// Removes answers older than an hour.
fn sweep(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let old = entry
            .metadata()
            .and_then(|meta| meta.modified())
            .ok()
            .and_then(|modified| modified.elapsed().ok())
            .is_some_and(|age| age.as_millis() > u128::from(RECORD_MAX_MS));
        if old {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}
