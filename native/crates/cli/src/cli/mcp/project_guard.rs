//! Project Sync & Project Folder Protection at the MCP write tools (plan
//! 2026-12-08-project-sync C4/C6; plan 2026-12-14-projektordner-schutz §2.5).
//!
//! Enforces:
//! - Direct local writes/transfers/replaces/patches outside a bound agent view
//!   against `ProtectionSnapshot` (control planes from `SeOnly`, protected
//!   projects from `GhostOnly`, fail-closed on `Unreadable`/`Broken`).
//! - Handle-bound parent directory OS identity (`ConfinedDirectory::open_root`
//!   and `.identity()`, R2-C, Tor 2 T2-02) with controlled step-by-step descent
//!   and execution via `GuardedBackend` + `ConfinedLocalBackend`.
//! - `project://` fail-closed (local path checked before view write; missing
//!   local path refused).
//! - Live view authorization (original identity, project record, account, ID,
//!   generation, current policy) on every view write and `view_merge` (T2-06).
#[path = "project_guard_bind.rs"]
mod bind;

use super::agent_route::Binding;
use super::guarded_backend::GuardedBackend;
use super::targets::Resolved;
use crate::cli::target::Target;
use crate::masks::MaskSet;
use crate::project::{
    calls, check_control_plane_for, check_direct_access, check_view_authorization,
    load_snapshot_with, load_system_protection, write_check_local_in, AccessKind, AccessReach,
    Change, ProjectProtection, ProjectStore, ProtectionSnapshot, SystemProtection,
};
use crate::vfs::{BackendHandle, Scheme};
pub(super) use bind::LocalBinding;
use rmcp::model::{CallToolResult, ContentBlock};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The field of an answer (and of a job result) that carries the hints.
pub(super) const HINT_FIELD: &str = "project_hint";
const REFUSED: &str = "Project Sync: Schreiben hier abgelehnt.";
const UNREADABLE: &str = "Project Sync: Projektliste nicht lesbar";
const UNKNOWN: &str = "Schreiben abgelehnt, weil offen ist, ob das Ziel in einem Projekt liegt";

/// Verified active view identity authorizing `view_merge` into a protected
/// project root (plan R2-A, Tor 2 T2-06).
#[derive(Clone)]
pub(super) struct MergeAuthority {
    pub(super) project_id: String,
    pub(super) project_root: PathBuf,
    pub(super) view_id: String,
    pub(super) is_ghost: bool,
    pub(super) original_identity: String,
    pub(super) view_generation: u64,
    pub(super) binding: Arc<Binding>,
}

/// The project rules and protection guard of one MCP tool call.
pub(super) struct ProjectGuard {
    store: ProjectStore,
    system_override: Option<SystemProtection>,
    call: Option<String>,
    found: Mutex<Found>,
}

#[derive(Default)]
struct Found {
    hints: Vec<String>,
    running: Vec<String>,
}

impl ProjectGuard {
    pub(super) fn new(call: Option<String>) -> Self {
        Self::in_store(ProjectStore::open_default(), call)
    }

    pub(super) fn in_store(store: ProjectStore, call: Option<String>) -> Self {
        Self {
            store,
            system_override: None,
            call,
            found: Mutex::default(),
        }
    }

    #[cfg(test)]
    pub(super) fn in_store_with_system(
        store: ProjectStore,
        system: SystemProtection,
        call: Option<String>,
    ) -> Self {
        Self {
            store,
            system_override: Some(system),
            call,
            found: Mutex::default(),
        }
    }

    pub(super) fn fresh(&self) -> Self {
        Self {
            store: self.store.clone(),
            system_override: self.system_override.clone(),
            call: self.call.clone(),
            found: Mutex::default(),
        }
    }

    pub(super) fn snapshot(&self) -> ProtectionSnapshot {
        let system = match &self.system_override {
            Some(sys) => sys.clone(),
            None => load_system_protection(),
        };
        load_snapshot_with(&self.store, system)
    }

