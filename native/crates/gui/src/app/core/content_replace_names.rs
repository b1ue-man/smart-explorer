//! The names side of „In Dateien ersetzen“ on the desktop (plan
//! docs/plaene/2026-11-29-namen-sperre-mcp, D2): which parts a run replaces
//! (content, file names, folder names; names only over the whole folder),
//! the renames of a run as the result shows them, and how a run's renames
//! and their „Rückgängig“ move the file rows of its record. Free of `egui`.
use crate::app::content_search_results::{group_thousands, join_path, FileHits, SearchRecord};
use crate::app::text_tools::content_replace_run::{ReplaceUpdate, UndoOutcome};

use super::{replacements_word, UndoState};

/// What a run replaces: the content first, then the names (deepest first).
/// Names only over the whole folder (`JobSelection::All`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct ReplaceParts {
    pub(in crate::app) content: bool,
    pub(in crate::app) file_names: bool,
    pub(in crate::app) folder_names: bool,
}

impl Default for ReplaceParts {
    /// Only the content (as before the names).
    fn default() -> Self {
        Self {
            content: true,
            file_names: false,
            folder_names: false,
        }
    }
}

impl ReplaceParts {
    pub(in crate::app) fn names(&self) -> bool {
        self.file_names || self.folder_names
    }

    /// „Dateinamen“, „Ordnernamen“ or „Datei- und Ordnernamen“.
    pub(in crate::app) fn names_text(&self) -> &'static str {
        match (self.file_names, self.folder_names) {
            (true, true) => "Datei- und Ordnernamen",
            (false, true) => "Ordnernamen",
            _ => "Dateinamen",
        }
    }
}

/// One file or folder a run renamed (with a dry run: would rename); the
/// paths relative to the root as they were then (deeper entries come
/// first, so the folders above still have their old names).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct RenamedEntry {
    pub(in crate::app) rel_before: String,
    pub(in crate::app) rel_after: String,
    pub(in crate::app) folder: bool,
    pub(in crate::app) replacements: u64,
}

/// The last segment of a `/`-separated relative path.
fn last_segment(rel: &str) -> &str {
    rel.rsplit('/').next().unwrap_or(rel)
}

/// `rel` with the entry `before` renamed to `after` (the entry itself or
/// something below it); None when `rel` lies elsewhere.
pub(in crate::app) fn remap(rel: &str, before: &str, after: &str) -> Option<String> {
    if rel == before {
        return Some(after.to_string());
    }
    rel.strip_prefix(before)
        .filter(|rest| rest.starts_with('/'))
        .map(|rest| format!("{after}{rest}"))
}

impl RenamedEntry {
    /// `Ordner umbenannt: /p/Alt → Neu (1 Ersetzung)`.
    pub(in crate::app) fn label(&self, root: &str) -> String {
        format!(
            "{} umbenannt: {} → {} ({} {})",
            if self.folder { "Ordner" } else { "Datei" },
            join_path(root, &self.rel_before),
            last_segment(&self.rel_after),
            group_thousands(self.replacements),
            replacements_word(self.replacements)
        )
    }
}

pub(in crate::app) fn renames_word(count: u64) -> &'static str {
    if count == 1 {
        "Umbenennung"
    } else {
        "Umbenennungen"
    }
}

impl SearchRecord {
    /// Takes one update of a writing run into the record.
    pub(in crate::app) fn apply_replace_update(&mut self, update: ReplaceUpdate) {
        match update {
            ReplaceUpdate::File { rel, replacements } => {
                if let Some(info) = self.replace.as_mut() {
                    info.replacements += replacements;
                }
                match self.file_slot(&rel) {
                    Some(slot) => self.files[slot].hits += replacements,
                    None => self.push_file(FileHits {
                        rel,
                        size: 0,
                        mtime_ms: 0,
                        lines: Vec::new(),
                        hits: replacements,
                        expanded: false,
                    }),
                }
            }
            ReplaceUpdate::Skipped { rel, reason } => self.skipped.push((rel, reason)),
            ReplaceUpdate::Progress { files } => {
                self.progress.0 = files;
                if let Some(info) = self.replace.as_mut() {
                    info.files_searched = files;
                }
            }
            ReplaceUpdate::Renamed(entry) => {
                // The content comes first: a changed file's row follows its
                // new name (and the new names of its folders), so it opens.
                self.move_files(&entry.rel_before, &entry.rel_after);
                if let Some(info) = self.replace.as_mut() {
                    info.renames.push(entry);
                }
            }
        }
    }

    /// File rows at or below `before` move to `after`.
    fn move_files(&mut self, before: &str, after: &str) {
        let mut moved = false;
        for file in &mut self.files {
            if let Some(rel) = remap(&file.rel, before, after) {
                file.rel = rel;
                moved = true;
            }
        }
        if moved {
            self.reindex();
        }
    }

    /// The end of „Rückgängig“: renames turned back move the file rows back,
    /// the files and names it left join the skipped rows.
    pub(in crate::app) fn apply_undo(&mut self, result: Result<UndoOutcome, String>) {
        let state = match result {
            Ok(outcome) => {
                for (after, before) in &outcome.renames_undone {
                    self.move_files(after, before);
                }
                if let Some(info) = self.replace.as_mut() {
                    info.renames_undone += outcome.renames_undone.len() as u64;
                }
                if outcome.skipped.is_empty() {
                    UndoState::Done
                } else {
                    let count = outcome.skipped.len() as u64;
                    self.skipped.extend(
                        outcome
                            .skipped
                            .into_iter()
                            .map(|(rel, reason)| (rel, format!("nicht zurückgesetzt: {reason}"))),
                    );
                    UndoState::Partly(count)
                }
            }
            Err(error) => UndoState::Failed(error),
        };
        if let Some(info) = self.replace.as_mut() {
            info.undo = state;
        }
    }
}
