//! Project Sync & Project Folder Protection at the MCP write tools (plan
//! 2026-12-08-project-sync C4/C6; plan 2026-12-14-projektordner-schutz §2.5).
//!
//! Enforces:
//! - Direct local writes/transfers/replaces/patches outside a bound agent view
//!   against `ProtectionSnapshot` (control planes from `SeOnly`, protected
//!   projects from `GhostOnly`, fail-closed on `Unreadable`/`Broken`).
//! - Handle-bound parent directory OS identity (`ConfinedDirectory::open_root`
//!   + `.identity()`, R2-C) re-verified together with fresh policy immediately
//!   before publish, rename, or removal.
//! - `project://` fail-closed (local path checked before view write; missing
//!   local path refused).
//! - Account- and ID-bound `view_merge` authorization via [`MergeAuthority`]
//!   (R2-A), preserving classic `Off` merges unchanged.
use super::targets::Resolved;
use crate::local_access::ConfinedDirectory;
use crate::masks::MaskSet;
use crate::project::{
    calls, check_control_plane_for, check_direct_access, check_view_authorization,
    load_snapshot_with, load_system_protection, write_check_local_in, AccessReach, Change,
    ProjectProtection, ProjectStore, ProtectionSnapshot, SystemProtection,
};
use crate::vfs::Scheme;
use rmcp::model::{CallToolResult, ContentBlock};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// The field of an answer (and of a job result) that carries the hints.
pub(super) const HINT_FIELD: &str = "project_hint";
const REFUSED: &str = "Project Sync: Schreiben hier abgelehnt.";
const UNREADABLE: &str = "Project Sync: Projektliste nicht lesbar";
const UNKNOWN: &str = "Schreiben abgelehnt, weil offen ist, ob das Ziel in einem Projekt liegt";

/// Verified view identity authorizing `view_merge` into a protected project root.
#[derive(Clone, Debug)]
pub(super) struct MergeAuthority {
    pub(super) project_id: String,
    pub(super) project_root: PathBuf,
    pub(super) view_id: String,
    pub(super) is_ghost: bool,
}

/// Handle-bound parent directory identity + policy target (plan R2-C).
/// Re-verifies BOTH fresh protection policy AND OS directory identity
/// (`dev/ino` on Unix, `volume_serial/file_index` on Windows) immediately
/// before publish, rename, or deletion.
pub(super) struct LocalBinding {
    pub(super) path: PathBuf,
    pub(super) change: Change,
    pub(super) reach: AccessReach,
    parent_path: PathBuf,
    parent_identity: String,
    _parent_handle: ConfinedDirectory,
}

impl LocalBinding {
    /// Captures the deepest existing ancestor directory via `ConfinedDirectory`
    /// and records its OS identity.
    pub(super) fn capture(path: &Path, change: Change, reach: AccessReach) -> Result<Self, String> {
        let mut cursor = path.parent().unwrap_or(path).to_path_buf();
        loop {
            match ConfinedDirectory::open_root(&cursor) {
                Ok(dir) => {
                    let identity = dir.identity().map_err(|e| {
                        format!(
                            "Smart Explorer Projektschutz: Verzeichnisidentität von `{}` nicht bestimmbar ({e}).",
                            cursor.display()
                        )
                    })?;
                    return Ok(Self {
                        path: path.to_path_buf(),
                        change,
                        reach,
                        parent_path: cursor,
                        parent_identity: identity,
                        _parent_handle: dir,
                    });
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    let Some(parent) = cursor.parent() else {
                        return Err(format!(
                            "Smart Explorer Projektschutz: kein bestehendes Elternverzeichnis für `{}` gefunden.",
                            path.display()
                        ));
                    };
                    if parent == cursor {
                        return Err(format!(
                            "Smart Explorer Projektschutz: Elternverzeichnis von `{}` nicht erreichbar.",
                            path.display()
                        ));
                    }
                    cursor = parent.to_path_buf();
                }
                Err(error) => {
                    return Err(format!(
                        "Smart Explorer Projektschutz: Elternverzeichnis `{}` nicht prüfbar ({error}).",
                        cursor.display()
                    ));
                }
            }
        }
    }

    /// Re-verifies BOTH fresh protection snapshot AND unchanged OS directory
    /// identity immediately before filesystem mutation.
    pub(super) fn reverify(&self, guard: &ProjectGuard) -> Result<(), String> {
        guard
            .fresh()
            .check_local_reach(&self.path, self.change, self.reach)?;
        let reopened = ConfinedDirectory::open_root(&self.parent_path).map_err(|error| {
            format!(
                "Smart Explorer Projektschutz: Elternverzeichnis `{}` vor Ausführung nicht mehr öffnbar ({error}).",
                self.parent_path.display()
            )
        })?;
        let current = reopened.identity().map_err(|error| {
            format!(
                "Smart Explorer Projektschutz: Elternverzeichnis-Identität von `{}` nicht lesbar ({error}).",
                self.parent_path.display()
            )
        })?;
        if current != self.parent_identity {
            return Err(format!(
                "Smart Explorer Projektschutz: Elternverzeichnis `{}` wurde während des Vorgangs ausgetauscht – Ausführung abgebrochen.",
                self.parent_path.display()
            ));
        }
        Ok(())
    }
}

/// The project rules and protection guard of one MCP tool call.
pub(super) struct ProjectGuard {
    store: ProjectStore,
    /// Optional system-protection override for deterministic tests (`None` = live OS path).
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
            let local_path = Path::new(local);
            let snapshot = self.snapshot();
            check_direct_access(
                &snapshot,
                local_path,
                reach,
                ProjectProtection::GhostOnly,
                true,
            )?;
            self.check_view(local_path, change);
            return Ok(());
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
    /// When a local destination is an existing folder (e.g. `/arbeit`), also
    /// checks the derived child `destination/<source_basename>` (`Entry`) so
    /// copying into a protected subfolder is refused without blocking free
    /// siblings under `/arbeit`.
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

    pub(super) fn check_local(&self, path: &Path, change: Change) -> Result<(), String> {
        self.check_local_reach(path, change, reach_of(change))
    }

    pub(super) fn check_local_reach(
        &self,
        path: &Path,
        change: Change,
        reach: AccessReach,
    ) -> Result<(), String> {
        let snapshot = self.snapshot();
        check_direct_access(&snapshot, path, reach, ProjectProtection::GhostOnly, true)?;
        self.check_classic_local(path, change)
    }

    /// Pre-check for `view_open` / `view_ghost` / `view_resume` (plan R2-A):
    /// refuses opening or resuming a view for a conflicting or foreign-account
    /// protected project.
    pub(super) fn check_view_open(
        &self,
        project_id: &str,
        project_root: &Path,
    ) -> Result<(), String> {
        let snapshot = self.snapshot();
        check_view_authorization(&snapshot, project_id, project_root, project_root, false)
    }

    /// Account- and ID-bound authorization for `view_merge` (plan R2-A).
    /// Preserves classic `Off` merges unchanged when no protection applies.
    pub(super) fn check_local_for_merge(
        &self,
        path: &Path,
        auth: &MergeAuthority,
    ) -> Result<(), String> {
        let _ = (&auth.view_id, auth.is_ghost);
        let snapshot = self.snapshot();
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

    fn check_view(&self, local: &Path, change: Change) {
        let running = self.running(local);
        if !running.is_empty() {
            self.add_running(running);
            return;
        }
        if let Ok(Some(decision)) = write_check_local_in(&self.store, local, change) {
            if let (true, Some(hint)) = (decision.allowed, decision.hint) {
                self.add_hint(hint);
            }
        }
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
