//! The Project Sync part of `se hook` (plan 2026-12-08 C4, C6; extended for
//! AGY in plan 2026-12-14):
//!
//! - `pre_tool_use_call`: refuses a host write tool whose target the write
//!   rules of a project refuse, and notes the sessions that take part in a
//!   work order (Claude Code, Codex, AGY).
//! - `post_tool_use_call`: after a host write tool into a work folder without
//!   an order, a block whose reason starts with „Änderung ausgeführt.“ (for
//!   Claude/Codex; AGY respects `error` and always returns `{}`); after an se
//!   write tool of Claude Code the note under `tool_use_id` marks the session.
//! - `stop_call` (`hook_project_stop.rs`): holds the sessions taking part
//!   (for AGY checks `terminationReason` + `continuationActive` before replay
//!   or mark consumption, using provider-isolated session key `agy:<id>`).
#[path = "hook_project_places.rs"]
pub(super) mod places;
#[path = "hook_project_stop.rs"]
pub(super) mod stop;
#[cfg(test)]
#[path = "hook_project_tests.rs"]
mod tests;

use super::hook_policy::{self, EventKind, HookCall, HookHost, SE_PROJECT_TOOL};
use crate::project::{self, Change, ProjectStore, WorkFile, WorkState};
use places::{host_places, in_work_folder, se_places, se_targets};
use serde_json::{json, Value};
use std::time::Duration;

/// Longest wait for the store lock (C4: 5 s); after it no decision.
const LOCK_WAIT: Duration = Duration::from_secs(5);
/// `project` actions that make a session take part (C6 (a)).
const PROJECT_ACTIONS: [&str; 4] = ["start", "submit", "resolve", "wait"];

/// `PreToolUse` on normalized [`HookCall`].
pub(super) fn pre_tool_use_call(call: &HookCall<'_>) -> Option<String> {
    guarded("PreToolUse", || {
        pre_tool_use_in_call(&ProjectStore::open_default(), call)
    })
}

/// `PostToolUse` on normalized [`HookCall`].
pub(super) fn post_tool_use_call(call: &HookCall<'_>) -> Option<String> {
    guarded("PostToolUse", || {
        post_tool_use_in_call(&ProjectStore::open_default(), call)
    })
}

/// `Stop` on normalized [`HookCall`].
pub(super) fn stop_call(call: &HookCall<'_>) -> Option<String> {
    guarded("Stop", || {
        stop::stop_in_call(&ProjectStore::open_default(), call)
    })
}

/// Compatibility wrapper for existing tests.
#[cfg(test)]
pub(super) fn pre_tool_use_in(
    store: &ProjectStore,
    host: HookHost,
    input: &Value,
) -> Result<Option<String>, String> {
    pre_tool_use_in_call(store, &HookCall::parse(host, input))
}

/// Compatibility wrapper for existing tests.
#[cfg(test)]
pub(super) fn post_tool_use_in(
    store: &ProjectStore,
    host: HookHost,
    input: &Value,
) -> Result<Option<String>, String> {
    post_tool_use_in_call(store, &HookCall::parse(host, input))
}

/// The block Claude Code and Codex read after a tool call and at a stop.
pub(super) fn block_output(reason: &str) -> Value {
    json!({"decision": "block", "reason": reason})
}

/// What a host reads when a session may stop: Claude Code nothing, Codex `{}`.
pub(super) fn stop_allowed_output(host: HookHost) -> Option<Value> {
    match host {
        HookHost::Claude => None,
        HookHost::Codex => Some(json!({})),
        HookHost::Agy => Some(json!({"decision": "allow"})),
    }
}

/// Runs one project part: an error or a panic gives no decision, reported
/// on stderr (C4 „Fehlerverhalten“).
fn guarded<T>(part: &str, run: impl FnOnce() -> Result<Option<T>, String>) -> Option<T> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)) {
        Ok(Ok(answer)) => answer,
        Ok(Err(error)) => {
            eprintln!("Smart Explorer Project Sync ({part}): {error} – keine Entscheidung.");
            None
        }
        Err(_) => {
            eprintln!(
                "Smart Explorer Project Sync ({part}): interner Fehler – keine Entscheidung."
            );
            None
        }
    }
}

