//! The record of one running replacement in the replace journal: each
//! file's original is sealed into the run's folder and recorded as pending
//! before its new content is published, then recorded as applied; a file
//! that stays unchanged loses its backup again. Every backup first holds its
//! room on the journal's volume (`replace_journal_space.rs`): without it the
//! file stays unchanged and is skipped with the reason. A rename is
//! recorded the same way, pending before it happens
//! (`replace_journal_rename.rs`).
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use super::super::replace_journal_rename::{record_name, store_rename, RenameRecord, APPLIED};
use super::super::replace_journal_seal::{seal_new_file, JournalKey};
use super::header::{write_header_bounded, LARGE_HEADER_LIMIT};
use super::space::{backup_need, record_need, Ledger};
use super::{
    backup_label, backup_name, entry_name, sha256_hex, store_entry, EntryRecord, RunRecord,
    RunState,
};
use crate::agent_proto::ReplaceSkip;

/// The record of one running replacement; shared by its threads.
pub(in super::super) struct RunWriter {
    key: JournalKey,
    dir: PathBuf,
    record: Mutex<RunRecord>,
    next: AtomicU64,
    next_rename: AtomicU64,
    applied: AtomicU64,
    space: Ledger,
}

/// A rename recorded as pending, before and after it happens.
pub(in super::super) struct RenameEntry {
    record: RenameRecord,
    /// Room still held for rewriting the record.
    held: u64,
}

/// What a rename record names: `(rel_before, rel_after)`, `(path_before,
/// path_after)`, `folder`, `replacements`, `via`.
pub(in super::super) struct RenameDraft<'a> {
    pub(in super::super) rels: (&'a str, &'a str),
    pub(in super::super) paths: (&'a str, &'a str),
    pub(in super::super) folder: bool,
    pub(in super::super) replacements: u64,
    pub(in super::super) via: Option<&'a str>,
}

/// Outcome of finalizing a non-empty journal run: its `id` and any error
/// encountered while persisting the final run header (`run.sealed`).
pub(in super::super) struct FinishedRun {
    pub(in super::super) id: String,
    pub(in super::super) status_error: Option<io::Error>,
}
/// A file whose original is kept, before and after its publication.
pub(in super::super) struct JournalEntry {
    record: EntryRecord,
    /// Room still held for rewriting the record.
    held: u64,
}

impl RunWriter {
    pub(super) fn new(key: JournalKey, dir: PathBuf, record: RunRecord, space: Ledger) -> Self {
        Self {
            key,
            dir,
            record: Mutex::new(record),
            next: AtomicU64::new(0),
            next_rename: AtomicU64::new(0),
            applied: AtomicU64::new(0),
            space,
        }
    }

    pub(in super::super) fn id(&self) -> String {
        self.record
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .id
            .clone()
    }

    pub(in super::super) fn has_entries(&self) -> bool {
        self.applied.load(Ordering::Relaxed) > 0
    }

    /// Keeps `original` of `rel` (at `path`) encrypted and records the file
    /// as pending; `Err`: nothing is kept, the file must stay unchanged
    /// (`JournalFull` when the journal's volume lacks the room).
    pub(in super::super) fn backup(
        &self,
        (rel, path): (&str, &str),
        original: &[u8],
        new: &[u8],
        replacements: u64,
    ) -> Result<JournalEntry, ReplaceSkip> {
        let (need, rewrite) = backup_need(original.len() as u64, record_need(&[rel, path]));
        self.space.hold(need)?;
        let written = self.write_backup((rel, path), original, new, replacements);
        // Written (or failed): only the rewrite of the record stays held.
        self.space.release(need - rewrite);
        match written {
            Ok(record) => Ok(JournalEntry {
                record,
                held: rewrite,
            }),
            Err(error) => {
                self.space.release(rewrite);
                Err(ReplaceSkip::BackupFailed(error.to_string()))
            }
        }
    }

    fn write_backup(
        &self,
        (rel, path): (&str, &str),
        original: &[u8],
        new: &[u8],
        replacements: u64,
    ) -> io::Result<EntryRecord> {
        let id = self.id();
        let index = self.next.fetch_add(1, Ordering::Relaxed);
        let record = EntryRecord {
            index,
            rel: rel.to_string(),
            path: path.to_string(),
            original_size: original.len() as u64,
            original_sha256: sha256_hex(original),
            new_sha256: sha256_hex(new),
            replacements,
            status: "pending".to_string(),
        };
        let backup = self.dir.join(backup_name(index));
        seal_new_file(&self.key, &backup_label(&id, index), original, &backup)?;
        if let Err(error) = store_entry(&self.key, &self.dir, &id, &record) {
            let _ = std::fs::remove_file(&backup);
            return Err(error);
        }
        Ok(record)
    }

