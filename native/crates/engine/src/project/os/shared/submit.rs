//! `submit` (plan C5 „Hauptgerät“, „Mitglied X“, „Sicherheitsstopps“,
//! `SubmitReport`): the hub saves `Submitting`, removes its marks and runs
//! every pair once under the project lock, then the members' submits that
//! waited for its order; a member writes its request and waits for the
//! hub's result.
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use serde::Serialize;

use super::env::{now_ms, own_backend, Env};
use super::freeze;
use super::member_reply;
use super::member_state::{self, OwnPlace};
use super::requests;
use crate::daemon::{ProjectRunReport, RunKind};
use crate::project::core::files::{Request, RequestKind, RequestResult};
use crate::project::core::types::ProjectRecord;
use crate::project::core::work::{ConflictRecord, WorkFile, WorkState};

/// A member waits this long for the hub's result (C5: 10 min, every 2 s).
pub const MEMBER_WAIT: Duration = Duration::from_secs(600);
const MEMBER_POLL: Duration = Duration::from_secs(2);
/// The hub's submit the cancel cut short (Tor 2 R2-B-07).
pub const HUB_SUBMIT_CUT: &str =
    "Abgabe abgebrochen – nicht abgeglichene Paare unter `skipped`; `project submit` erneut aufrufen";

/// What `submit` returns (C5).
#[derive(Clone, Debug, Serialize)]
pub struct SubmitReport {
    pub project: String,
    /// Hub: one entry per pair.
    pub runs: Vec<ProjectRunReport>,
    /// Pairs not run, with the reason (a member works, unreadable state).
    pub skipped: Vec<String>,
    /// Safety stops: only the user confirms them (`project wait`).
    pub blocked: Vec<String>,
    pub conflicts: Vec<ConflictRecord>,
    pub state: WorkState,
    /// Member: the hub's result, `None` while it is pending.
    pub result: Option<RequestResult>,
    pub notes: Vec<String>,
}

/// `submit` with the default project context.
pub fn submit(project: &str, cancel: &AtomicBool) -> Result<SubmitReport, String> {
    let env = Env::load()?;
    submit_in(&env, project, MEMBER_WAIT, cancel)
}

/// [`submit`] of a window: the hub's pair runs carry `runner` (Tor 2
/// R4-N-05).
pub fn submit_as(
    project: &str,
    runner: crate::syncjobs::Runner,
    cancel: &AtomicBool,
) -> Result<SubmitReport, String> {
    let env = Env::load()?.with_runner(runner);
    submit_in(&env, project, MEMBER_WAIT, cancel)
}

/// `submit` in `env`; a member waits at most `wait` for the result.
pub fn submit_in(
    env: &Env,
    project: &str,
    wait: Duration,
    cancel: &AtomicBool,
) -> Result<SubmitReport, String> {
    let record = env.find(project)?;
    let mut notes = Vec::new();
    if !crate::daemon::is_running() {
        notes.push(super::start::NO_SERVICE.to_owned());
    }
    if record.is_hub() {
        submit_hub(env, &record, notes, cancel)
    } else {
        submit_member(env, &record, notes, wait, cancel)
    }
}

/// C5 „Hauptgerät“: under the project lock, `Submitting` before the marks
/// go (C4 „Reihenfolge“) and the final state after the runs, so a
/// `Submitting` without a lock holder always means a submit whose process
/// ended (Tor 2 R12-N-01). The order is read before the lock wait: a
/// submit that waited behind another one ends no order started meanwhile
/// (Tor 2 R42-B-02).
fn submit_hub(
    env: &Env,
    record: &ProjectRecord,
    notes: Vec<String>,
    cancel: &AtomicBool,
) -> Result<SubmitReport, String> {
    let expected = env.store.work_file(&record.id)?.state;
    if matches!(expected, WorkState::Submitted { .. }) {
        return Err(STILL_SUBMITTING.into());
    }
    let expected = expected.order_seq();
    let outcome = crate::daemon::job_project::with_project_lock(
        &record.id,
        requests::RUN_WAIT,
        cancel,
        |guard| {
            begin_hub(env, record, expected)?;
            let runs = requests::run_pairs(env, record, None, env.runner, guard, cancel)
                .map_err(Stop::Failed)?;
            // Members whose submit waited for this order (C5).
            let mut waited = Vec::new();
            for member in &record.members {
                let open = env
                    .store
                    .work_file(&record.id)
                    .map(|work| waiting_requests(&work, &member.device_id))
                    .map_err(Stop::Failed)?;
                if !open.is_empty() {
                    let done = requests::execute(
                        env,
                        record,
                        &member.device_id,
                        &open,
                        false,
                        env.runner,
                        guard,
                        cancel,
                    )
                    .map_err(Stop::Failed)?;
                    // A cancelled one stays open and is not named (Tor 2 R2-B-07).
                    if done > 0 {
                        waited.push(member.label.clone());
                    }
                }
            }
            let (ok, text) = requests::runs_text(&runs);
            // Tor 2 R2-B-07: a submit the cancel cut short is not `ok`; the pairs it
            // did not reach stand in the result and in `skipped`.
            let cut = !ok && cancel.load(std::sync::atomic::Ordering::Acquire);
            let text = if cut {
                format!("{HUB_SUBMIT_CUT}: {text}")
            } else {
                text
            };
            let work = finish_hub(env, record, ok, text).map_err(Stop::Failed)?;
            Ok::<_, Stop>((runs, waited, work, cut))
        },
    );
    let (runs, waited, work, cut) = match outcome {
        Ok(Ok(found)) => found,
        Ok(Err(Stop::Refused(text))) => return Err(text),
        // No lock or no readable state (state unchanged), or a failure
        // while or after saving `Submitting`: it stays, the next `submit`
        // or `status` goes on.
        Ok(Err(Stop::Failed(error))) | Err(error) => {
            return Err(format!(
                "{error} – Abgabe erneut aufrufen (`project submit`)"
            ));
        }
    };
    let mut report = report_of(record, runs, &work, notes);
    if cut {
        report.notes.push(HUB_SUBMIT_CUT.to_owned());
    }
    if !waited.is_empty() {
        report.notes.push(format!(
            "Wartende Abgaben ausgeführt: {}",
            waited.join(", ")
        ));
    }
    Ok(report)
}