pub(super) fn pre_tool_use_in_call(
    store: &ProjectStore,
    call: &HookCall<'_>,
) -> Result<Option<String>, String> {
    if call.event != EventKind::PreToolUse {
        return Ok(None);
    }
    let Some(tool) = call.tool else {
        return Ok(None);
    };
    if let Some(se) = hook_policy::se_call(call) {
        if se.name == SE_PROJECT_TOOL {
            note_action(store, call, se.args)?;
        } else if matches!(call.host, HookHost::Codex | HookHost::Agy)
            && hook_policy::is_se_write(se.name)
        {
            note_se_write(store, call, se.name, se.args)?;
        }
        return Ok(None);
    }
    if !hook_policy::is_host_write(call.host, tool) || no_projects(store)? {
        return Ok(None);
    }
    let mut refusal = None;
    let mut failure = None;
    let mut taking_part = Vec::new();
    for (record, relative) in host_places(store, call, tool) {
        match project::write_check_with(store, &record, &relative, Change::Entry) {
            Ok(decision) if !decision.allowed => {
                refusal.get_or_insert(decision.hint.unwrap_or_else(|| {
                    format!(
                        "Project Sync: Schreiben in Projekt `{}` abgelehnt.",
                        record.name
                    )
                }));
            }
            Ok(_) => {}
            Err(error) => {
                failure.get_or_insert(format!("{}: {error}", record.name));
            }
        }
        if in_work_folder(&record, &relative) {
            taking_part.push(record.id);
        }
    }
    if let Some(session) = session_key(call) {
        for id in unique(taking_part) {
            if let Err(error) = mark(store, &id, &session, call.host, Mark::Write) {
                eprintln!("Smart Explorer Project Sync (PreToolUse): {error}");
            }
        }
    }
    match (refusal, failure) {
        (Some(reason), _) => Ok(Some(reason)),
        (None, Some(error)) => Err(error),
        (None, None) => Ok(None),
    }
}

pub(super) fn post_tool_use_in_call(
    store: &ProjectStore,
    call: &HookCall<'_>,
) -> Result<Option<String>, String> {
    let Some(tool) = call.tool else {
        return Ok(None);
    };
    // AGY failed tool call carries non-empty `error` -> no mark, no hint.
    if call.host == HookHost::Agy && call.error.is_some() {
        return Ok(None);
    }
    if let Some(se) = hook_policy::se_call(call) {
        if call.host == HookHost::Claude && hook_policy::is_se_write(se.name) {
            take_note(store, call)?;
        }
        return Ok(None);
    }
    if !hook_policy::is_host_write(call.host, tool) || no_projects(store)? {
        return Ok(None);
    }
    if call.host == HookHost::Claude && call.raw["tool_response"].is_string() {
        return Ok(None);
    }
    // AGY `PostToolUse` has no block output schema (`{}` only).
    if call.host == HookHost::Agy {
        return Ok(None);
    }
    let mut hints: Vec<String> = Vec::new();
    for (record, relative) in host_places(store, call, tool) {
        let work = store.work_file(&record.id)?;
        if !matches!(work.state, WorkState::Idle | WorkState::Submitted { .. }) {
            continue;
        }
        let decision = project::write_check_with(store, &record, &relative, Change::Entry)?;
        if let (true, Some(hint)) = (decision.allowed, decision.hint) {
            if !hints.contains(&hint) {
                hints.push(hint);
            }
        }
    }
    Ok((!hints.is_empty()).then(|| format!("Änderung ausgeführt. {}", hints.join(" "))))
}

