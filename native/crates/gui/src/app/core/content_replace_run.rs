//! A running „In Dateien ersetzen“ and its „Rückgängig“ on background
//! threads (plan docs/plaene/2026-11-28-ersetzen-masken-shell, part C „Wo
//! ersetzt wird“, „Sicherung“): `vfs::content_replace` searches where the
//! files lie and writes each file through the backend of the place (stage +
//! `promote_staged`, the file checked unchanged first, the original backed
//! up before); a dry run only counts. After the content the names follow
//! when the job asks for them (plan docs/plaene/2026-11-29-namen-sperre-mcp,
//! D2): renamed through the backend, deepest first, each read back. This
//! file is the one place of the desktop app that speaks the core's
//! replacement types.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crossbeam_channel::{Receiver, TryRecvError};

use crate::agent_proto::{
    HitRef, ReplaceEvent, ReplaceRequest, ReplaceSelection, ReplaceSummary, ReplaceTargets,
};
use crate::vfs::{ReplaceJournal, UndoSummary};

use super::content_replace_results::{JobSelection, RenamedEntry, ReplaceJob};
use super::TextPlace;

/// What a run reports to the surface, in the surface's terms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) enum ReplaceUpdate {
    /// A file with `replacements` places (changed, or to change in a dry run).
    File { rel: String, replacements: u64 },
    /// A file left unchanged, or a file or folder that kept its name, with
    /// the German reason.
    Skipped { rel: String, reason: String },
    /// Files searched so far.
    Progress { files: u64 },
    /// A file or folder renamed and read back (a dry run: to rename).
    Renamed(RenamedEntry),
}

/// The totals of a finished run.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct RunTotals {
    pub(in crate::app) files_searched: u64,
    pub(in crate::app) files_changed: u64,
    pub(in crate::app) replacements: u64,
    pub(in crate::app) skipped: u64,
    /// Files and folders renamed (a dry run: to rename).
    pub(in crate::app) names_changed: u64,
    /// The journal entry „Rückgängig“ restores (None: nothing was backed up).
    pub(in crate::app) undo_id: Option<String>,
    /// Ended early by „Abbrechen“; the files written before stay written
    /// and restorable.
    pub(in crate::app) canceled: bool,
}

fn totals(summary: ReplaceSummary) -> RunTotals {
    RunTotals {
        files_searched: summary.files_searched,
        files_changed: summary.files_changed,
        replacements: summary.replacements,
        skipped: summary.skipped,
        names_changed: summary.names_changed,
        undo_id: summary.undo_id,
        canceled: summary.canceled,
    }
}

pub(in crate::app) fn update(event: ReplaceEvent) -> Option<ReplaceUpdate> {
    Some(match event {
        ReplaceEvent::File {
            rel, replacements, ..
        } => ReplaceUpdate::File { rel, replacements },
        ReplaceEvent::Skipped { rel, reason } => ReplaceUpdate::Skipped {
            rel,
            reason: reason.message(),
        },
        ReplaceEvent::Progress { files_searched, .. } => ReplaceUpdate::Progress {
            files: files_searched,
        },
        ReplaceEvent::Renamed {
            rel_before,
            rel_after,
            folder,
            replacements,
        } => ReplaceUpdate::Renamed(RenamedEntry {
            rel_before,
            rel_after,
            folder,
            replacements,
        }),
        // The places of a dry run are counted from its file events; the
        // surface shows no before/after text.
        ReplaceEvent::Preview { .. } => return None,
    })
}

/// The core's request of `job`.
pub(in crate::app) fn request(job: &ReplaceJob, dry_run: bool) -> ReplaceRequest {
    let selection = match &job.selection {
        JobSelection::All => ReplaceSelection::All,
        JobSelection::Hits(hits) => ReplaceSelection::Hits(
            hits.iter()
                .map(|hit| HitRef {
                    rel: hit.rel.clone(),
                    line: hit.line,
                    ranges: hit.ranges.clone(),
                    size: hit.size,
                    mtime_ms: hit.mtime_ms,
                })
                .collect(),
        ),
    };
    // Names only over the whole folder (the core takes them only there).
    let parts = job.effective_parts();
    ReplaceRequest {
        query: job.query.clone(),
        replacement: job.replacement.clone(),
        selection,
        dry_run,
        targets: ReplaceTargets {
            content: parts.content,
            file_names: parts.file_names,
            folder_names: parts.folder_names,
        },
    }
}

/// Updates taken from one run per frame (the rest follows next frame).
const UPDATES_PER_FRAME: usize = 4096;

pub(in crate::app) struct ReplaceRun {
    /// The record the run fills (0 for the dry run of the confirmation).
    pub(in crate::app) id: u64,
    updates: Receiver<ReplaceUpdate>,
    done: Receiver<Result<RunTotals, String>>,
    cancel: Arc<AtomicBool>,
    preview_worker: Option<std::thread::JoinHandle<()>>,
    finished: Option<Result<RunTotals, String>>,
}

pub(in crate::app) type TrackedWriteWorker = (std::thread::JoinHandle<()>, Arc<AtomicBool>);