    /// Wraps `target` in [`GuardedBackend`] when local or inside an agent view
    /// so every single mutation, publish, rename and removal runs through
    /// verified handle confinement and fresh policy checks (Tor 2 T2-02 / T2-03).
    pub(super) fn guard_target(
        &self,
        target: &Target,
        bindings: Vec<LocalBinding>,
        view_binding: Option<Arc<Binding>>,
    ) -> Result<Target, String> {
        if !target.backend.is_local() && view_binding.is_none() {
            return Ok(target.with_backend(target.backend.clone()));
        }
        let backend: BackendHandle =
            GuardedBackend::wrap(target.backend.clone(), self.fresh(), bindings, view_binding)?;
        Ok(target.with_backend(backend))
    }

    /// Checks a write of `change` at `target`.
    pub(super) fn check(&self, target: &Resolved, change: Change) -> Result<(), String> {
        let reach = reach_of(change);
        if target.in_agent_view {
            let snapshot = self.snapshot();
            if let Some(reason) = snapshot.unreadable_reason() {
                return Err(format!(
                    "Smart Explorer Projektschutz (fail-closed): {reason} – Sichtzugriff verweigert."
                ));
            }
            let Some(binding) = target.view_binding.as_ref() else {
                return Err(
                    "Smart Explorer Projektschutz: fehlende aktive Sichtbindung – Sichtzugriff verweigert."
                        .into(),
                );
            };
            binding
                .view
                .verify_live_authorization(&snapshot)
                .map_err(|e| {
                    format!("Smart Explorer Projektschutz: Sichtberechtigung ungültig ({e}).")
                })?;
            if snapshot.is_enforcing() {
                check_control_plane_for(
                    Path::new(&target.path),
                    reach,
                    target.view_work_dir.as_deref(),
                )?;
            }
            return Ok(());
        }
        if target.backend.is_local() {
            return self.check_local_reach(Path::new(&target.path), change, reach);
        }
        if let Some(local) = target.local_path.as_deref() {
            return self.check_local_reach(Path::new(local), change, reach);
        }
        if target.backend.scheme() == Scheme::Project {
            return Err(
                "Smart Explorer Projektschutz: `project://`-Ziel ohne lokalen Pfad kann nicht direkt beschrieben werden."
                    .into(),
            );
        }
        Ok(())
    }

    /// Checks `target` AND captures a `ConfinedDirectory`-bound parent identity
    /// when `target` is a direct local path (outside a bound agent view).
    pub(super) fn bind_local(
        &self,
        target: &Resolved,
        change: Change,
    ) -> Result<Option<LocalBinding>, String> {
        self.check(target, change)?;
        if target.backend.is_local() && !target.in_agent_view {
            return LocalBinding::capture(Path::new(&target.path), change, reach_of(change))
                .map(Some);
        }
        Ok(None)
    }

    /// Checks `path` AND captures its `ConfinedDirectory`-bound parent identity.
    pub(super) fn bind_local_path(
        &self,
        path: &Path,
        change: Change,
        reach: AccessReach,
    ) -> Result<LocalBinding, String> {
        self.check_local_reach(path, change, reach)?;
        LocalBinding::capture(path, change, reach)
    }

    /// `copy` writes only its destination; `move` also removes its source.
    pub(super) fn check_transfer(
        &self,
        source: &Resolved,
        destination: &Resolved,
        moving: bool,
    ) -> Result<(), String> {
        if moving {
            self.check(source, Change::Tree)?;
        }
        self.check(destination, Change::Entry)?;
        if destination.backend.is_local() && !destination.in_agent_view {
            let dst_path = Path::new(&destination.path);
            if dst_path.is_dir() {
                if let Some(name) = Path::new(&source.path).file_name() {
                    let derived = dst_path.join(name);
                    self.check_local_reach(&derived, Change::Entry, AccessReach::Entry)?;
                }
            }
        }
        Ok(())
    }

