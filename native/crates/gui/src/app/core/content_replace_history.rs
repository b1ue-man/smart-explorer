//! „Ersetzen-Verlauf“ of „In Dateien ersetzen“ on the desktop (plan
//! docs/plaene/2026-11-28-ersetzen-masken-shell, part E, R3): the runs of
//! the replace journal, newest first, each with what it replaced, its state
//! and the bytes its encrypted originals take, the journal's total, and per
//! run „Rückgängig“ (the files unchanged since get their original back) and
//! „Verwerfen“ (the run and its backups are deleted). Reading and changing
//! the journal run on background threads. A run of this computer restores
//! through a local backend; a run of a remote place only while this window
//! is connected to that place. A run with renames (plan
//! docs/plaene/2026-11-29-namen-sperre-mcp, D2) names their number, and
//! „Rückgängig“ reports the renames it turned back.
use std::sync::atomic::{AtomicBool, Ordering};
use crossbeam_channel::TryRecvError;

use crate::agent_proto::ReplaceSkip;
use crate::app::prelude::*;
use crate::app::text_tools::TextPlace;
use crate::vfs::{BackendHandle, ReplaceJournal, ReplaceRun, ReplaceRunState};

/// The journal as the window lists it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct HistoryList {
    pub(in crate::app) runs: Vec<ReplaceRun>,
    /// Bytes of the whole journal.
    pub(in crate::app) total: u64,
}

enum Listing {
    Loading(Receiver<Result<HistoryList, String>>),
    Ready(HistoryList),
    Failed(String),
}

/// What a button of a run asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
enum RunAction {
    Undo(String),
    Discard(String),
}

/// The window's state; closed by default.
#[derive(Default)]
pub(in crate::app) struct ReplaceHistory {
    pub(in crate::app) open: bool,
    /// The place of the active tab when the window opened.
    place: TextPlace,
    listing: Option<Listing>,
    /// The running „Rückgängig“ or „Verwerfen“ and its outcome text.
    busy: Option<Receiver<Result<String, String>>>,
    notice: Option<Result<String, String>>,
    /// Newly spawned mutating workers waiting to be registered with `SyncExitGate`.
    spawned_workers: Vec<(std::thread::JoinHandle<()>, Arc<AtomicBool>)>,
}

/// `2026-11-28 14:03 – „foo“ → „bar“: 3 Stellen in 2 Dateien, angewendet,
/// 1,2 MiB` (the state in German); a run with renames adds `, 2
/// Umbenennungen` after the files.
pub(in crate::app) fn history_line(run: &ReplaceRun) -> String {
    if run.state == ReplaceRunState::Unreadable {
        return format!(
            "{} – nicht lesbar (anderer Schlüssel oder beschädigt), {}",
            run.id,
            ReplaceSkip::size_text(run.bytes)
        );
    }
    let places = if run.replacements == 1 {
        "Stelle"
    } else {
        "Stellen"
    };
    let names = if run.names_changed == 0 {
        String::new()
    } else {
        format!(
            ", {} {}",
            group_thousands(run.names_changed),
            renames_word(run.names_changed)
        )
    };
    format!(
        "{} – „{}“ → „{}“ in {}: {} {places} in {} {}{names}, {}, {}",
        format_date(run.created_ms),
        run.pattern,
        run.replacement,
        run.location,
        group_thousands(run.replacements),
        group_thousands(run.files_changed),
        files_word(run.files_changed),
        state_text(run.state),
        ReplaceSkip::size_text(run.bytes)
    )
}

fn renames_word(count: u64) -> &'static str {
    crate::app::text_tools::content_replace_results::renames_word(count)
}

/// The notice after „Rückgängig“ of the run `id`: restored files, renames
/// turned back (each `neu → alt`), and what it left with the reason (at
/// most 20 lines each).
pub(in crate::app) fn undo_text(id: &str, summary: &crate::vfs::UndoSummary) -> String {
    let renamed = if summary.renames_undone.is_empty() {
        String::new()
    } else {
        format!(
            " {} {} zurückgenommen,",
            summary.renames_undone.len(),
            renames_word(summary.renames_undone.len() as u64)
        )
    };
    let mut text = format!(
        "Rückgängig {id}: {} wiederhergestellt,{renamed} {} unverändert gelassen.",
        summary.restored.len(),
        summary.skipped.len()
    );
    for (after, before) in summary.renames_undone.iter().take(20) {
        text.push_str(&format!("\n{after} → {before}"));
    }
    for (rel, reason) in summary.skipped.iter().take(20) {
        text.push_str(&format!("\n{rel} – {reason}"));
    }
    text
}

fn group_thousands(value: u64) -> String {
    crate::app::content_search_results::group_thousands(value)
}

fn files_word(count: u64) -> &'static str {
    crate::app::content_search_results::files_word(count)
}

