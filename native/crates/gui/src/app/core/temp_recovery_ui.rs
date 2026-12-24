use crate::app::delete_worker::DeleteReporter;
use crate::app::theme;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};
use super::prelude::*;
use super::*;

const RECOVERY_COUNT_TTL: Duration = Duration::from_secs(10);

#[derive(Default)]
struct RecoveryCountCache {
    result: Option<Result<usize, String>>,
    checked_at: Option<Instant>,
    loading: bool,
}

fn recovery_cache() -> &'static Mutex<RecoveryCountCache> {
    static CACHE: OnceLock<Mutex<RecoveryCountCache>> = OnceLock::new();
    CACHE.get_or_init(Mutex::default)
}

pub(in crate::app) fn invalidate_recovery_count_cache() {
    let mut cache = recovery_cache()
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    cache.checked_at = None;
}

fn poll_or_spawn_recovery_count(ctx: &egui::Context) -> (Option<Result<usize, String>>, bool) {
    let mut cache = recovery_cache()
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let stale = cache
        .checked_at
        .is_none_or(|at| at.elapsed() >= RECOVERY_COUNT_TTL);
    if !cache.loading && stale {
        cache.loading = true;
        let wake = ctx.clone();
        if let Err(error) = std::thread::Builder::new()
            .name("temp-recovery-count".into())
            .spawn(move || {
                let counted = recovery_session_count();
                {
                    let mut slot = recovery_cache()
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner);
                    slot.result = Some(counted.map_err(|error| error.to_string()));
                    slot.checked_at = Some(Instant::now());
                    slot.loading = false;
                }
                wake.request_repaint();
            })
        {
            cache.loading = false;
            cache.result = Some(Err(error.to_string()));
            cache.checked_at = Some(Instant::now());
        }
    }
    (cache.result.clone(), cache.loading)
}

impl App {
    pub(super) fn ui_temp_recovery(&mut self, ui: &mut egui::Ui) {
        ui.add_space(12.0);
        ui.label(
            RichText::new("REMOTE-WIEDERHERSTELLUNG")
                .small()
                .color(theme::muted(ui)),
        );
        let (cached, loading) = poll_or_spawn_recovery_count(ui.ctx());
        let count = match cached {
            Some(Ok(count)) => count,
            Some(Err(error)) => {
                ui.colored_label(
                    theme::danger(ui),
                    format!("Wiederherstellungsdaten konnten nicht geprüft werden: {error}"),
                );
                return;
            }
            None => {
                if loading {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.colored_label(
                            theme::muted(ui),
                            "Wiederherstellungsdaten werden geprüft …",
                        );
                    });
                }
                return;
            }
        };
        if count == 0 {
            ui.colored_label(theme::muted(ui), "Keine erhaltenen Sitzungen.");
            return;
        }
        ui.colored_label(
            theme::warning(ui),
            format!(
                "{count} Sitzung(en) mit lokalen Remote-Datei-Kopien unter {}.",
                temp_root().display()
            ),
        );
        ui.horizontal_wrapped(|ui| {
            if ui.small_button("Ordner öffnen").clicked() {
                open_local_path(&temp_root().to_string_lossy(), OpenMode::Default);
            }
            let can_clean = self.trash_rx.is_none() && self.trash_worker.is_none();
            if ui
                .add_enabled(
                    can_clean,
                    egui::Button::new("Wiederherstellungsdaten löschen…"),
                )
                .on_hover_text(
                    "Löscht nur erhaltene lokale Temp-Kopien; Remote-Dateien bleiben unverändert.",
                )
                .clicked()
                && confirm_yes_no(
                    "Wiederherstellungsdaten löschen",
                    &format!(
                        "{count} erhaltene Sitzung(en) endgültig löschen? Die Remote-Dateien werden nicht verändert."
                    ),
                )
            {
                self.start_temp_recovery_cleanup(count);
            }
        });
    }

    fn start_temp_recovery_cleanup(&mut self, estimated_sessions: usize) {
        let (tx, rx) = unbounded();
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = cancel.clone();
        let initial = DeleteProgress::new(
            DeleteKind::Permanent,
            DeleteOrigin::Recovery,
            estimated_sessions.max(1),
        );
        let worker_progress = initial.clone();
        let spawn = std::thread::Builder::new()
            .name("temp-recovery-cleanup".into())
            .spawn(move || {
                let plan = match recovery_delete_plan() {
                    Ok(plan) => plan,
                    Err(error) => {
                        let mut outcome =
                            DeleteOutcome::new(DeleteKind::Permanent, DeleteOrigin::Recovery, 1);
                        outcome.record_error(
                            temp_root().to_string_lossy().replace('\\', "/"),
                            format!("Wiederherstellungsdaten konnten nicht geplant werden: {error}"),
                        );
                        DeleteReporter::new(tx, worker_cancel, worker_progress).finish(outcome);
                        invalidate_recovery_count_cache();
                        return;
                    }
                };
                let attempted = plan.discovered;
                let retained = plan.directories.len();
                let mut outcome =
                    DeleteOutcome::new(DeleteKind::Permanent, DeleteOrigin::Recovery, attempted);
                let mut reporter = DeleteReporter::new(
                    tx,
                    worker_cancel.clone(),
                    DeleteProgress::new(DeleteKind::Permanent, DeleteOrigin::Recovery, attempted),
                );
                for directory in plan.directories {
                    let display = directory.to_string_lossy().replace('\\', "/");
                    if worker_cancel.load(Ordering::Acquire)
                        || !reporter.begin_target(&display, DeletePhase::Planning)
                    {
                        outcome.canceled = true;
                        break;
                    }
                    let result = remove_recovery_session_controlled(
                        &directory,
                        &worker_cancel,
                        |progress| reporter.recursive_progress(progress),
                    );
                    match result {
                        Ok(report)
                            if report.status == crate::vfs::RecursiveDeleteStatus::Complete =>
                        {
                            outcome.entries_planned =
                                outcome.entries_planned.saturating_add(report.planned);
                            outcome.entries_deleted =
                                outcome.entries_deleted.saturating_add(report.removed);
                            outcome.record_success(display);
                            reporter.finish_target(true, false);
                        }
                        Ok(report) => {
                            outcome.entries_planned =
                                outcome.entries_planned.saturating_add(report.planned);
                            outcome.entries_deleted =
                                outcome.entries_deleted.saturating_add(report.removed);
                            outcome.processed = outcome.processed.saturating_add(1);
                            outcome.partial_mutation |= report.removed > 0;
                            outcome.canceled = true;
                            reporter.finish_target(false, false);
                            break;
                        }
                        Err(failure) => {
                            outcome.entries_planned =
                                outcome.entries_planned.saturating_add(failure.planned);
                            outcome.entries_deleted =
                                outcome.entries_deleted.saturating_add(failure.removed);
                            outcome.partial_mutation |= failure.removed > 0;
                            outcome.record_error(display, failure.error.to_string());
                            reporter.finish_target(false, false);
                        }
                    }
                }
                if worker_cancel.load(Ordering::Acquire) && outcome.processed < outcome.attempted {
                    outcome.canceled = true;
                }
                if retained < attempted && !outcome.canceled {
                    outcome.record_aux_error(
                        "Wiederherstellungslimit".to_string(),
                        format!(
                            "{} Sitzungen blieben wegen des Limits unverarbeitet",
                            attempted - retained
                        ),
                    );
                }
                invalidate_recovery_count_cache();
                reporter.finish(outcome);
            });
        self.install_delete_worker(spawn, rx, cancel, initial, DeleteOrigin::Recovery);
    }
}
