//! The record of one running replacement in the replace journal: each
//! file's original is sealed into the run's folder and recorded as pending
//! before its new content is published, then recorded as applied; a file
//! that stays unchanged loses its backup again. Every backup first holds its
//! room on the journal's volume (`replace_journal_space.rs`): without it the
//! file stays unchanged and is skipped with the reason.
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use super::super::replace_journal_seal::{seal_new_file, seal_replace_file, JournalKey};
use super::space::{backup_need, record_need, Ledger};
use super::{
    backup_label, backup_name, entry_name, header_label, sha256_hex, store_entry, EntryRecord,
    RunRecord, RunState, HEADER_NAME,
};
use crate::agent_proto::ReplaceSkip;

/// The record of one running replacement; shared by its threads.
pub(in super::super) struct RunWriter {
    key: JournalKey,
    dir: PathBuf,
    record: Mutex<RunRecord>,
    next: AtomicU64,
    applied: AtomicU64,
    space: Ledger,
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
            applied: AtomicU64::new(0),
            space,
        }
    }

    pub(in super::super) fn id(&self) -> String {
        self.record
            .lock()
            .map(|record| record.id.clone())
            .unwrap_or_default()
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

    /// The file stayed unchanged: its backup and record go.
    pub(in super::super) fn abandon(&self, entry: JournalEntry) {
        let _ = std::fs::remove_file(self.dir.join(entry_name(entry.record.index)));
        let _ = std::fs::remove_file(self.dir.join(backup_name(entry.record.index)));
        self.space.release(entry.held);
    }

    /// Ends the run: its totals and state, or (nothing published) no run at
    /// all. Returns the run's id when it stays.
    pub(in super::super) fn finish(&self, files_changed: u64, replacements: u64) -> Option<String> {
        let id = self.id();
        if self.applied.load(Ordering::Relaxed) == 0 {
            let _ = std::fs::remove_dir_all(&self.dir);
            return None;
        }
        let record = self.record.lock().ok().map(|mut record| {
            record.files_changed = files_changed;
            record.replacements = replacements;
            record.state = RunState::Applied.key().to_string();
            record.clone()
        });
        if let Some(record) = record {
            let plain = serde_json::to_vec(&record).unwrap_or_default();
            let path = self.dir.join(HEADER_NAME);
            let _ = seal_replace_file(&self.key, &header_label(&id), &plain, &path);
        }
        Some(id)
    }
}