const STILL_SUBMITTING: &str = "Abgabe läuft noch – Ergebnis abwarten (`project status`).";

/// The refusal when a submit's process ended after saving `Submitting`
/// while this submit waited for the project lock.
const SUBMIT_LEFT_OVER: &str = "Eine unterbrochene Abgabe liegt vor – `project status` setzt sie fort (in den Fenstern „Abgabe fortsetzen“).";

/// Why the hub's submit stopped under the project lock.
enum Stop {
    /// Nothing changed: the state no longer matches the submitted order.
    Refused(String),
    /// A step failed: in `begin_hub` taking the store lock, reading or
    /// saving the state, or removing the marks (`Submitting` may already be
    /// saved, Tor 2 R13-N-01); after it the runs, reading the waiting
    /// requests, running them, or finishing (`Submitting` is saved).
    Failed(String),
}

/// Under the project lock: checks that the state still is the order read
/// before the lock wait (`expected`), saves `Submitting` (a submit without
/// a running order with its sessions bound) and removes the hub's marks. A
/// state that no longer matches is [`Stop::Refused`]; a failure to read or
/// save the state or to remove the marks is [`Stop::Failed`], whose text
/// asks to call the submit again (Tor 2 round 3, R13-N-01).
fn begin_hub(env: &Env, record: &ProjectRecord, expected: Option<i64>) -> Result<(), Stop> {
    let _store = env.store.lock().map_err(Stop::Failed)?;
    let mut work = env.store.work_file(&record.id).map_err(Stop::Failed)?;
    let seq = match check_hub(&mut work, expected) {
        Ok(seq) => seq,
        Err(text) => return Err(Stop::Refused(text)),
    };
    work.state = WorkState::Submitting { seq };
    env.store
        .set_work_file_locked(&record.id, &work)
        .map_err(Stop::Failed)?;
    freeze::clear_hub_marks(&work).map_err(Stop::Failed)
}

/// The order `begin_hub` submits: the one read before the lock wait
/// (`expected`), or a new one without a running order, whose sessions it
/// binds (Tor 2 R32-N-01); an error text when the state no longer matches.
fn check_hub(work: &mut WorkFile, expected: Option<i64>) -> Result<i64, String> {
    Ok(match (&work.state, expected) {
        (WorkState::Submitted { .. }, _) => return Err(STILL_SUBMITTING.into()),
        (WorkState::Active { seq, .. } | WorkState::Submitting { seq }, Some(wanted))
            if *seq == wanted =>
        {
            *seq
        }
        (WorkState::Active { goal, .. }, _) => {
            return Err(format!(
                "Während des Wartens auf die Projektsperre wurde der Auftrag „{goal}“ begonnen – nicht abgegeben; Stand in `project status`"
            ))
        }
        // Under the held project lock no other submit runs (only
        // `begin_hub` saves `Submitting`, under this lock): the process of
        // that submit ended (Tor 2 round 3, R13-N-01).
        (WorkState::Submitting { .. }, _) => return Err(SUBMIT_LEFT_OVER.into()),
        (WorkState::Idle | WorkState::Conflicts { .. }, None) => {
            let seq = work.next_seq(now_ms());
            // The sessions that called `submit` without a running order and
            // those the open conflicts hold take part in it (Tor 2 R32-N-01).
            work.bind_submitting(seq, now_ms());
            seq
        }
        (WorkState::Idle | WorkState::Conflicts { .. }, Some(_)) => {
            return Err(
                "Der Auftrag wurde während des Wartens auf die Projektsperre von einem anderen Vorgang abgegeben – Ergebnis in `project status`"
                    .into(),
            )
        }
    })
}