    /// The file's new content is published.
    pub(in super::super) fn applied(&self, mut entry: JournalEntry) {
        self.applied.fetch_add(1, Ordering::Relaxed);
        entry.record.status = "applied".to_string();
        // A record left `pending` is restored all the same (by its hashes).
        let _ = store_entry(&self.key, &self.dir, &self.id(), &entry.record);
        self.space.release(entry.held);
    }

    /// The file stayed unchanged (pre-promote failure or cancel): its backup and record go.
    pub(in super::super) fn abandon(&self, entry: JournalEntry) {
        let _ = std::fs::remove_file(self.dir.join(entry_name(entry.record.index)));
        let _ = std::fs::remove_file(self.dir.join(backup_name(entry.record.index)));
        self.space.release(entry.held);
    }

    /// Publishing failed with an uncertain outcome (during or after
    /// `promote_staged`): the encrypted original and pending record stay in the
    /// journal so `undo` can inspect and restore by SHA-256.
    pub(in super::super) fn keep(&self, entry: JournalEntry) {
        self.applied.fetch_add(1, Ordering::Relaxed);
        self.space.release(entry.held);
    }

    /// Records a rename as pending before it happens; `Err`: nothing is
    /// recorded, the entry must keep its name.
    pub(in super::super) fn rename_pending(
        &self,
        draft: RenameDraft<'_>,
    ) -> Result<RenameEntry, ReplaceSkip> {
        let via = draft.via.unwrap_or_default();
        let texts = [
            draft.rels.0,
            draft.rels.1,
            draft.paths.0,
            draft.paths.1,
            via,
        ];
        let need = record_need(&texts);
        // Written now, rewritten as applied through a temporary file beside it.
        self.space.hold(2 * need)?;
        let record = RenameRecord {
            index: self.next_rename.fetch_add(1, Ordering::Relaxed),
            rel_before: draft.rels.0.to_string(),
            rel_after: draft.rels.1.to_string(),
            path_before: draft.paths.0.to_string(),
            path_after: draft.paths.1.to_string(),
            folder: draft.folder,
            replacements: draft.replacements,
            via: draft.via.map(str::to_string),
            status: "pending".to_string(),
        };
        match store_rename(&self.key, &self.dir, &self.id(), &record) {
            Ok(()) => {
                self.space.release(need);
                Ok(RenameEntry { record, held: need })
            }
            Err(error) => {
                self.space.release(2 * need);
                Err(ReplaceSkip::BackupFailed(error.to_string()))
            }
        }
    }

    /// The rename happened.
    pub(in super::super) fn rename_applied(&self, mut entry: RenameEntry) {
        self.applied.fetch_add(1, Ordering::Relaxed);
        entry.record.status = APPLIED.to_string();
        // A record left `pending` is turned back all the same (by the names).
        let _ = store_rename(&self.key, &self.dir, &self.id(), &entry.record);
        self.space.release(entry.held);
    }

    /// The rename did not happen: its record goes.
    pub(in super::super) fn rename_abandon(&self, entry: RenameEntry) {
        let _ = std::fs::remove_file(self.dir.join(record_name(entry.record.index)));
        self.space.release(entry.held);
    }

    /// The rename failed but may have left the entry under its interim name:
    /// the record stays pending, so that undo finds it.
    pub(in super::super) fn rename_keep(&self, entry: RenameEntry) {
        self.applied.fetch_add(1, Ordering::Relaxed);
        self.space.release(entry.held);
    }

    /// Ends the run: its totals and state, or (nothing published, retained or
    /// renamed) no run at all. Returns the run's id plus any header-seal error
    /// when the run stays.
    pub(in super::super) fn finish(
        &self,
        files_changed: u64,
        replacements: u64,
        names_changed: u64,
    ) -> Option<FinishedRun> {
        let id = self.id();
        if self.applied.load(Ordering::Relaxed) == 0 {
            let _ = std::fs::remove_dir_all(&self.dir);
            return None;
        }
        let record = {
            let mut record = self
                .record
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            record.files_changed = files_changed;
            record.replacements = replacements;
            record.names_changed = names_changed;
            record.state = RunState::Applied.key().to_string();
            record.clone()
        };
        let status_error =
            write_header_bounded(&self.key, &self.dir, &record, LARGE_HEADER_LIMIT).err();
        Some(FinishedRun { id, status_error })
    }
}
