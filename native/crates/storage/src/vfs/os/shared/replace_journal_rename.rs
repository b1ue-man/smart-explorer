//! The renames of a replace run in the replace journal (plan
//! docs/plaene/2026-11-29-namen-sperre-mcp, D2): every rename is recorded
//! sealed in the run's folder (`<index>.rename`) before it happens, as
//! pending, then as applied; a rename that did not happen loses its record.
//! Undo turns the renames back first, in the reverse order (an entry's
//! folders were renamed after it, so they come back before it), each only
//! where the new name is still there and the old one free; then the
//! contents follow (their records name the paths before the renames). A run
//! from before the names has no rename records and is undone as before.
use std::collections::HashSet;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::content_replace_move::{
    check, execute, interim, present, split_path, verified, Names, Plan,
};
use super::replace_journal::{ReplaceJournal, UndoSummary};
use super::replace_journal_seal::{open_file, seal_replace_file, JournalKey};
use super::{Backend, VfsResult};
use crate::agent_proto::ReplaceSkip;

const RENAME_SUFFIX: &str = ".rename";
/// Largest rename record the journal reads.
const RECORD_LIMIT: u64 = 1024 * 1024;

pub(super) const PENDING: &str = "pending";
pub(super) const APPLIED: &str = "applied";
const RESTORED: &str = "restored";

/// One rename of a run.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct RenameRecord {
    pub(super) index: u64,
    /// Relative to the run's root, as they were when it was renamed.
    pub(super) rel_before: String,
    pub(super) rel_after: String,
    /// The entry in the backend of the run's location, before and after.
    pub(super) path_before: String,
    pub(super) path_after: String,
    pub(super) folder: bool,
    pub(super) replacements: u64,
    /// The interim path of a change of case taken in two steps.
    #[serde(default)]
    pub(super) via: Option<String>,
    /// `pending` (before the rename), `applied`, `restored`.
    pub(super) status: String,
}

fn label(id: &str, index: u64) -> String {
    format!("{id}/{index}/rename")
}

pub(super) fn record_name(index: u64) -> String {
    format!("{index:08}{RENAME_SUFFIX}")
}

/// Writes the record of one rename of run `id` (in `dir`).
pub(super) fn store_rename(
    key: &JournalKey,
    dir: &Path,
    id: &str,
    record: &RenameRecord,
) -> io::Result<()> {
    let plain = serde_json::to_vec(record).map_err(|error| io::Error::other(error.to_string()))?;
    seal_replace_file(
        key,
        &label(id, record.index),
        &plain,
        &dir.join(record_name(record.index)),
    )
}

fn load_rename(key: &JournalKey, path: &Path, id: &str, index: u64) -> io::Result<RenameRecord> {
    let plain = open_file(key, &label(id, index), path, RECORD_LIMIT)?;
    serde_json::from_slice(&plain)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))
}

type Loaded = Result<RenameRecord, (String, String)>;

/// The rename records of a run, the last rename first.
fn records(journal: &ReplaceJournal, dir: &Path, id: &str) -> VfsResult<Vec<Loaded>> {
    let mut found: Vec<(u64, Loaded)> = Vec::new();
    for item in std::fs::read_dir(dir)? {
        let item = item?;
        let name = item.file_name().to_string_lossy().into_owned();
        let Some(index) = name
            .strip_suffix(RENAME_SUFFIX)
            .and_then(|number| number.parse::<u64>().ok())
        else {
            continue;
        };
        let loaded = load_rename(journal.key(), &item.path(), id, index)
            .map_err(|error| (name.clone(), format!("Eintrag nicht lesbar: {error}")));
        found.push((index, loaded));
    }
    found.sort_by_key(|(index, _)| std::cmp::Reverse(*index));
    Ok(found.into_iter().map(|(_, loaded)| loaded).collect())
}

