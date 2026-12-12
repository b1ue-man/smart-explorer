//! The course of one project run under the project lock (plan C5 „Lauf
//! mit Konfliktliste und Läuferkennung“): own order → member gate → marks
//! → run mark → attempt → member state again → conflicts.
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::Arc;

use super::job::{admit, attempt, persist_as, AttemptWith};
use super::job_project::{
    label_of, own_order_text, Heartbeat, OwnHeartbeat, ProjectRunContext, ProjectRunReport, RunKind,
};
use crate::project::pair_gate::{self, Gate};
use crate::project::{ConflictRecord, Env, ProjectRecord};
use crate::syncjobs::{AttemptOutcome, FailureKind, JobError, JobResult, Runner, SyncJob};

pub(super) fn run_locked(
    env: &Env,
    record: &ProjectRecord,
    job: &SyncJob,
    context: ProjectRunContext,
    cancel: &AtomicBool,
    progress: Arc<AtomicI64>,
) -> ProjectRunReport {
    let mut report = ProjectRunReport::new(job, RunKind::Skipped, "");
    if !record.is_hub() {
        report.text = "nur das Hauptgerät gleicht ab".into();
        return report;
    }
    if let Some(reason) = crate::partner::held_reason(job) {
        report.text = reason;
        return report;
    }
    let work = match env.store.work_file(&record.id) {
        Ok(work) => work,
        Err(error) => return failed(report, error),
    };
    if let Some(text) = own_order_text(&work.state) {
        report.kind = RunKind::Frozen;
        report.text = text;
        return report;
    }
    let (setups, index, lock_id) = match pair_gate::setup_of(record, job) {
        Ok(found) => found,
        Err(error) => {
            report.text = error;
            return report;
        }
    };
    let setup = &setups[index];
    report.device_id = setup.device_id.clone();
    report.folder = setup.folder.clone();
    if let Err(error) = env.store.update_work(&record.id, |work| {
        work.lock_ids.insert(job.id.clone(), lock_id.clone());
        Ok(())
    }) {
        return failed(report, error);
    }
    let remember = context.runner == crate::syncjobs::Runner::Daemon;
    match pair_gate::member_gate(env, record, &setups, setup, &lock_id, remember, cancel) {
        Gate::Run => {}
        Gate::Frozen(text) => {
            report.kind = RunKind::Frozen;
            report.text = text;
            return report;
        }
        Gate::Unreadable(text) => {
            report.kind = RunKind::Unreadable;
            report.text = text;
            return report;
        }
        Gate::Left => {
            report.text = format!(
                "{} hat das Projekt verlassen",
                label_of(record, &setup.device_id)
            );
            return report;
        }
    }
    if let Ok(marks) = crate::bisync::freeze_marks::reasons(&lock_id) {
        if let Some(mark) = marks.first() {
            report.kind = RunKind::Frozen;
            report.text = mark.refusal().to_string();
            return report;
        }
    }
    // A confirmation for other sides refuses before the run mark, so the
    // setup is not held as running (G1 R4-B-01).
    if context
        .confirmed
        .as_ref()
        .is_some_and(|c| c.source != job.source || c.target != job.target)
    {
        return failed(
            report,
            "Ungültige Bestätigung: Setup wurde umgestellt; Quelle und Ziel erneut prüfen.".into(),
        );
    }
    let state = match admit(job, context.runner, context.cause, context.started) {
        Ok(Some(state)) => state,
        Ok(None) => {
            report.kind = RunKind::Busy;
            report.text = "Setup läuft bereits".into();
            return report;
        }
        Err(error) => return failed(report, format!("Laufzustand: {error}")),
    };
    let _alive = (context.heartbeat == Heartbeat::Own)
        .then(|| OwnHeartbeat::start(&job.id, context.runner, context.started));
    if let Some(confirmation) = &context.confirmed {
        if let Err(error) = crate::syncjobs::confirm_block(&job.id, &confirmation.kind) {
            // As the desktop's claimed run: the failure is recorded, which
            // also clears this run's mark.
            let text = error.to_string();
            let (outcome, result) = failed_attempt(FailureKind::Internal, text.clone());
            persist_as(
                job,
                context.runner,
                context.started,
                context.cause,
                outcome,
                result,
            );
            return failed(report, text);
        }
    }
    let state = if context.confirmed.is_some() {
        crate::syncjobs::update_job_state(&job.id, |_| {}).unwrap_or(state)
    } else {
        state
    };
    let with = AttemptWith {
        runner: context.runner,
        lock_wait: Some(context.lock_wait),
    };
    let mut out = None;
    let (outcome, result) =
        guarded(|| attempt(job, &state, cancel, context.cause, progress, with, &mut out));
    let (outcome, stored) = record_attempt(
        outcome,
        &result,
        context.runner,
        |outcome, result| {
            persist_as(
                job,
                context.runner,
                context.started,
                context.cause,
                outcome,
                result,
            )
        },
        || {
            super::own_writes::succeeded(&job.id, context.started);
        },
    );
    report.kind = match &outcome {
        AttemptOutcome::Success | AttemptOutcome::Blocked(_) => RunKind::Ran,
        AttemptOutcome::Cancelled if out.as_ref().is_some_and(|o| o.frozen.is_some()) => {
            RunKind::Frozen
        }
        AttemptOutcome::Cancelled if out.as_ref().is_some_and(|o| o.busy) => RunKind::Busy,
        AttemptOutcome::Cancelled => RunKind::Skipped,
        _ => RunKind::Failed,
    };
    report.text = if stored {
        result.note.clone()
    } else {
        format!("{} (Ergebnis nicht gespeichert)", result.note)
    };
    report.to_member = result.a_to_b;
    report.to_hub = result.b_to_a;
    report.deleted = result.deleted;
    report.errors = result.errors;
    if let Some(out) = &out {
        report.blocked = out.blocked.as_ref().map(|block| {
            format!(
                "Sicherheitsstopp: {} – den Nutzer bitten (`project wait`), ihn im Fenster „Sync-Setups“ zu bestätigen",
                block.message()
            )
        });
        report.conflicts = conflicts_of(record, job, setup, out);
        report.engine_conflicts = out.conflicts.clone();
        report.state_key = out.state.clone();
    }
    report.outcome = Some(outcome);
    // C4 Schritt 5: the member may have frozen meanwhile.
    let reader = pair_gate::Reader::Run { remember };
    if let Ok(read) = pair_gate::read_member(env, record, &setups, &setup.device_id, reader) {
        if read.seen.frozen {
            pair_gate::answer_frozen(env, record, &read.seen, &lock_id, cancel);
        }
    }
    if out.as_ref().is_some_and(|o| o.state.is_some()) && !cancel.load(Ordering::Acquire) {
        if let Err(error) = pair_gate::record_conflicts(
            env,
            record,
            &setup.device_id,
            &setup.folder,
            &report.conflicts,
        ) {
            report.text = format!("{}; Konfliktliste nicht gespeichert: {error}", report.text);
        }
    }
    if let Some(out) = out {
        report.run.set(out);
    }
    report
}