    #[cfg(test)]
    pub(super) fn check_local(&self, path: &Path, change: Change) -> Result<(), String> {
        self.check_local_reach(path, change, reach_of(change))
    }

    pub(super) fn check_local_reach(
        &self,
        path: &Path,
        change: Change,
        reach: AccessReach,
    ) -> Result<(), String> {
        self.check_list()?;
        let snapshot = self.snapshot();
        check_direct_access(
            &snapshot,
            path,
            reach,
            ProjectProtection::GhostOnly,
            AccessKind::Write,
        )?;
        self.check_classic_local(path, change)
    }

    pub(super) fn check_view_open(
        &self,
        project_id: &str,
        project_root: &Path,
    ) -> Result<(), String> {
        let snapshot = self.snapshot();
        check_view_authorization(&snapshot, project_id, project_root, project_root, false)
    }

    /// Account-, ID-, generation- and live-identity-bound authorization for
    /// `view_merge` (plan R2-A, Tor 2 T2-06).
    pub(super) fn check_local_for_merge(
        &self,
        path: &Path,
        auth: &MergeAuthority,
        current_generation: u64,
    ) -> Result<(), String> {
        if auth.view_generation != current_generation {
            return Err(
                "Smart Explorer Projektschutz: Sichtwechsel / Sicht-Generation hat sich geändert – Übergabe abgebrochen."
                    .into(),
            );
        }
        let view = &auth.binding.view;
        if view.id() != auth.view_id {
            return Err(
                "Smart Explorer Projektschutz: Sichtbindung verletzt (`view_id` stimmt nicht überein)."
                    .into(),
            );
        }
        if view.is_ghost() != auth.is_ghost {
            return Err(
                "Smart Explorer Projektschutz: Sichtbindung verletzt (Ghost-Status stimmt nicht überein)."
                    .into(),
            );
        }
        if view.project().id != auth.project_id {
            return Err(
                "Smart Explorer Projektschutz: Sichtbindung verletzt (Projekt-ID stimmt nicht überein)."
                    .into(),
            );
        }
        if view.original_identity() != auth.original_identity {
            return Err(
                "Smart Explorer Projektschutz: Sichtbindung verletzt (Original-Identität stimmt nicht überein)."
                    .into(),
            );
        }
        let snapshot = self.snapshot();
        view.verify_live_authorization(&snapshot).map_err(|e| {
            format!("Smart Explorer Projektschutz: Sichtberechtigung vor Übergabe erloschen ({e}).")
        })?;
        check_view_authorization(&snapshot, &auth.project_id, &auth.project_root, path, true)?;
        self.check_classic_local(path, Change::Entry)
    }

    fn check_classic_local(&self, path: &Path, change: Change) -> Result<(), String> {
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
        if self.call.is_some() {
            let running = self.running(path);
            self.add_running(running);
        }
        Ok(())
    }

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

    #[cfg(test)]
    fn check_view(&self, local: &Path, change: Change) {
        let _ = self.check_local_reach(local, change, reach_of(change));
    }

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

    pub(super) fn finish_value(&self, mut value: Value) -> Value {
        let found = std::mem::take(&mut *self.found());
        self.note(&found.running);
        if let (false, Value::Object(fields)) = (found.hints.is_empty(), &mut value) {
            fields.insert(HINT_FIELD.into(), Value::String(found.hints.join("\n")));
        }
        value
    }

    fn note(&self, running: &[String]) {
        let (Some(call), Some(project)) = (self.call.as_deref(), running.first()) else {
            return;
        };
        if let Err(error) = calls::note_call(&self.store, call, project) {
            eprintln!("se mcp: Project Sync: Notiz für den Stop-Hook ({call}) fehlt: {error}");
        }
    }
}

fn reach_of(change: Change) -> AccessReach {
    match change {
        Change::Entry => AccessReach::Entry,
        Change::Tree => AccessReach::Tree,
    }
}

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
