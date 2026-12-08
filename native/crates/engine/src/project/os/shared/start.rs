//! `start` (plan C4 „Hauptgerät startet“, „Mitglied X startet“, D
//! `StartReport`): the order is saved as `Active` at once; then the hub
//! sets its marks and confirms its pairs, a member publishes its frozen
//! state; both wait for their share host's lock (`host_quiet`). A second
//! `start` on the same device joins the running order (T9).
use std::collections::BTreeMap;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use serde::Serialize;

use super::env::{now_ms, own_backend, Env};
use super::freeze;
use super::host_gate;
use super::jobs;
use super::member_reply;
use super::member_state::{self, OwnPlace};
use crate::project::core::files::{HubAnswer, RequestKind, RequestResult};
use crate::project::core::policy;
use crate::project::core::types::{validate_order_text, ProjectRecord};
use crate::project::core::work::{FreezeState, PairFreeze, WorkFile, WorkState};

/// Always part of the report (N6-04).
pub const REREAD_HINT: &str = "Dateien, die vor `start` gelesen wurden, vor dem Ändern neu lesen.";
/// The refusal when the running service has no host gate (N7-01), with the
/// restart of every se process after an update (N6-03).
pub const STALE_GATE: &str = crate::project::core::policy::STALE_GATE;
/// The note when the service does not run (C9, B2-20); a service started
/// after an update leaves older processes of the device running (N6-03).
pub const NO_SERVICE: &str = "Hintergrunddienst läuft nicht – ohne ihn gleicht das Projekt nicht ab. Nach einem Update alle se-Prozesse dieses Geräts neu starten (Desktop-Fenster, `se mcp` der Agenten, Android-App) – ältere Fassungen kennen die Einfrier-Marken nicht.";

/// How long `start` waits (C4: host lock 60 s, pair holders 120 s, the
/// hub's answer 10 s).
#[derive(Clone, Copy, Debug)]
pub struct StartWaits {
    pub host: Duration,
    pub pairs: Duration,
    pub answer: Duration,
}

impl Default for StartWaits {
    fn default() -> Self {
        Self {
            host: Duration::from_secs(60),
            pairs: Duration::from_secs(120),
            answer: Duration::from_secs(10),
        }
    }
}

/// What `start` reports (D „Engine-Vertrag“).
#[derive(Clone, Debug, Serialize)]
pub struct StartReport {
    pub project: String,
    /// The order already ran on this device; this call joined it.
    pub joined: bool,
    pub state: WorkState,
    /// Hub: the freeze state of every pair.
    pub pairs: Vec<PairFreeze>,
    /// The share host is quiet: no other device writes into the work
    /// folders any more.
    pub host_quiet: bool,
    /// Member: the hub's answer to this order, `None` = pending.
    pub hub_answer: Option<HubAnswer>,
    /// Hub: setups whose running holder was awaited.
    pub awaited_holders: Vec<String>,
    pub notes: Vec<String>,
    pub reread_hint: String,
}

/// `start` with the default project context.
pub fn start(
    project: &str,
    goal: &str,
    reason: &str,
    cancel: &AtomicBool,
) -> Result<StartReport, String> {
    let env = Env::load()?;
    start_in(&env, project, goal, reason, StartWaits::default(), cancel)
}

/// `start` in `env`.
pub fn start_in(
    env: &Env,
    project: &str,
    goal: &str,
    reason: &str,
    waits: StartWaits,
    cancel: &AtomicBool,
) -> Result<StartReport, String> {
    validate_order_text("goal", goal)?;
    validate_order_text("reason", reason)?;
    let record = env.find(project)?;
    if host_gate::stale_gate()? {
        return Err(STALE_GATE.into());
    }
    let mut notes = Vec::new();
    if !crate::daemon::is_running() {
        notes.push(NO_SERVICE.to_owned());
    }
    let mut report = if record.is_hub() {
        start_hub(env, &record, goal, reason, waits, cancel, &mut notes)?
    } else {
        start_member(env, &record, goal, reason, cancel, &mut notes)?
    };
    let seq = report.state.order_seq().unwrap_or_default();
    report.host_quiet = quiet(env, &record, seq, waits.host)?;
    if !report.host_quiet {
        notes.push(
            "Eine Übertragung eines anderen Geräts in einen Arbeitsordner läuft noch – Schreiben dort bis zu ihrem Ende gesperrt."
                .into(),
        );
    }
    if !record.is_hub() {
        let wanted = |work: &WorkFile| work.hub_answer.as_ref().is_some_and(|a| a.order_seq == seq);
        let answered = member_reply::wait_for(
            env,
            &record,
            waits.answer,
            Duration::from_secs(1),
            cancel,
            wanted,
        )
        .unwrap_or(false);
        let work = env.store.work_file(&record.id)?;
        report.hub_answer = work
            .hub_answer
            .filter(|answer| answered && answer.order_seq == seq);
        if report.hub_answer.is_none() {
            notes
                .push("Antwort des Hauptgeräts ausstehend – Arbeiten ist trotzdem möglich.".into());
        }
    }
    report.notes = notes;
    Ok(report)
}