/// Records the attempt through `persist` (`persist_as`) and returns the
/// outcome the run reports with whether its result was stored: an
/// unstored result fails ([`recorded_outcome`]), and only a stored success
/// of the service calls `mark_own_writes` (`own_writes::succeeded`); only a
/// success lets `run_from_daemon` write `last_verify` (R2-B-04).
fn record_attempt(
    outcome: AttemptOutcome,
    result: &JobResult,
    runner: Runner,
    persist: impl FnOnce(AttemptOutcome, JobResult) -> bool,
    mark_own_writes: impl FnOnce(),
) -> (AttemptOutcome, bool) {
    let stored = persist(outcome.clone(), result.clone());
    let outcome = recorded_outcome(outcome, stored);
    if outcome == AttemptOutcome::Success && runner == Runner::Daemon {
        mark_own_writes();
    }
    (outcome, stored)
}

/// The attempt's outcome after recording it: a result that could not be
/// stored makes the run fail like `run_for` (`job.rs`), so neither
/// `own_writes::succeeded` nor `last_verify` follows (R2-B-04).
fn recorded_outcome(outcome: AttemptOutcome, stored: bool) -> AttemptOutcome {
    if stored {
        return outcome;
    }
    AttemptOutcome::Failed(JobError {
        kind: FailureKind::Internal,
        message: "Ergebnis konnte nicht sicher gespeichert werden; erledigte Dateien bleiben in der Sync-Basis.".into(),
    })
}