/// Under the project lock: the hub's state after its runs (C5).
fn finish_hub(
    env: &Env,
    record: &ProjectRecord,
    ok: bool,
    text: String,
) -> Result<WorkFile, String> {
    env.store.update_work(&record.id, |work| {
        work.pairs.clear();
        work.host_quiet_seq = None;
        let order = work.state.order_seq();
        work.state = if work.conflicts.is_empty() {
            WorkState::Idle
        } else {
            WorkState::Conflicts {
                conflicts: work.conflicts.clone(),
                waiting_for_hub: false,
            }
        };
        // The sessions of this order stay held while its conflicts are open.
        work.key_conflicts(order, false);
        work.push_result(RequestResult {
            request_id: String::new(),
            kind: "submit".into(),
            ok,
            text,
            at_ms: now_ms(),
            waiting: false,
        });
        Ok(work.clone())
    })
}

/// The submit requests of `device_id` the hub answered as waiting; the
/// requests themselves come from the member's state, which the tick reads.
fn waiting_requests(work: &WorkFile, device_id: &str) -> Vec<Request> {
    let Some(reply) = work.replies.get(device_id) else {
        return Vec::new();
    };
    match &reply.result {
        Some(result) if result.waiting && !result.request_id.is_empty() => vec![Request {
            id: result.request_id.clone(),
            kind: match result.kind.as_str() {
                "submit" => RequestKind::Submit,
                _ => return Vec::new(),
            },
        }],
        _ => Vec::new(),
    }
}

fn report_of(
    record: &ProjectRecord,
    runs: Vec<ProjectRunReport>,
    work: &WorkFile,
    notes: Vec<String>,
) -> SubmitReport {
    let skipped = runs
        .iter()
        .filter(|run| !matches!(run.kind, RunKind::Ran))
        .map(|run| format!("{} ({}): {}", run.folder, run.device_id, run.text))
        .collect();
    let blocked = runs.iter().filter_map(|run| run.blocked.clone()).collect();
    SubmitReport {
        project: record.name.clone(),
        runs,
        skipped,
        blocked,
        conflicts: work.conflicts.clone(),
        state: work.state.clone(),
        result: work.results.last().cloned(),
        notes,
    }
}

/// C5 „Mitglied X“: `frozen: false` plus the submit request in one signed
/// state file, state `Submitted`; then the result is awaited.
fn submit_member(
    env: &Env,
    record: &ProjectRecord,
    mut notes: Vec<String>,
    wait: Duration,
    cancel: &AtomicBool,
) -> Result<SubmitReport, String> {
    let backend = own_backend(record);
    let place = OwnPlace {
        backend: &*backend,
        root: &record.root,
        project_id: &record.id,
        hub_id: &record.hub_device_id,
    };
    let request_id = member_state::new_request_id()?;
    let id = request_id.clone();
    member_state::publish_own(
        &env.store,
        &place,
        &*env.keys,
        now_ms(),
        false,
        move |work| {
            if matches!(work.state, WorkState::Submitted { .. }) {
                return Err("Abgabe läuft noch – Ergebnis abwarten (`project status`).".to_string());
            }
            let seq = match work.state.order_seq() {
                Some(seq) => seq,
                None => {
                    let seq = work.next_seq(now_ms());
                    // As on the hub (Tor 2 R32-N-01).
                    work.bind_submitting(seq, now_ms());
                    seq
                }
            };
            work.requests.push(Request {
                id: id.clone(),
                kind: RequestKind::Submit,
            });
            work.state = WorkState::Submitted {
                seq,
                request_id: id,
            };
            work.host_quiet_seq = None;
            Ok(())
        },
    )?;
    let waiting_for = request_id.clone();
    let done = move |work: &WorkFile| {
        !matches!(work.state, WorkState::Submitted { .. })
            || work
                .results
                .iter()
                .any(|result| result.request_id == waiting_for && result.waiting)
    };
    member_reply::wait_for(env, record, wait, MEMBER_POLL, cancel, done)?;
    let work = env.store.work_file(&record.id)?;
    if matches!(work.state, WorkState::Submitted { .. }) {
        notes.push(
            match work
                .results
                .iter()
                .rev()
                .find(|result| result.request_id == request_id && result.waiting)
            {
                Some(result) => result.text.clone(),
                None => "Abgabe angenommen, Ergebnis folgt (`project status`).".into(),
            },
        );
    }
    let mut report = report_of(record, Vec::new(), &work, notes);
    report.result = work
        .results
        .iter()
        .rev()
        .find(|result| result.request_id == request_id)
        .cloned();
    Ok(report)
}

#[cfg(test)]
#[path = "submit_hub_check_tests.rs"]
mod hub_check_tests;
#[cfg(test)]
#[path = "submit_flow_tests.rs"]
mod submit_flow_tests;
#[cfg(test)]
#[path = "submit_tests.rs"]
mod tests;