fn note_action(
    store: &ProjectStore,
    call: &HookCall<'_>,
    tool_input: &Value,
) -> Result<(), String> {
    let Some(action) = tool_input["action"].as_str() else {
        return Ok(());
    };
    let name = tool_input["project"].as_str().map(str::trim);
    let (Some(session), Some(name)) = (session_key(call), name) else {
        return Ok(());
    };
    if !PROJECT_ACTIONS.contains(&action) || no_projects(store)? {
        return Ok(());
    }
    let Ok(record) = store.find(name) else {
        return Ok(());
    };
    let how = match action {
        "wait" => Mark::Wait,
        "start" => Mark::Start,
        "submit" => Mark::Submit,
        _ => Mark::Action,
    };
    mark(store, &record.id, &session, call.host, how)
}

fn note_se_write(
    store: &ProjectStore,
    call: &HookCall<'_>,
    name: &str,
    tool_input: &Value,
) -> Result<(), String> {
    let Some(session) = session_key(call) else {
        return Ok(());
    };
    if no_projects(store)? {
        return Ok(());
    }
    let mut taking_part = Vec::new();
    for target in se_targets(name, tool_input) {
        for (record, relative) in se_places(store, &target) {
            if in_work_folder(&record, &relative) {
                taking_part.push(record.id);
            }
        }
    }
    for id in unique(taking_part) {
        mark(store, &id, &session, call.host, Mark::Write)?;
    }
    Ok(())
}

fn take_note(store: &ProjectStore, call: &HookCall<'_>) -> Result<(), String> {
    let (Some(call_id), Some(session)) = (call.tool_use_id, session_key(call)) else {
        return Ok(());
    };
    let Some(project_id) = project::calls::take_call(store, call_id) else {
        return Ok(());
    };
    if !project::is_project_id(&project_id) {
        return Err(format!("Notiz `{call_id}` nennt keine Projekt-ID"));
    }
    store.read_record(&project_id)?;
    mark(store, &project_id, &session, call.host, Mark::Noted)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    Write,
    Noted,
    Action,
    Start,
    Submit,
    Wait,
}

fn mark(
    store: &ProjectStore,
    project_id: &str,
    session: &str,
    host: HookHost,
    how: Mark,
) -> Result<(), String> {
    update_locked(store, project_id, |work| {
        if how == Mark::Write && !work.state.is_active() {
            return;
        }
        let order = match how {
            Mark::Start => work.state.order_seq().unwrap_or(project::STARTING_ORDER),
            Mark::Submit => work.order_key().unwrap_or(project::SUBMITTING_ORDER),
            _ => work.order_key().unwrap_or(0),
        };
        let entry = work.session_mut(session, host_name(host), project::now_ms());
        entry.order = order;
        if matches!(how, Mark::Action | Mark::Start | Mark::Submit | Mark::Wait) {
            entry.stop_blocks = 0;
        }
        if how == Mark::Wait {
            entry.free_next_stop = true;
        }
    })
}

fn update_locked(
    store: &ProjectStore,
    project_id: &str,
    change: impl FnOnce(&mut WorkFile),
) -> Result<(), String> {
    let _guard = store.lock_within(Some(LOCK_WAIT))?;
    let mut work = store.work_file(project_id)?;
    let before = work.clone();
    change(&mut work);
    if work != before {
        store.set_work_file_locked(project_id, &work)?;
    }
    Ok(())
}

fn no_projects(store: &ProjectStore) -> Result<bool, String> {
    let load = store
        .load()
        .map_err(|error| format!("Projektliste: {error}"))?;
    Ok(load.projects.is_empty())
}

/// Provider-isolated session key: AGY gets `agy:<conversationId>` so AGY
/// conversation IDs can never collide with Claude/Codex session IDs.
pub(super) fn session_key(call: &HookCall<'_>) -> Option<String> {
    let id = call.session_id?;
    match call.host {
        HookHost::Agy => Some(format!("agy:{id}")),
        HookHost::Claude | HookHost::Codex => Some(id.to_owned()),
    }
}

fn host_name(host: HookHost) -> &'static str {
    match host {
        HookHost::Claude => "claude",
        HookHost::Codex => "codex",
        HookHost::Agy => "agy",
    }
}

fn unique(mut ids: Vec<String>) -> Vec<String> {
    ids.sort();
    ids.dedup();
    ids
}