fn state_text(state: ReplaceRunState) -> &'static str {
    match state {
        ReplaceRunState::Running => "unvollständig (läuft oder abgebrochen)",
        ReplaceRunState::Applied => "angewendet",
        ReplaceRunState::PartlyUndone => "teilweise rückgängig gemacht",
        ReplaceRunState::Undone => "rückgängig gemacht",
        ReplaceRunState::Unreadable => "nicht lesbar",
    }
}

/// `3 Läufe, 4,5 MiB insgesamt`.
pub(in crate::app) fn total_line(list: &HistoryList) -> String {
    let runs = list.runs.len() as u64;
    format!(
        "{} {}, {} insgesamt",
        group_thousands(runs),
        if runs == 1 { "Lauf" } else { "Läufe" },
        ReplaceSkip::size_text(list.total)
    )
}

/// The backend `run` restores through from a window on `place`: this
/// computer's files locally, a remote place only when it is `place`.
pub(in crate::app) fn resolve_for(
    place: &TextPlace,
    run: &ReplaceRun,
) -> Result<BackendHandle, String> {
    let remote = run.location.contains("://") || run.location.starts_with('@');
    if !remote {
        return Ok(Arc::new(crate::vfs::LocalBackend::new(&run.root)));
    }
    match &place.backend {
        Some(backend) if place.location(&run.root) == run.location => Ok(backend.clone()),
        _ => Err(format!(
            "Das Ziel {} ist in diesem Fenster nicht verbunden.",
            run.location
        )),
    }
}

/// The runs and the total of `journal`.
pub(in crate::app) fn list_of(journal: &ReplaceJournal) -> Result<HistoryList, String> {
    let runs = journal.history().map_err(|error| error.to_string())?;
    Ok(HistoryList {
        runs,
        total: journal.total_bytes(),
    })
}

fn background<T: Send + 'static>(
    name: &str,
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Receiver<Result<T, String>> {
    let (done, receiver) = crossbeam_channel::bounded(1);
    let started = std::thread::Builder::new()
        .name(name.into())
        .spawn(move || {
            let _ = done.send(work());
        });
    if let Err(error) = started {
        let (failed, receiver) = crossbeam_channel::bounded(1);
        let _ = failed.send(Err(format!("konnte nicht starten: {error}")));
        return receiver;
    }
    receiver
}

fn background_tracked(
    name: &str,
    work: impl FnOnce(&AtomicBool) -> Result<String, String> + Send + 'static,
) -> (
    Receiver<Result<String, String>>,
    Option<(std::thread::JoinHandle<()>, Arc<AtomicBool>)>,
) {
    let (done, receiver) = crossbeam_channel::bounded(1);
    let cancel = Arc::new(AtomicBool::new(false));
    let flag = cancel.clone();
    let started = std::thread::Builder::new()
        .name(name.into())
        .spawn(move || {
            let _ = done.send(work(&flag));
        });
    match started {
        Ok(handle) => (receiver, Some((handle, cancel))),
        Err(error) => {
            let (failed, receiver) = crossbeam_channel::bounded(1);
            let _ = failed.send(Err(format!("konnte nicht starten: {error}")));
            (receiver, None)
        }
    }
}

impl ReplaceHistory {
    pub(in crate::app) fn has_spawned_workers(&self) -> bool {
        !self.spawned_workers.is_empty()
    }

    pub(in crate::app) fn take_spawned_workers(
        &mut self,
    ) -> Vec<(std::thread::JoinHandle<()>, Arc<AtomicBool>)> {
        std::mem::take(&mut self.spawned_workers)
    }

    /// Opens the window for the place of the active tab and reads the journal.
    pub(in crate::app) fn open(&mut self, place: TextPlace) {
        self.open = true;
        self.place = place;
        self.notice = None;
        self.reload();
    }

    fn reload(&mut self) {
        self.listing = Some(Listing::Loading(background("replace-history", || {
            ReplaceJournal::open_default()
                .map_err(|error| error.to_string())
                .and_then(|journal| list_of(&journal))
        })));
    }

    /// Reading or changing the journal is going on.
    pub(in crate::app) fn running(&self) -> bool {
        self.busy.is_some() || matches!(self.listing, Some(Listing::Loading(_)))
    }