/// Original paths and directory prefixes whose reverse rename stayed open, so
/// dependent child renames and file content restores never touch a newly
/// occupied path.
pub(super) struct BlockedRenames {
    case_sensitive: bool,
    all_blocked: bool,
    files: HashSet<String>,
    folders: Vec<String>,
    rels: HashSet<String>,
    folder_rels: Vec<String>,
}

impl BlockedRenames {
    fn new(case_sensitive: bool) -> Self {
        Self {
            case_sensitive,
            all_blocked: false,
            files: HashSet::new(),
            folders: Vec::new(),
            rels: HashSet::new(),
            folder_rels: Vec::new(),
        }
    }

    fn norm(&self, text: &str) -> String {
        let trimmed = text.trim_end_matches('/');
        if self.case_sensitive {
            trimmed.to_string()
        } else {
            super::content_replace_move::fold(trimmed)
        }
    }

    fn is_under(candidate: &str, folder: &str) -> bool {
        !folder.is_empty()
            && candidate
                .strip_prefix(folder)
                .is_some_and(|rest| rest.starts_with('/'))
    }

    fn block_all(&mut self) {
        self.all_blocked = true;
    }

    fn block_record(&mut self, record: &RenameRecord) {
        let path = self.norm(&record.path_before);
        let rel = self.norm(&record.rel_before);
        if !path.is_empty() {
            self.files.insert(path.clone());
        }
        if !rel.is_empty() {
            self.rels.insert(rel.clone());
        }
        if record.folder {
            if !path.is_empty() {
                self.folders.push(path);
            }
            if !rel.is_empty() {
                self.folder_rels.push(rel);
            }
        }
    }

    fn child_rename_reason(&self, record: &RenameRecord) -> Option<&'static str> {
        if self.all_blocked {
            return Some("abhängige Rückbenennung nicht lesbar");
        }
        let pb = self.norm(&record.path_before);
        let pa = self.norm(&record.path_after);
        let rb = self.norm(&record.rel_before);
        let ra = self.norm(&record.rel_after);
        let under_path = self
            .folders
            .iter()
            .any(|folder| Self::is_under(&pb, folder) || Self::is_under(&pa, folder));
        let under_rel = self
            .folder_rels
            .iter()
            .any(|folder| Self::is_under(&rb, folder) || Self::is_under(&ra, folder));
        if under_path || under_rel {
            Some("übergeordneter Ordner konnte nicht zurückbenannt werden")
        } else {
            None
        }
    }

    pub(super) fn entry_reason(&self, rel: &str, path: &str) -> Option<&'static str> {
        if self.all_blocked {
            return Some("abhängige Rückbenennung nicht lesbar");
        }
        let p = self.norm(path);
        let r = self.norm(rel);
        if (!p.is_empty() && self.files.contains(&p)) || (!r.is_empty() && self.rels.contains(&r)) {
            return Some("Rückbenennung auf diesen Pfad noch offen");
        }
        let under_path = self
            .folders
            .iter()
            .any(|folder| Self::is_under(&p, folder));
        let under_rel = self
            .folder_rels
            .iter()
            .any(|folder| Self::is_under(&r, folder));
        if under_path || under_rel {
            Some("übergeordneter Ordner konnte nicht zurückbenannt werden")
        } else {
            None
        }
    }
}