/// Waits for the share host's lock and notes `host_quiet` for `seq`.
fn quiet(env: &Env, record: &ProjectRecord, seq: i64, wait: Duration) -> Result<bool, String> {
    if env.store.work_file(&record.id)?.host_quiet_seq == Some(seq) {
        return Ok(true);
    }
    if !host_gate::wait_quiet(&env.store, &record.id, wait)? {
        return Ok(false);
    }
    env.store.update_work(&record.id, |work| {
        let same = work.state.order_seq() == Some(seq);
        if same {
            work.host_quiet_seq = Some(seq);
        }
        Ok(same)
    })
}

fn new_report(record: &ProjectRecord, joined: bool, work: &WorkFile) -> StartReport {
    StartReport {
        project: record.name.clone(),
        joined,
        state: work.state.clone(),
        pairs: work.pairs.clone(),
        host_quiet: false,
        hub_answer: None,
        awaited_holders: Vec::new(),
        notes: Vec::new(),
        reread_hint: REREAD_HINT.into(),
    }
}

/// C4 „Hauptgerät startet“: under the store lock `Active` (all pairs
/// pending), then the marks `hub`; outside it the holders are awaited;
/// under it again `confirmed` is entered.
fn start_hub(
    env: &Env,
    record: &ProjectRecord,
    goal: &str,
    reason: &str,
    waits: StartWaits,
    cancel: &AtomicBool,
    notes: &mut Vec<String>,
) -> Result<StartReport, String> {
    let setups = jobs::wanted(record, crate::masks::host_setting_tails())?;
    let (fresh, failed) = freeze::current_lock_ids(&setups);
    for (job_id, error) in failed {
        notes.push(format!(
            "Setup {job_id}: Paarkennung nicht bestimmbar ({error})"
        ));
    }
    let label = record
        .shared
        .as_ref()
        .map(|shared| shared.hub_label.clone())
        .filter(|label| !label.is_empty())
        .unwrap_or_else(|| env.device_label.clone());
    let (joined, seq, pairs) = {
        let _guard = env.store.lock()?;
        let mut work = env.store.work_file(&record.id)?;
        policy::check_start(&work.state)?;
        for (job_id, id) in &fresh {
            work.lock_ids.insert(job_id.clone(), id.clone());
        }
        let joined = work.state.is_active();
        if !joined {
            let now = now_ms();
            let seq = work.next_seq(now);
            work.state = WorkState::Active {
                seq,
                goal: goal.to_owned(),
                reason: reason.to_owned(),
                since_ms: now,
            };
            work.host_quiet_seq = None;
            work.pairs = freeze::order_pairs(&setups, &work.lock_ids, seq);
        }
        let seq = work.state.order_seq().unwrap_or_default();
        // A joining start moves the pairs whose ID changed with the fresh
        // IDs; the marks below follow them (Tor 2 R2-B-01).
        freeze::follow_lock_ids(&mut work, seq);
        // The sessions that called `project start` take part (R3-B-01).
        work.bind_starting(seq, now_ms());
        env.store.set_work_file_locked(&record.id, &work)?;
        let running_goal = work.state.goal().unwrap_or(goal).to_owned();
        let info = freeze::info(record, &label, &running_goal, now_ms());
        // A joining start sets missing marks again (only `start` sets them).
        freeze::set_hub_marks(&work.pairs, &info)?;
        (joined, seq, work.pairs.clone())
    };
    if joined {
        notes.push(
            "Auftrag läuft bereits – beigetreten (alle Agenten an diesem Gerät teilen ihn).".into(),
        );
    }
    let pending: Vec<PairFreeze> = pairs
        .into_iter()
        .filter(|pair| pair.seq == seq && pair.state != FreezeState::Confirmed)
        .collect();
    let probed = freeze::await_holders(&pending, waits.pairs, cancel);
    // The ID each pair was probed under: a pair moved meanwhile is not
    // confirmed by a probe of the ID it left (Tor 2 R2-B-01).
    let probed_ids: BTreeMap<&str, &str> = pending
        .iter()
        .map(|pair| (pair.job_id.as_str(), pair.lock_id.as_str()))
        .collect();
    let names: BTreeMap<&str, &str> = setups
        .iter()
        .map(|setup| (setup.job.id.as_str(), setup.job.name.as_str()))
        .collect();
    let mut awaited = Vec::new();
    let work = {
        let _guard = env.store.lock()?;
        env.store.update_work_locked(&record.id, |work| {
            if work.state.order_seq() != Some(seq) {
                return Ok(work.clone());
            }
            for pair in work.pairs.iter_mut().filter(|pair| pair.seq == seq) {
                let name = names.get(pair.job_id.as_str()).copied().unwrap_or(&pair.job_id);
                let same_id = probed_ids.get(pair.job_id.as_str()) == Some(&pair.lock_id.as_str());
                match probed.get(&pair.job_id) {
                    Some(Ok(waited))
                        if same_id
                            && freeze::has_mark(&pair.lock_id, jobs::HUB_REASON)
                                .unwrap_or(false) =>
                    {
                        pair.state = FreezeState::Confirmed;
                        if *waited {
                            awaited.push(name.to_owned());
                        }
                        // The mark under the ID the pair left goes now.
                        freeze::finish_move(pair);
                    }
                    Some(Err(cause)) => {
                        pair.state = FreezeState::Pending {
                            cause: format!(
                                "Einfrieren unbestätigt – Paarsperre von {name} belegt ({}); Schreiben in {} bis zur Bestätigung gesperrt",
                                holder_kind(&pair.job_id, cause),
                                pair.folder
                            ),
                        };
                    }
                    _ => {}
                }
            }
            Ok(work.clone())
        })?
    };
    let mut report = new_report(record, joined, &work);
    if !awaited.is_empty() {
        notes.push(format!(
            "Abgewartete Läufe: {} – {REREAD_HINT}",
            awaited.join(", ")
        ));
    }
    report.awaited_holders = awaited;
    Ok(report)
}