/// The attempt with a panic recorded as a failed attempt like the desktop
/// worker's (`sync_manual_run.rs`), so the claimed run state gets a result
/// (Tor 2 R4-N-12).
fn guarded(run: impl FnOnce() -> (AttemptOutcome, JobResult)) -> (AttemptOutcome, JobResult) {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)).unwrap_or_else(|_| {
        failed_attempt(
            FailureKind::Internal,
            "Lauf ohne verlässliches Ergebnis beendet (interner Fehler)".to_owned(),
        )
    })
}

/// A failed attempt with `message` as its error and result note.
fn failed_attempt(kind: FailureKind, message: String) -> (AttemptOutcome, JobResult) {
    (
        AttemptOutcome::Failed(JobError {
            kind,
            message: message.clone(),
        }),
        JobResult {
            when: super::state::now_secs(),
            errors: 1,
            note: message,
            ..Default::default()
        },
    )
}

fn failed(mut report: ProjectRunReport, text: String) -> ProjectRunReport {
    report.kind = RunKind::Failed;
    report.text = text;
    report
}

/// The pair's open conflicts after the run, with the interrupted merges
/// the engine no longer reports (C5 „Unterbrochenes both“, B5-06).
fn conflicts_of(
    record: &ProjectRecord,
    job: &SyncJob,
    setup: &crate::project::jobs::WantedSetup,
    out: &crate::bisync::Outcome,
) -> Vec<ConflictRecord> {
    let label = label_of(record, &setup.device_id);
    let mut records: Vec<ConflictRecord> = out
        .conflicts
        .iter()
        .map(|conflict| {
            pair_gate::conflict_record(conflict, &setup.folder, &setup.device_id, &label, None)
        })
        .collect();
    let Some(key) = &out.state else {
        return records;
    };
    let pending = (|| -> Result<Vec<ConflictRecord>, String> {
        let (a, root_a) = crate::connect::resolve_endpoint(&job.source)?;
        let (b, root_b) = crate::connect::resolve_endpoint(&job.target)?;
        let relatives = {
            let lock = crate::bisync::PairLock::acquire_for_reading(&key.lock_id)
                .map_err(|e| e.to_string())?;
            crate::bisync::pending_merge_relatives(&lock, key).map_err(|e| e.to_string())?
        };
        let mut found = Vec::new();
        for rel in relatives {
            if let Some(input) =
                crate::bisync::pending_merge_for_key(&*a, &root_a, &*b, &root_b, key, &rel)
                    .map_err(|e| e.to_string())?
            {
                let choice = pair_gate::choice_text(&input.choice);
                found.push(pair_gate::conflict_record(
                    &input.conflict,
                    &setup.folder,
                    &setup.device_id,
                    &label,
                    Some(choice.clone()),
                ));
                if let Some(last) = found.last_mut() {
                    last.detail = format!("unterbrochene Zusammenführung ({choice})");
                }
            }
        }
        Ok(found)
    })();
    if let Ok(pending) = pending {
        for conflict in pending {
            if !records.iter().any(|c| c.path == conflict.path) {
                records.push(conflict);
            }
        }
    }
    records
}

#[cfg(test)]
#[path = "job_project_run_tests.rs"]
mod tests;
