//! The Project Sync part of `se hook` (plan 2026-12-08 C4 „Stellen
//! Host-Hooks“, „Fehlerverhalten“, C6):
//!
//! - `pre_tool_use`: refuses a host write tool (Claude Code `Write`, `Edit`,
//!   `MultiEdit`, `NotebookEdit`; Codex `apply_patch`) whose target the write
//!   rules of a project refuse, and notes the sessions that take part in a
//!   work order: (a) the se tool `project` with `action` `start`, `submit`,
//!   `resolve` or `wait` (`wait` frees the next stop once), (b) a host write
//!   tool into a work folder while the order is active, and for Codex, which
//!   sends no tool call ID, an se write tool with an absolute or `project://`
//!   target in a work folder.
//! - `post_tool_use`: after a host write tool into a work folder without an
//!   order, a block whose reason starts with „Änderung ausgeführt.“ and
//!   carries the interruption hint; after an se write tool of Claude Code the
//!   note the MCP server left under its `tool_use_id` (`project::calls`)
//!   makes the session take part (C6 (c)).
//! - `stop` (`hook_project_stop.rs`): holds the sessions taking part.
//!
//! The part never fails: every error and every panic gives no decision with
//! a message on stderr, because the Claude Code handler refuses the tool call
//! on any hook failure (`onFailure: "block"`) and the part runs for every
//! tool call of every session. Without a registered project it reads only
//! `<AD>/projects/`. The store lock is awaited at most 5 s.
#[path = "hook_project_stop.rs"]
mod stop;
#[cfg(test)]
#[path = "hook_project_tests.rs"]
mod tests;

use super::hook_policy::{self, HookHost, SE_PROJECT_TOOL};
use crate::project::{self, Change, ProjectRecord, ProjectStore, WorkFile, WorkState};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Longest wait for the store lock (C4: 5 s); after it no decision.
const LOCK_WAIT: Duration = Duration::from_secs(5);
/// `project` actions that make a session take part (C6 (a)).
const PROJECT_ACTIONS: [&str; 4] = ["start", "submit", "resolve", "wait"];
/// Header lines of an `apply_patch` patch that name a file it changes.
const PATCH_HEADERS: [&str; 4] = [
    "*** Add File:",
    "*** Update File:",
    "*** Delete File:",
    "*** Move to:",
];

/// `PreToolUse`: the refusal of a host write tool, or `None`.
pub(super) fn pre_tool_use(host: HookHost, input: &Value) -> Option<String> {
    guarded("PreToolUse", || {
        pre_tool_use_in(&ProjectStore::open_default(), host, input)
    })
}

/// `PostToolUse`: the block reason after a host write tool, or `None`.
pub(super) fn post_tool_use(host: HookHost, input: &Value) -> Option<String> {
    guarded("PostToolUse", || {
        post_tool_use_in(&ProjectStore::open_default(), host, input)
    })
}

/// `Stop`: the block reason, or `None` when the session may stop (both
/// hosts decide the same way; only the output differs).
pub(super) fn stop(input: &Value) -> Option<String> {
    guarded("Stop", || {
        stop::stop_in(&ProjectStore::open_default(), input)
    })
}

/// The block both hosts read after a tool call and at a stop.
pub(super) fn block_output(reason: &str) -> Value {
    json!({"decision": "block", "reason": reason})
}