impl ReplaceRun {
    /// Starts `job` (a dry run only counts); `Err` when the thread cannot start.
    /// Writing runs return their `(JoinHandle, cancel)` for `SyncExitGate` tracking.
    pub(in crate::app) fn start(
        id: u64,
        job: &ReplaceJob,
        dry_run: bool,
    ) -> Result<(Self, Option<TrackedWriteWorker>), String> {
        let (update_tx, updates) = crossbeam_channel::unbounded();
        let (done_tx, done) = crossbeam_channel::bounded(1);
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let backend = job.place.backend_for(&job.root);
        let root = job.root.clone();
        let location = job.place.location(&job.root);
        let request = request(job, dry_run);
        let handle = std::thread::Builder::new()
            .name("content-replace".into())
            .spawn(move || {
                let emit = |event: ReplaceEvent| match update(event) {
                    Some(update) => update_tx.send(update).is_ok(),
                    None => true,
                };
                let result = crate::vfs::content_replace(
                    backend.as_ref(),
                    &root,
                    &request,
                    &location,
                    &emit,
                    flag.as_ref(),
                )
                .map(totals)
                .map_err(|error| error.to_string());
                let _ = done_tx.send(result);
            })
            .map_err(|error| format!("Das Ersetzen konnte nicht starten: {error}"))?;
        let (preview_worker, tracked) = if dry_run {
            (Some(handle), None)
        } else {
            (None, Some((handle, cancel.clone())))
        };
        Ok((
            Self {
                id,
                updates,
                done,
                cancel,
                preview_worker,
                finished: None,
            },
            tracked,
        ))
    }

    pub(in crate::app) fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    pub(in crate::app) fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    /// Waiting updates, and the end once every update was taken.
    pub(in crate::app) fn poll(
        &mut self,
    ) -> (Vec<ReplaceUpdate>, Option<Result<RunTotals, String>>) {
        if self.finished.is_none() {
            match self.done.try_recv() {
                Ok(result) => self.finished = Some(result),
                Err(TryRecvError::Disconnected) => {
                    self.finished = Some(Err("Das Ersetzen wurde unerwartet beendet.".to_string()))
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        let updates: Vec<ReplaceUpdate> = self.updates.try_iter().take(UPDATES_PER_FRAME).collect();
        if !self.updates.is_empty() {
            return (updates, None);
        }
        let end = self.finished.take();
        if end.is_some()
            && self
                .preview_worker
                .as_ref()
                .is_some_and(|w| w.is_finished())
        {
            if let Some(worker) = self.preview_worker.take() {
                let _ = worker.join();
            }
        }
        (updates, end)
    }
}

impl Drop for ReplaceRun {
    fn drop(&mut self) {
        self.cancel();
        if self
            .preview_worker
            .as_ref()
            .is_some_and(|w| w.is_finished())
        {
            if let Some(worker) = self.preview_worker.take() {
                let _ = worker.join();
            }
        }
    }
}

/// What „Rückgängig“ did, in the surface's terms.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct UndoOutcome {
    /// (relative path, German reason) of the files and names left as they are.
    pub(in crate::app) skipped: Vec<(String, String)>,
    /// Renames turned back, in that order: (path after the rename, path
    /// before it), relative to the root.
    pub(in crate::app) renames_undone: Vec<(String, String)>,
}

impl From<UndoSummary> for UndoOutcome {
    fn from(summary: UndoSummary) -> Self {
        Self {
            skipped: summary.skipped,
            renames_undone: summary.renames_undone,
        }
    }
}

/// „Rückgängig“ of one record: the journal turns the renames of its run
/// back (last first) and restores the backups of its files.
pub(in crate::app) struct UndoRun {
    pub(in crate::app) search: u64,
    done: Receiver<Result<UndoOutcome, String>>,
}

impl UndoRun {
    /// Restores the run `undo_id` below `root` of `place` (the backend of
    /// the run; another location names a place this window is not
    /// connected to).
    pub(in crate::app) fn start(
        search: u64,
        place: &TextPlace,
        root: &str,
        undo_id: String,
    ) -> Result<(Self, TrackedWriteWorker), String> {
        let (done_tx, done) = crossbeam_channel::bounded(1);
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let backend = place.backend_for(root);
        let location = place.location(root);
        let handle = std::thread::Builder::new()
            .name("content-replace-undo".into())
            .spawn(move || {
                if flag.load(Ordering::Acquire) {
                    let _ = done_tx.send(Err("Rückgängig wurde vor Beginn abgebrochen.".into()));
                    return;
                }
                let resolve = |wanted: &str| -> crate::vfs::VfsResult<crate::vfs::BackendHandle> {
                    if wanted == location {
                        Ok(backend.clone())
                    } else {
                        Err(std::io::Error::new(
                            std::io::ErrorKind::NotFound,
                            format!("Das Ziel {wanted} ist in diesem Fenster nicht verbunden."),
                        ))
                    }
                };
                let result = ReplaceJournal::open_default()
                    .and_then(|journal| journal.undo(&undo_id, &resolve))
                    .map(UndoOutcome::from)
                    .map_err(|error| error.to_string());
                let _ = done_tx.send(result);
            })
            .map_err(|error| format!("Rückgängig konnte nicht starten: {error}"))?;
        Ok((Self { search, done }, (handle, cancel)))
    }

    /// The end of the restore, once it is there: the renames it turned back
    /// and the files and names it left (changed since the run).
    pub(in crate::app) fn poll(&self) -> Option<Result<UndoOutcome, String>> {
        match self.done.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Disconnected) => {
                Some(Err("Rückgängig wurde unerwartet beendet.".to_string()))
            }
            Err(TryRecvError::Empty) => None,
        }
    }
}