/// The kind of holder the run mark of `job_id` names, else `cause`.
fn holder_kind(job_id: &str, cause: &str) -> String {
    match crate::syncjobs::load_job_state(job_id) {
        Ok(state) => match state.running {
            Some(mark) => format!("{cause}: Lauf von {:?}", mark.runner),
            None => cause.to_owned(),
        },
        Err(_) => cause.to_owned(),
    }
}

/// C4 „Mitglied X startet“ Schritte 1–2: `Active` under the store lock,
/// then the signed frozen state in the own folder.
fn start_member(
    env: &Env,
    record: &ProjectRecord,
    goal: &str,
    reason: &str,
    _cancel: &AtomicBool,
    notes: &mut Vec<String>,
) -> Result<StartReport, String> {
    let backend = own_backend(record);
    let place = OwnPlace {
        backend: &*backend,
        root: &record.root,
        project_id: &record.id,
        hub_id: &record.hub_device_id,
    };
    let _guard = env.store.lock()?;
    let current = env.store.work_file(&record.id)?;
    policy::check_start(&current.state)?;
    let joined = current.state.is_active();
    if joined {
        notes.push(
            "Auftrag läuft bereits – beigetreten (alle Agenten an diesem Gerät teilen ihn).".into(),
        );
        let mut work = current;
        // The sessions that called `project start` take part (R3-B-01).
        if let Some(seq) = work.state.order_seq() {
            let before = work.sessions.clone();
            work.bind_starting(seq, now_ms());
            if work.sessions != before {
                env.store.set_work_file_locked(&record.id, &work)?;
            }
        }
        return Ok(new_report(record, true, &work));
    }
    let now = now_ms();
    let mut withdrawn = Vec::new();
    let published =
        member_state::publish_own_locked(&env.store, &place, &*env.keys, now, false, |work| {
            withdrawn = withdraw_resolves(work, now);
            let seq = work.next_seq(now);
            work.state = WorkState::Active {
                seq,
                goal: goal.to_owned(),
                reason: reason.to_owned(),
                since_ms: now,
            };
            work.host_quiet_seq = None;
            work.bind_starting(seq, now);
            Ok(())
        });
    if !withdrawn.is_empty() {
        notes.push(format!(
            "Lösungsanfragen zurückgezogen (der Auftrag friert diesen Ordner ein): {} – nach `project submit` erneut `project resolve`.",
            withdrawn.join(", ")
        ));
    }
    let work = env.store.work_file(&record.id)?;
    if let Err(error) = published {
        if !work.state.is_active() {
            return Err(error);
        }
        // The order holds locally (the share host protects); the tick
        // writes the state file again (C4 B6-04 Nr. 3).
        notes.push(format!(
            "Zustandsdatei für das Hauptgerät nicht geschrieben: {error}"
        ));
    }
    Ok(new_report(record, false, &work))
}

/// Tor-1-Befund N7-03 Nr. 9: a new order on a member withdraws its resolve
/// requests the hub has not acknowledged (its share host would refuse the
/// hub's writes now); each gets a result, so a waiting `resolve` and
/// `status` name it. Returns „<Pfad> (<keep>)“ per request withdrawn.
fn withdraw_resolves(work: &mut WorkFile, now: i64) -> Vec<String> {
    let mut withdrawn = Vec::new();
    for request in std::mem::take(&mut work.requests) {
        let RequestKind::Resolve { path, keep } = &request.kind else {
            work.requests.push(request);
            continue;
        };
        withdrawn.push(format!("{path} ({})", keep.name()));
        work.push_result(RequestResult {
            request_id: request.id.clone(),
            kind: "resolve".into(),
            ok: false,
            text: format!(
                "{path}: Lösungsanfrage zurückgezogen – ein Auftrag begann; nach `project submit` erneut `project resolve`"
            ),
            at_ms: now,
            waiting: false,
        });
    }
    withdrawn
}

#[cfg(test)]
#[path = "session_marks_tests.rs"]
mod session_marks_tests;
#[cfg(test)]
#[path = "start_tests.rs"]
mod tests;