/// What a host reads when a session may stop: Claude Code nothing, Codex
/// `{}` (it expects JSON at exit 0 of a `Stop` hook).
pub(super) fn stop_allowed_output(host: HookHost) -> Option<Value> {
    match host {
        HookHost::Claude => None,
        HookHost::Codex => Some(json!({})),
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

/// [`pre_tool_use`] against `store`.
fn pre_tool_use_in(
    store: &ProjectStore,
    host: HookHost,
    input: &Value,
) -> Result<Option<String>, String> {
    if input["hook_event_name"].as_str() != Some("PreToolUse") {
        return Ok(None);
    }
    let Some(tool) = input["tool_name"].as_str() else {
        return Ok(None);
    };
    let tool_input = &input["tool_input"];
    if let Some(name) = hook_policy::se_tool(host, tool, input) {
        if name == SE_PROJECT_TOOL {
            note_action(store, host, input, tool_input)?;
        } else if host == HookHost::Codex && hook_policy::is_se_write(name) {
            note_se_write(store, host, input, name, tool_input)?;
        }
        return Ok(None);
    }
    if !hook_policy::is_host_write(host, tool) || no_projects(store)? {
        return Ok(None);
    }
    let mut refusal = None;
    let mut failure = None;
    let mut taking_part = Vec::new();
    for (record, relative) in host_places(store, input, tool) {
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
    if let Some(session) = session_id(input) {
        for id in unique(taking_part) {
            if let Err(error) = mark(store, &id, session, host, Mark::Write) {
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

/// [`post_tool_use`] against `store`.
fn post_tool_use_in(
    store: &ProjectStore,
    host: HookHost,
    input: &Value,
) -> Result<Option<String>, String> {
    let Some(tool) = input["tool_name"].as_str() else {
        return Ok(None);
    };
    if let Some(name) = hook_policy::se_tool(host, tool, input) {
        if host == HookHost::Claude && hook_policy::is_se_write(name) {
            take_note(store, host, input)?;
        }
        return Ok(None);
    }
    if !hook_policy::is_host_write(host, tool) || no_projects(store)? {
        return Ok(None);
    }
    // Claude Code runs a managed PostToolUse hook also after some failed
    // calls; their `tool_response` is the error text (CC-hooks
    // „PostToolUse input“). Codex sends no PostToolUse for a failed tool.
    if host == HookHost::Claude && input["tool_response"].is_string() {
        return Ok(None);
    }
    let mut hints: Vec<String> = Vec::new();
    for (record, relative) in host_places(store, input, tool) {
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

/// C6 (a): the se tool `project` with a taking-part action for `project`.
fn note_action(
    store: &ProjectStore,
    host: HookHost,
    input: &Value,
    tool_input: &Value,
) -> Result<(), String> {
    let Some(action) = tool_input["action"].as_str() else {
        return Ok(());
    };
    // The tool trims the name the same way (Tor 2 R3-N-07).
    let name = tool_input["project"].as_str().map(str::trim);
    let (Some(session), Some(name)) = (session_id(input), name) else {
        return Ok(());
    };
    if !PROJECT_ACTIONS.contains(&action) || no_projects(store)? {
        return Ok(());
    }
    // An unknown project is the tool's own answer to give.
    let Ok(record) = store.find(name) else {
        return Ok(());
    };
    let how = match action {
        "wait" => Mark::Wait,
        "start" => Mark::Start,
        _ => Mark::Action,
    };
    mark(store, &record.id, session, host, how)
}

/// C6 (c) without a tool call ID (Codex): an se write tool whose absolute or
/// `project://` target lies in a work folder of an active order; relative
/// targets do not count.
fn note_se_write(
    store: &ProjectStore,
    host: HookHost,
    input: &Value,
    name: &str,
    tool_input: &Value,
) -> Result<(), String> {
    let Some(session) = session_id(input) else {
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
        mark(store, &id, session, host, Mark::Write)?;
    }
    Ok(())
}

/// C6 (c) with the tool call ID (Claude Code): takes the MCP server's note.
fn take_note(store: &ProjectStore, host: HookHost, input: &Value) -> Result<(), String> {
    let (Some(call), Some(session)) = (input["tool_use_id"].as_str(), session_id(input)) else {
        return Ok(());
    };
    let Some(project_id) = project::calls::take_call(store, call) else {
        return Ok(());
    };
    if !project::is_project_id(&project_id) {
        return Err(format!("Notiz `{call}` nennt keine Projekt-ID"));
    }
    store.read_record(&project_id)?;
    mark(store, &project_id, session, host, Mark::Noted)
}

/// How a session takes part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    /// A write into a work folder; counts only while the order is active.
    Write,
    /// A write the MCP server noted (it checked the state itself).
    Noted,
    /// A project action: the stop counter starts again.
    Action,
    /// `project start`: an action whose order the start binds.
    Start,
    /// `project wait`: also the next stop is free once.
    Wait,
}

/// Notes `session` of `host` in the work file of `project_id` (C6).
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
        // The mark belongs to the order the state concerns; a start before
        // an order runs is bound by the start (Tor 2 R3-B-01).
        let order = match how {
            Mark::Start => work.state.order_seq().unwrap_or(project::STARTING_ORDER),
            _ => work.order_key().unwrap_or(0),
        };
        let entry = work.session_mut(session, host_name(host), project::now_ms());
        entry.order = order;
        if matches!(how, Mark::Action | Mark::Start | Mark::Wait) {
            entry.stop_blocks = 0;
        }
        if how == Mark::Wait {
            entry.free_next_stop = true;
        }
    })
}

/// Changes the work file of `project_id` under the store lock (at most
/// [`LOCK_WAIT`]); writes only when `change` changed it.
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

fn session_id(input: &Value) -> Option<&str> {
    input["session_id"].as_str().filter(|id| !id.is_empty())
}

fn host_name(host: HookHost) -> &'static str {
    match host {
        HookHost::Claude => "claude",
        HookHost::Codex => "codex",
    }
}

fn unique(mut ids: Vec<String>) -> Vec<String> {
    ids.sort();
    ids.dedup();
    ids
}

/// Whether `relative` lies in a work folder of `record` (Windows compares
/// names without letter case, as the project's platform adapter does).
fn in_work_folder(record: &ProjectRecord, relative: &str) -> bool {
    project::path_facts(
        relative,
        record.work_folders(),
        Change::Entry,
        cfg!(windows),
    )
    .work_folder
    .is_some()
}

/// The projects and project paths of the files a host write tool changes;
/// relative paths are taken from the input's `cwd` (else this process's).
fn host_places(store: &ProjectStore, input: &Value, tool: &str) -> Vec<(ProjectRecord, String)> {
    let tool_input = &input["tool_input"];
    let field = |key: &str| text(tool_input, key).map(str::to_owned);
    let targets: Vec<String> = match tool {
        "Write" | "Edit" | "MultiEdit" => field("file_path").into_iter().collect(),
        "NotebookEdit" => field("notebook_path").into_iter().collect(),
        "apply_patch" => patch_paths(tool_input),
        _ => Vec::new(),
    };
    let cwd = input["cwd"]
        .as_str()
        .filter(|cwd| !cwd.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::current_dir().ok());
    let mut places = Vec::new();
    for target in targets {
        let path = Path::new(&target);
        let path = if path.is_absolute() {
            path.to_path_buf()
        } else if let Some(cwd) = &cwd {
            cwd.join(path)
        } else {
            continue;
        };
        places.extend(store.containing_all(&path));
    }
    places
}

/// The targets an se write tool names: `target` (`write`, `edit`, `mkdir`,
/// `remove`, `replace`), `destination` (`copy`), `source` and `destination`
/// (`move`), the patch's files below `target` (`apply_patch`).
fn se_targets(name: &str, tool_input: &Value) -> Vec<String> {
    let field = |key: &str| text(tool_input, key).map(str::to_owned);
    match name {
        "copy" => field("destination").into_iter().collect(),
        "move" => [field("source"), field("destination")]
            .into_iter()
            .flatten()
            .collect(),
        "apply_patch" => {
            let base = text(tool_input, "target");
            patch_paths(tool_input)
                .into_iter()
                .map(|path| match base {
                    Some(base) if !own_spelling(&path) => {
                        format!("{}/{path}", base.trim_end_matches(['/', '\\']))
                    }
                    _ => path,
                })
                .collect()
        }
        _ => field("target").into_iter().collect(),
    }
}

/// The project places of an se target: a `project://` locator of a
/// registered project, or an absolute local path; nothing else.
fn se_places(store: &ProjectStore, target: &str) -> Vec<(ProjectRecord, String)> {
    if project::is_project_locator(target) {
        let Ok(locator) = project::parse_locator(target) else {
            return Vec::new();
        };
        let (Ok(record), Some(relative)) = (
            store.find(&locator.project),
            project::normalize(&locator.path),
        ) else {
            return Vec::new();
        };
        return vec![(record, relative)];
    }
    let path = Path::new(target);
    if path.is_absolute() {
        store.containing_all(path)
    } else {
        Vec::new()
    }
}

/// A patch path with its own target spelling (absolute, a drive, a saved
/// connection, a Share peer or a URL such as `project://…`), as the se
/// `apply_patch` reads it.
fn own_spelling(path: &str) -> bool {
    path.starts_with('/') || path.starts_with('\\') || path.contains(':')
}

fn text<'v>(value: &'v Value, key: &str) -> Option<&'v str> {
    value[key].as_str().filter(|text| !text.trim().is_empty())
}

/// The files an `apply_patch` patch names (`command`, `input` or `patch`, a
/// text or a list of texts).
fn patch_paths(tool_input: &Value) -> Vec<String> {
    let patch = match ["command", "input", "patch"]
        .iter()
        .find_map(|field| tool_input.get(*field))
    {
        Some(Value::String(patch)) => patch.clone(),
        Some(Value::Array(parts)) => parts
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join("\n"),
        _ => return Vec::new(),
    };
    patch
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            PATCH_HEADERS
                .iter()
                .find_map(|header| line.strip_prefix(header))
                .map(str::trim)
                .filter(|path| !path.is_empty())
                .map(str::to_owned)
        })
        .collect()
}