/// Turns the renames of run `id` back; returns how many stay open (named
/// in `summary.skipped` with the reason) and the set of blocked paths/prefixes.
pub(super) fn undo_renames(
    journal: &ReplaceJournal,
    backend: &dyn Backend,
    root: &str,
    (dir, id): (&Path, &str),
    summary: &mut UndoSummary,
) -> VfsResult<(usize, BlockedRenames)> {
    let mut open = 0usize;
    let mut blocked = BlockedRenames::new(backend.case_sensitive_paths(root));
    for loaded in records(journal, dir, id)? {
        let mut record = match loaded {
            Ok(record) => record,
            Err((name, reason)) => {
                open += 1;
                blocked.block_all();
                summary.skipped.push((name, reason));
                continue;
            }
        };
        if record.status == RESTORED {
            continue;
        }
        if let Some(reason) = blocked.child_rename_reason(&record) {
            open += 1;
            blocked.block_record(&record);
            summary.skipped.push((record.rel_after, reason.to_string()));
            continue;
        }
        match restore(backend, &record) {
            Ok(listed) => {
                record.status = RESTORED.to_string();
                if let Err(error) = store_rename(journal.key(), dir, id, &record) {
                    summary.skipped.push((
                        record.rel_before.clone(),
                        format!("zurückbenannt, Journal nicht aktualisiert: {error}"),
                    ));
                }
                if listed {
                    summary
                        .renames_undone
                        .push((record.rel_after, record.rel_before));
                }
            }
            Err(reason) => {
                open += 1;
                blocked.block_record(&record);
                summary.skipped.push((record.rel_after, reason));
            }
        }
    }
    Ok((open, blocked))
}

/// Turns one rename back: `Ok(true)` renamed back (or found back),
/// `Ok(false)` never happened, `Err` the reason it stays.
fn restore(backend: &dyn Backend, record: &RenameRecord) -> Result<bool, String> {
    let (parent, new_name) = split_path(&record.path_after);
    let (_, old_name) = split_path(&record.path_before);
    let names =
        Names::list(backend, parent).map_err(|error| format!("Ordner nicht lesbar: {error}"))?;
    let has_old = names.contains(old_name);
    // A change of case left between its two steps.
    if let Some(via) = &record.via {
        let (_, via_name) = split_path(via);
        if names.contains(via_name) {
            if has_old {
                return Err("der frühere Name ist wieder belegt".to_string());
            }
            execute(backend, (via, &record.path_before), None).map_err(|skip| skip.message())?;
            return checked(backend, parent, &record.path_before, (via_name, old_name));
        }
    }
    let has_new = names.contains(new_name);
    if has_old && !has_new {
        // Never renamed, or already back.
        return Ok(record.status != PENDING);
    }
    if !has_new {
        return Err("der umbenannte Eintrag ist nicht mehr vorhanden".to_string());
    }
    if has_old {
        return Err("der frühere Name ist wieder belegt".to_string());
    }
    let case_sensitive = backend.case_sensitive_paths(parent);
    let plan = check(
        backend,
        parent,
        (new_name, old_name),
        &names,
        case_sensitive,
    )
    .map_err(|skip| match skip {
        ReplaceSkip::NameExists => "der frühere Name ist wieder belegt".to_string(),
        other => other.message(),
    })?;
    let via = match plan {
        Plan::Direct => None,
        Plan::ViaInterim => Some(interim(backend, &record.path_after).map_err(|s| s.message())?),
    };
    execute(
        backend,
        (&record.path_after, &record.path_before),
        via.as_deref(),
    )
    .map_err(|skip| skip.message())?;
    checked(backend, parent, &record.path_before, (new_name, old_name))
}

/// The folder lists the old name again, not the renamed one, and confirms
/// its namespace durability where supported.
fn checked(
    backend: &dyn Backend,
    parent: &str,
    path_before: &str,
    (from, to): (&str, &str),
) -> Result<bool, String> {
    if !verified(backend, parent, from, to) {
        return Err(ReplaceSkip::VerifyFailed.message());
    }
    let ns_parent = super::content_replace_write::namespace_parent(backend, path_before);
    super::confirm_namespace(backend, ns_parent)
        .map_err(|error| format!("Verzeichnisbestätigung fehlgeschlagen: {error}"))?;
    Ok(true)
}

/// Whether a failed rename left the entry under its interim name (then its
/// record stays, so that undo finds it).
pub(super) fn left_at_interim(backend: &dyn Backend, via: Option<&str>) -> bool {
    via.is_some_and(|via| present(backend, via))
}
