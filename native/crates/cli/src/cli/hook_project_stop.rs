//! The `Stop` hook of Project Sync (plan 2026-12-08 C6; AGY contract
//! `docs/refs/agy-hooks-contract-2026-12-14.md`): holds sessions taking part in
//! an active work order, with replay deduplication, `MAX_STOP_BLOCKS` limit,
//! and AGY terminal-reason / `continuationActive` safety guards evaluated
//! BEFORE replay or mark consumption.
use super::super::hook_policy::{HookCall, HookHost};
use super::{session_key, LOCK_WAIT};
use crate::project::{self, ProjectStore, WorkFile, WorkState};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

/// Blocks in a row after which a session may stop once (C6 „Endlosschutz“).
pub(super) const MAX_STOP_BLOCKS: u32 = 8;
const STOPS_DIR: &str = "stops";
const REPLAY_MS: i64 = 30_000;
const RECORD_MAX_MS: u64 = 60 * 60 * 1000;

/// AGY `terminationReason` values that must NEVER be forced to continue.
const AGY_TERMINAL_REASONS: [&str; 8] = [
    "USER_CANCELED",
    "ERROR",
    "MAX_INVOCATIONS",
    "MAX_FORCED_INVOCATIONS",
    "MAX_TOKEN_BUDGET_EXCEEDED",
    "TERMINAL_STEP_TYPE",
    "TERMINAL_CUSTOM_HOOK",
    "INJECTED_RESPONSE",
];

#[derive(Clone, Debug, PartialEq, Eq)]
enum StopAnswer {
    Free,
    Released,
    Block(String),
}

/// Compatibility wrapper for existing tests (Claude/Codex payload).
#[cfg(test)]
pub(super) fn stop_in(
    store: &ProjectStore,
    input: &serde_json::Value,
) -> Result<Option<String>, String> {
    stop_in_call(store, &HookCall::parse(HookHost::Claude, input))
}

/// The block reason of the stop in `call`, or `None`.
pub(in crate::cli::hook) fn stop_in_call(
    store: &ProjectStore,
    call: &HookCall<'_>,
) -> Result<Option<String>, String> {
    // AGY safety check BEFORE replay or mark consumption (plan §2.7 / R2-H):
    // terminal reasons or already-active continuation must pass untouched.
    if call.host == HookHost::Agy {
        if call.continuation_active
            || call
                .termination_reason
                .is_some_and(|r| AGY_TERMINAL_REASONS.contains(&r))
        {
            return Ok(None);
        }
    }
    let Some(session) = session_key(call) else {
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
    let key = event_key(call);
    if let Some(answer) = replay(store, &session, &key) {
        return Ok(answer);
    }
    let now = project::now_ms();
    let mut reasons = Vec::new();
    for record in &taking_part {
        match decide_locked(store, &record.id, &record.name, &session, now) {
            Ok(StopAnswer::Block(reason)) => reasons.push(reason),
            Ok(StopAnswer::Released) => eprintln!(
                "Smart Explorer Project Sync: {}: {MAX_STOP_BLOCKS} Blockaden ohne Projektaktion – diese Sitzung stoppt einmal.",
                record.name
            ),
            Ok(StopAnswer::Free) => {}
            Err(error) => eprintln!(
                "Smart Explorer Project Sync (Stop): {}: {error}",
                record.name
            ),
        }
    }
    let answer = (!reasons.is_empty()).then(|| reasons.join("\n\n"));
    remember(store, &session, &key, answer.as_deref(), now);
    Ok(answer)
}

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

fn prune(work: &mut WorkFile, session: &str, now_ms: i64) {
    let key = work.order_key();
    work.sessions.retain(|mark| {
        mark.session_id == session
            || (mark.order > 0 && key == Some(mark.order))
            || mark.is_open(now_ms)
    });
}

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

#[derive(Debug, Serialize, Deserialize)]
struct StopRecord {
    key: String,
    at_ms: i64,
    answer: Option<String>,
    #[serde(default)]
    replayed: bool,
}

fn event_key(call: &HookCall<'_>) -> String {
    let mut hasher = Sha256::new();
    hasher.update(call.raw.to_string().as_bytes());
    let length = call
        .transcript_path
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
