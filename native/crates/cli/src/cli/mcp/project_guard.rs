//! Project Sync at the MCP write tools (plan
//! docs/plaene/2026-12-08-project-sync C4 „Schreibregeln“ and „Stellen
//! MCP“, U5, C6 (c)). Every local target a tool writes is checked with the
//! project's write rules (`project::write_check_local`) before the tool
//! changes anything: [`Change::Entry`] for writing or creating it and for
//! the destination of a copy, [`Change::Tree`] for removing it, the source
//! of a move and replacing below a folder. A refusal fails the call with
//! its text; an allowed write with a hint runs, and the hint goes before
//! its answer. Outside every project nothing changes. A project list that
//! exists but cannot be read, or holds an entry that cannot be read,
//! refuses every local write with its cause (review finding R3-N-09).
//!
//! - A `project://` target is checked by its view (`ProjectViewBackend`)
//!   when it writes, not here a second time. Only without a running order,
//!   where the rules merely read state, its path in this device's folder
//!   (`local_path`) gives the hint the view does not report. Targets on
//!   another device (`share://`) are checked by that device's share host.
//! - After an allowed write into a work folder of a project whose order
//!   runs (`Active`, `Submitting`), a call that carries Claude Code's
//!   tool-use ID leaves the note `<AD>/projects/calls/<id>.json`
//!   (`project::calls`); the PostToolUse hook takes it and marks its
//!   session as taking part in the order.
//!
//! One guard belongs to one tool call (tools run in parallel on the
//! blocking pool); nothing here is global.
use super::targets::Resolved;
use crate::masks::MaskSet;
use crate::project::{calls, write_check_local_in, Change, ProjectStore};
use rmcp::model::{CallToolResult, ContentBlock};
use serde_json::Value;
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// The field of an answer (and of a job result) that carries the hints.
pub(super) const HINT_FIELD: &str = "project_hint";

/// A refusal of the rules without a text of its own.
const REFUSED: &str = "Project Sync: Schreiben hier abgelehnt.";

/// The start of a refusal while the project list cannot be read.
const UNREADABLE: &str = "Project Sync: Projektliste nicht lesbar";

/// Why a write is refused then.
const UNKNOWN: &str = "Schreiben abgelehnt, weil offen ist, ob das Ziel in einem Projekt liegt";

/// The project rules of one tool call.
pub(super) struct ProjectGuard {
    store: ProjectStore,
    /// Claude Code's ID of the call (`call_mark::tool_use_id`).
    call: Option<String>,
    found: Mutex<Found>,
}

/// What the checks of a call found.
#[derive(Default)]
struct Found {
    /// The hints of allowed writes, each once.
    hints: Vec<String>,
    /// Projects with a running order whose work folders the call writes.
    running: Vec<String>,
}

impl ProjectGuard {
    /// The guard of a call on this device's project list.
    pub(super) fn new(call: Option<String>) -> Self {
        Self::in_store(ProjectStore::open_default(), call)
    }

    /// The guard of a call on the project list `store`.
    pub(super) fn in_store(store: ProjectStore, call: Option<String>) -> Self {
        Self {
            store,
            call,
            found: Mutex::default(),
        }
    }

    /// A guard of the same call that found nothing yet, for a job that
    /// checks its targets after the call answered (`replace` `undo`).
    pub(super) fn fresh(&self) -> Self {
        Self::in_store(self.store.clone(), self.call.clone())
    }

    /// Checks a write of `change` at `target`.
    pub(super) fn check(&self, target: &Resolved, change: Change) -> Result<(), String> {
        if target.backend.is_local() {
            return self.check_local(Path::new(&target.path), change);
        }
        if let Some(local) = target.local_path.as_deref() {
            self.check_view(Path::new(local), change);
        }
        Ok(())
    }

    /// `copy` writes only its destination; `move` also removes its source
    /// (C4 „Stellen MCP“, B-14).
    pub(super) fn check_transfer(
        &self,
        source: &Resolved,
        destination: &Resolved,
        moving: bool,
    ) -> Result<(), String> {
        if moving {
            self.check(source, Change::Tree)?;
        }
        self.check(destination, Change::Entry)
    }

    /// The rules for the local `path`: `Err` with the refusal, or with the
    /// text of a project list or state that cannot be read or a store lock
    /// that stays busy.
    pub(super) fn check_local(&self, path: &Path, change: Change) -> Result<(), String> {
        self.check_list()?;
        let Some(decision) = write_check_local_in(&self.store, path, change)? else {
            return Ok(());
        };
        if !decision.allowed {
            return Err(decision.hint.unwrap_or_else(|| REFUSED.to_string()));
        }
        if let Some(hint) = decision.hint {
            self.add_hint(hint);
        }
        // Every containing project allowed the write: one with a running
        // order only inside its work folders.
        if self.call.is_some() {
            let running = self.running(path);
            self.add_running(running);
        }
        Ok(())
    }