    /// Takes finished background work; a finished action reads the list again.
    pub(in crate::app) fn poll(&mut self) {
        if let Some(Listing::Loading(receiver)) = &self.listing {
            match receiver.try_recv() {
                Ok(Ok(list)) => self.listing = Some(Listing::Ready(list)),
                Ok(Err(error)) => self.listing = Some(Listing::Failed(error)),
                Err(TryRecvError::Disconnected) => {
                    self.listing = Some(Listing::Failed("Lesen abgebrochen".into()))
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        let Some(receiver) = &self.busy else {
            return;
        };
        let outcome = match receiver.try_recv() {
            Ok(outcome) => outcome,
            Err(TryRecvError::Disconnected) => Err("unerwartet beendet".to_string()),
            Err(TryRecvError::Empty) => return,
        };
        self.busy = None;
        self.notice = Some(outcome);
        self.reload();
    }

    fn act(&mut self, action: RunAction) {
        let Some(Listing::Ready(list)) = &self.listing else {
            return;
        };
        match action {
            RunAction::Discard(id) => {
                let (rx, worker) = background_tracked("replace-discard", move |cancel| {
                    if cancel.load(Ordering::Acquire) {
                        return Err(format!("Verwerfen {id}: vor Beginn abgebrochen."));
                    }
                    let freed = ReplaceJournal::open_default()
                        .and_then(|journal| journal.discard(&id))
                        .map_err(|error| format!("Verwerfen {id}: {error}"))?;
                    Ok(format!(
                        "Lauf {id} verworfen, {} freigegeben.",
                        ReplaceSkip::size_text(freed)
                    ))
                });
                if let Some(tracked) = worker {
                    self.spawned_workers.push(tracked);
                }
                self.busy = Some(rx);
            }
            RunAction::Undo(id) => {
                let Some(run) = list.runs.iter().find(|run| run.id == id) else {
                    return;
                };
                let backend = match resolve_for(&self.place, run) {
                    Ok(backend) => backend,
                    Err(error) => {
                        self.notice = Some(Err(error));
                        return;
                    }
                };
                let (rx, worker) = background_tracked("replace-history-undo", move |cancel| {
                    if cancel.load(Ordering::Acquire) {
                        return Err(format!("Rückgängig {id}: vor Beginn abgebrochen."));
                    }
                    let resolve =
                        |_: &str| -> crate::vfs::VfsResult<BackendHandle> { Ok(backend.clone()) };
                    let summary = ReplaceJournal::open_default()
                        .and_then(|journal| journal.undo(&id, &resolve))
                        .map_err(|error| format!("Rückgängig {id}: {error}"))?;
                    Ok(undo_text(&id, &summary))
                });
                if let Some(tracked) = worker {
                    self.spawned_workers.push(tracked);
                }
                self.busy = Some(rx);
            }
        }
    }

    /// The window, while it is open.
    pub(in crate::app) fn show(&mut self, ctx: &egui::Context) {
        if !self.open {
            return;
        }
        let mut open = true;
        let mut action = None;
        let mut reload = false;
        egui::Window::new("Ersetzen-Verlauf")
            .id(egui::Id::new("content_search.replace_history"))
            .open(&mut open)
            .collapsible(false)
            .default_width(640.0)
            .show(ctx, |ui| {
                (action, reload) = self.ui(ui);
            });
        if !open {
            self.open = false;
        }
        if reload && self.busy.is_none() {
            self.reload();
        }
        if let Some(action) = action {
            self.act(action);
        }
    }

    fn ui(&self, ui: &mut egui::Ui) -> (Option<RunAction>, bool) {
        let mut action = None;
        let busy = self.running();
        match &self.listing {
            None | Some(Listing::Loading(_)) => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Ersetzungsjournal wird gelesen …");
                });
            }
            Some(Listing::Failed(error)) => {
                ui.colored_label(crate::app::theme::danger(ui), error.as_str());
            }
            Some(Listing::Ready(list)) => {
                ui.strong(total_line(list));
                if list.runs.is_empty() {
                    ui.label("Keine gesicherten Ersetzungen.");
                }
                egui::ScrollArea::vertical()
                    .max_height(360.0)
                    .show(ui, |ui| {
                        for run in &list.runs {
                            ui.separator();
                            ui.label(history_line(run));
                            ui.horizontal(|ui| {
                                let undoable = matches!(
                                    run.state,
                                    ReplaceRunState::Applied
                                        | ReplaceRunState::PartlyUndone
                                        | ReplaceRunState::Running
                                );
                                if ui
                                    .add_enabled(!busy && undoable, egui::Button::new("Rückgängig"))
                                    .clicked()
                                {
                                    action = Some(RunAction::Undo(run.id.clone()));
                                }
                                if ui
                                    .add_enabled(!busy, egui::Button::new("Verwerfen"))
                                    .on_hover_text("Löscht den Lauf mit seinen Sicherungen; danach gibt es kein Rückgängig.")
                                    .clicked()
                                {
                                    action = Some(RunAction::Discard(run.id.clone()));
                                }
                            });
                        }
                    });
            }
        }
        match &self.notice {
            Some(Ok(text)) => {
                ui.label(text.as_str());
            }
            Some(Err(error)) => {
                ui.colored_label(crate::app::theme::danger(ui), error.as_str());
            }
            None => {}
        }
        let reload = ui
            .add_enabled(!busy, egui::Button::new("Aktualisieren"))
            .clicked();
        (action, reload)
    }
}

#[cfg(test)]
#[path = "content_replace_history_tests.rs"]
mod tests;