    /// Refuses while the project list or one of its entries cannot be read
    /// (review finding R3-N-09): the rules see such a list as no project,
    /// so a write into a project would pass without them. Without a list
    /// (no projects) nothing is refused.
    fn check_list(&self) -> Result<(), String> {
        let dir = self.store.dir().display();
        let load = self.store.load().map_err(|error| {
            format!("{UNREADABLE} ({dir}: {error}) – {UNKNOWN}; Ordner und Rechte prüfen.")
        })?;
        if load.broken.is_empty() {
            return Ok(());
        }
        let entries: Vec<String> = load
            .broken
            .iter()
            .map(|(name, reason)| format!("{name}: {reason}"))
            .collect();
        Err(format!(
            "{UNREADABLE} ({}) – {UNKNOWN}; jeden genannten Eintrag in {dir} reparieren oder entfernen.",
            entries.join("; ")
        ))
    }

    /// A `project://` target at `local`: the view decides when it writes;
    /// noted here are its running orders, or without one the hint.
    fn check_view(&self, local: &Path, change: Change) {
        let running = self.running(local);
        if !running.is_empty() {
            self.add_running(running);
            return;
        }
        // Without a running order the rules only read state, and the view
        // refuses what they refuse; only an allowed write's hint counts.
        if let Ok(Some(decision)) = write_check_local_in(&self.store, local, change) {
            if let (true, Some(hint)) = (decision.allowed, decision.hint) {
                self.add_hint(hint);
            }
        }
    }

    /// The projects containing `path` whose order runs.
    fn running(&self, path: &Path) -> Vec<String> {
        self.store
            .containing_all(path)
            .into_iter()
            .filter(|(record, _)| {
                self.store
                    .work_file(&record.id)
                    .is_ok_and(|work| work.state.is_frozen())
            })
            .map(|(record, _)| record.id)
            .collect()
    }

    fn found(&self) -> MutexGuard<'_, Found> {
        self.found.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn add_hint(&self, hint: String) {
        let mut found = self.found();
        if !found.hints.contains(&hint) {
            found.hints.push(hint);
        }
    }

    fn add_running(&self, running: Vec<String>) {
        let mut found = self.found();
        for project in running {
            if !found.running.contains(&project) {
                found.running.push(project);
            }
        }
    }

    /// The answer of the call with the hints before it, after the note for
    /// the stop hook. `result` is masked already; the hints are masked here
    /// with the same `masks`. A failed call keeps its answer and leaves no
    /// note.
    pub(super) fn finish(&self, mut result: CallToolResult, masks: &MaskSet) -> CallToolResult {
        let found = std::mem::take(&mut *self.found());
        if result.is_error == Some(true) {
            return result;
        }
        self.note(&found.running);
        if found.hints.is_empty() {
            return result;
        }
        let text = found.hints.join("\n");
        let text = if masks.is_empty() {
            text
        } else {
            masks.mask(&text).text
        };
        prepend(&mut result, text);
        result
    }

    /// A job's result `value` with the hints in [`HINT_FIELD`] (job
    /// results are masked where they are shown), after the note for the
    /// stop hook.
    pub(super) fn finish_value(&self, mut value: Value) -> Value {
        let found = std::mem::take(&mut *self.found());
        self.note(&found.running);
        if let (false, Value::Object(fields)) = (found.hints.is_empty(), &mut value) {
            fields.insert(HINT_FIELD.into(), Value::String(found.hints.join("\n")));
        }
        value
    }

    /// Notes the call for the stop hook (C6 (c)); one project per call.
    fn note(&self, running: &[String]) {
        let (Some(call), Some(project)) = (self.call.as_deref(), running.first()) else {
            return;
        };
        if let Err(error) = calls::note_call(&self.store, call, project) {
            eprintln!("se mcp: Project Sync: Notiz für den Stop-Hook ({call}) fehlt: {error}");
        }
    }
}

/// Puts `text` before the answer: as its first text block and as
/// [`HINT_FIELD`] of the structured result (Codex shows only that), with
/// the text block that repeats the structured result kept equal to it.
fn prepend(result: &mut CallToolResult, text: String) {
    if let Some(structured) = result.structured_content.as_mut() {
        let before = structured.to_string();
        if let Value::Object(fields) = &mut *structured {
            fields.insert(HINT_FIELD.into(), Value::String(text.clone()));
        }
        let after = structured.to_string();
        for block in &mut result.content {
            if let ContentBlock::Text(block) = block {
                if block.text == before {
                    block.text = after.clone();
                }
            }
        }
    }
    result.content.insert(0, ContentBlock::text(text));
}

#[cfg(test)]
#[path = "project_guard_tests.rs"]
mod tests;
