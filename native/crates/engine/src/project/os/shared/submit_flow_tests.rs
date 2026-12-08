//! Project Sync M4 cases of `submit` together with `start` (plan C4, C5;
//! case IDs of `docs/plaene/2026-12-08-project-sync/suite-zuordnung.md`): a
//! member's `start` while a run holds the pair lock (M4-8), a member's
//! `submit` during the hub's order (M4-21), `start` right after `submit`
//! (M4-56), a safety stop in the submit report (M4-23), `Submitting` before
//! the marks go (M4-71) and the wait for briefly held locks (M4-79). Hub and
//! member are local folders of one machine (`test_pair`).
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Instant;

use super::*;
use crate::project::core::files::HubAnswer;
use crate::project::os::start::start_in;
use crate::project::os::test_pair::{cleanup, pair, waits, Pair};
use crate::project::os::{jobs, tick};
use crate::syncjobs::{BlockKind, Runner, SyncJob};

/// How long a briefly held lock stays held (M4-79).
const HOLD: Duration = Duration::from_millis(250);

/// `name` in the work folder `src` below `root`.
fn file(root: &Path, name: &str) -> PathBuf {
    root.join("src").join(name)
}

/// The stored managed setup of the pair (one work folder, one member).
fn hub_job(pair: &Pair) -> SyncJob {
    jobs::stored(&pair.hub_record.id).unwrap().remove(0)
}

fn hub_submit(pair: &Pair) -> SubmitReport {
    let cancel = AtomicBool::new(false);
    submit_in(&pair.hub, "Demo", Duration::ZERO, &cancel).unwrap()
}

/// The hub's tick queues the member's open requests and its run thread
/// executes them under the project lock (C9). Returns how many ran.
fn hub_executes(pair: &Pair) -> usize {
    let cancel = AtomicBool::new(false);
    let outcome = tick::background_tick(&pair.hub, false, false);
    assert_eq!(outcome.queued.len(), 1, "{outcome:?}");
    let queued = &outcome.queued[0];
    crate::daemon::job_project::with_project_lock(
        &pair.hub_record.id,
        Duration::from_secs(5),
        &cancel,
        |guard| {
            requests::execute(
                &pair.hub,
                &pair.hub_record,
                &queued.device_id,
                &queued.requests,
                false,
                Runner::Daemon,
                guard,
                &cancel,
            )
        },
    )
    .unwrap()
    .unwrap()
}

/// The member's work file after it took the hub's reply over (its tick).
fn member_work(pair: &Pair) -> WorkFile {
    member_reply::poll(&pair.member, &pair.member_record).unwrap();
    pair.member.store.work_file(&pair.member_record.id).unwrap()
}

/// Takes a lock with `take` in another thread and returns once it is held;
/// the thread releases it after [`HOLD`] and yields the instant just before
/// the release.
fn hold_briefly<L: 'static>(
    take: impl FnOnce() -> L + Send + 'static,
) -> std::thread::JoinHandle<Instant> {
    let (held, is_held) = mpsc::channel();
    let holder = std::thread::spawn(move || {
        let lock = take();
        held.send(()).expect("the test waits for the lock");
        std::thread::sleep(HOLD);
        let releasing = Instant::now();
        drop(lock);
        releasing
    });
    is_held.recv().expect("the holder took the lock");
    holder
}

#[test]
fn project_sync_task_member_start_during_a_pair_run_is_answered_pending() {
    let dir = tempfile::tempdir().unwrap();
    let pair = pair(dir.path());
    let cancel = AtomicBool::new(false);
    let lock_id = jobs::lock_id(&hub_job(&pair)).unwrap();
    // M4-8: a run of the pair holds its lock (a writing taker, before any mark).
    let run = crate::bisync::PairLock::acquire(&lock_id).unwrap();
    let started = start_in(&pair.member, "Demo", "Parser", "Fehler", waits(), &cancel).unwrap();
    let seq = started.state.order_seq().expect("the member's order");
    assert!(started.hub_answer.is_none(), "{started:?}");
    // The hub's tick reads the frozen member and probes the pair lock
    // without waiting: the lock is held, so its answer is pending.
    tick::background_tick(&pair.hub, true, false);
    let pending = HubAnswer {
        order_seq: seq,
        confirmed: false,
        cause: "Paarsperre belegt".into(),
    };
    let hub = pair.hub.store.work_file(&pair.hub_record.id).unwrap();
    let told = hub
        .replies
        .get("dev-x")
        .and_then(|reply| reply.answer.clone());
    assert_eq!(told, Some(pending.clone()), "{hub:?}");
    // X's next `start` joins its order and reports the hub's answer.
    let joined = start_in(
        &pair.member,
        "Demo",
        "anderes Ziel",
        "Grund",
        waits(),
        &cancel,
    )
    .unwrap();
    assert!(joined.joined, "{joined:?}");
    assert_eq!(joined.hub_answer, Some(pending), "{joined:?}");
    // Once the run released the lock, the next tick confirms the order.
    drop(run);
    tick::background_tick(&pair.hub, false, false);
    let work = member_work(&pair);
    let confirmed = HubAnswer {
        order_seq: seq,
        confirmed: true,
        cause: String::new(),
    };
    assert_eq!(work.hub_answer, Some(confirmed), "{work:?}");
    cleanup(&pair);
}

#[test]
fn project_sync_task_member_submit_during_the_hub_order_runs_after_the_hub_submit() {
    let dir = tempfile::tempdir().unwrap();
    let pair = pair(dir.path());
    let cancel = AtomicBool::new(false);
    start_in(&pair.hub, "Demo", "Parser", "Fehler", waits(), &cancel).unwrap();
    std::fs::write(file(&pair.member_root, "m.txt"), b"vom Mitglied").unwrap();
    let report = submit_in(&pair.member, "Demo", Duration::ZERO, &cancel).unwrap();
    let WorkState::Submitted { request_id, .. } = report.state.clone() else {
        panic!("{report:?}");
    };
    assert!(
        report
            .notes
            .iter()
            .any(|note| note.contains("Ergebnis folgt")),
        "{report:?}"
    );
    // M4-21: the hub's run thread answers at once and leaves the request
    // open; nothing of X reaches the hub during its order.
    assert_eq!(hub_executes(&pair), 0);
    assert!(!file(&pair.hub_root, "m.txt").exists());
    let hub = pair.hub.store.work_file(&pair.hub_record.id).unwrap();
    assert!(hub.replies["dev-x"].last_request_id.is_empty(), "{hub:?}");
    let work = member_work(&pair);
    assert!(
        matches!(&work.state, WorkState::Submitted { request_id: id, .. } if *id == request_id),
        "{work:?}"
    );
    let answer = work.results.last().expect("the hub's answer");
    assert_eq!(answer.request_id, request_id);
    assert!(answer.waiting && !answer.ok, "{answer:?}");
    assert_eq!(
        answer.text,
        "Hauptgerät arbeitet (Ziel Parser) – die Abgabe läuft, sobald es abgibt"
    );
    assert!(work.requests.iter().any(|request| request.id == request_id));
    // The hub's own submit runs the waiting submit after its pairs.
    let hub = hub_submit(&pair);
    assert!(
        hub.notes
            .iter()
            .any(|note| note == "Wartende Abgaben ausgeführt: Laptop"),
        "{hub:?}"
    );
    assert_eq!(
        std::fs::read(file(&pair.hub_root, "m.txt")).unwrap(),
        b"vom Mitglied"
    );
    let work = member_work(&pair);
    assert_eq!(work.state, WorkState::Idle, "{work:?}");
    assert!(
        work.results
            .iter()
            .any(|result| result.request_id == request_id && result.ok && !result.waiting),
        "{work:?}"
    );
    assert!(work.requests.is_empty(), "{work:?}");
    cleanup(&pair);
}

#[test]
fn project_sync_task_member_start_right_after_submit_is_refused_and_the_submit_runs() {
    let dir = tempfile::tempdir().unwrap();
    let pair = pair(dir.path());
    let cancel = AtomicBool::new(false);
    start_in(&pair.member, "Demo", "Parser", "Fehler", waits(), &cancel).unwrap();
    std::fs::write(file(&pair.member_root, "b.txt"), b"zwei").unwrap();
    let report = submit_in(&pair.member, "Demo", Duration::ZERO, &cancel).unwrap();
    let WorkState::Submitted { request_id, .. } = report.state.clone() else {
        panic!("{report:?}");
    };
    // M4-56: `start` right after the submit is refused ...
    let refused = start_in(
        &pair.member,
        "Demo",
        "Neues Ziel",
        "Grund",
        waits(),
        &cancel,
    )
    .unwrap_err();
    assert!(refused.contains("Abgabe läuft"), "{refused}");
    let work = pair.member.store.work_file(&pair.member_record.id).unwrap();
    assert!(
        matches!(&work.state, WorkState::Submitted { request_id: id, .. } if *id == request_id),
        "{work:?}"
    );
    assert!(
        work.requests.iter().any(|request| request.id == request_id),
        "{work:?}"
    );
    // ... and the submit runs all the same.
    assert_eq!(hub_executes(&pair), 1);
    assert_eq!(
        std::fs::read(file(&pair.hub_root, "b.txt")).unwrap(),
        b"zwei"
    );
    let work = member_work(&pair);
    assert_eq!(work.state, WorkState::Idle, "{work:?}");
    assert!(
        work.results
            .iter()
            .any(|result| result.request_id == request_id && result.ok),
        "{work:?}"
    );
    cleanup(&pair);
}

#[test]
fn project_sync_task_submit_reports_a_safety_stop_and_runs_after_confirmation() {
    let dir = tempfile::tempdir().unwrap();
    let pair = pair(dir.path());
    let names: Vec<String> = (0..40).map(|index| format!("f{index:02}.txt")).collect();
    for name in &names {
        std::fs::write(file(&pair.hub_root, name), name.as_bytes()).unwrap();
    }
    let first = hub_submit(&pair);
    assert!(first.blocked.is_empty(), "{first:?}");
    assert!(names
        .iter()
        .all(|name| file(&pair.member_root, name).exists()));
    // M4-23: 36 of 40 files deleted on the hub, over the setup's mass-delete
    // stop (50 % of a side, from 25 deletions on).
    let (gone, kept) = names.split_at(36);
    for name in gone {
        std::fs::remove_file(file(&pair.hub_root, name)).unwrap();
    }
    let stopped = hub_submit(&pair);
    assert_eq!(stopped.runs.len(), 1, "{stopped:?}");
    assert!(stopped.runs[0].blocked.is_some(), "{stopped:?}");
    assert_eq!(stopped.blocked.len(), 1, "{stopped:?}");
    assert!(
        stopped.blocked[0].starts_with("Sicherheitsstopp"),
        "{stopped:?}"
    );
    assert!(
        stopped
            .result
            .as_ref()
            .is_some_and(|result| !result.ok && result.text.contains("Sicherheitsstopp")),
        "{stopped:?}"
    );
    assert!(
        names
            .iter()
            .all(|name| file(&pair.member_root, name).exists()),
        "the stop deletes nothing"
    );
    let job_id = stopped.runs[0].job_id.clone();
    let block = crate::syncjobs::load_job_state(&job_id)
        .unwrap()
        .blocked
        .expect("the stop is recorded for the user");
    assert!(
        matches!(block.kind, BlockKind::MassDelete { .. }),
        "{block:?}"
    );
    let status = crate::project::status_in(&pair.hub, "Demo").unwrap();
    assert_eq!(status.blocked.len(), 1, "{status:?}");
    // Only the user confirms (`syncjobs::confirm_block`); the next submit
    // passes the stop and deletes on the member.
    crate::syncjobs::confirm_block(&job_id, &block.kind).unwrap();
    let after = hub_submit(&pair);
    assert!(after.blocked.is_empty(), "{after:?}");
    assert_eq!(after.runs[0].kind, RunKind::Ran, "{after:?}");
    assert!(
        after.result.as_ref().is_some_and(|result| result.ok),
        "{after:?}"
    );
    assert!(gone
        .iter()
        .all(|name| !file(&pair.member_root, name).exists()));
    assert!(kept
        .iter()
        .all(|name| file(&pair.member_root, name).exists()));
    let state = crate::syncjobs::load_job_state(&job_id).unwrap();
    assert!(state.blocked.is_none(), "{state:?}");
    cleanup(&pair);
}

#[test]
fn project_sync_task_hub_submit_saves_submitting_before_removing_marks() {
    let dir = tempfile::tempdir().unwrap();
    let pair = pair(dir.path());
    let cancel = AtomicBool::new(false);
    let started = start_in(&pair.hub, "Demo", "Parser", "Fehler", waits(), &cancel).unwrap();
    let seq = started.state.order_seq().expect("the hub's order");
    let lock_id = jobs::lock_id(&hub_job(&pair)).unwrap();
    assert!(freeze::has_mark(&lock_id, jobs::HUB_REASON).unwrap());
    std::fs::write(file(&pair.hub_root, "c.txt"), b"drei").unwrap();
    // M4-71: the removal of the marks fails at its first lock ID (no pair
    // lock ID; its key sorts before every `prj-` setup ID) ...
    let id = &pair.hub_record.id;
    pair.hub
        .store
        .update_work(id, |work| {
            work.lock_ids
                .insert("0-test".into(), "kein-schluessel".into());
            Ok(())
        })
        .unwrap();
    let error = submit_in(&pair.hub, "Demo", Duration::ZERO, &cancel).unwrap_err();
    assert!(error.contains("Einfrier-Marke"), "{error}");
    // ... when `Submitting` of the same order is saved already and no mark
    // is removed yet: the state comes first (C4 „Reihenfolge“).
    let work = pair.hub.store.work_file(id).unwrap();
    assert_eq!(work.state, WorkState::Submitting { seq }, "{work:?}");
    assert!(freeze::has_mark(&lock_id, jobs::HUB_REASON).unwrap());
    assert!(!file(&pair.member_root, "c.txt").exists());
    // The next submit goes on with that order: marks gone, the pair runs.
    pair.hub
        .store
        .update_work(id, |work| {
            work.lock_ids.remove("0-test");
            Ok(())
        })
        .unwrap();
    let report = hub_submit(&pair);
    assert_eq!(report.state, WorkState::Idle, "{report:?}");
    assert!(
        report.result.as_ref().is_some_and(|result| result.ok),
        "{report:?}"
    );
    assert!(!freeze::has_mark(&lock_id, jobs::HUB_REASON).unwrap());
    assert_eq!(
        std::fs::read(file(&pair.member_root, "c.txt")).unwrap(),
        b"drei"
    );
    cleanup(&pair);
}

#[test]
fn project_sync_task_hub_submit_waits_for_briefly_held_locks() {
    let dir = tempfile::tempdir().unwrap();
    let pair = pair(dir.path());
    // M4-79, project lock (`run_lock::lock_wait`, 600 s): another run of the
    // project holds it for a moment.
    std::fs::write(file(&pair.hub_root, "p.txt"), b"eins").unwrap();
    let id = pair.hub_record.id.clone();
    let holder = hold_briefly(move || crate::project::run_lock::try_lock(&id).unwrap());
    let report = hub_submit(&pair);
    let done = Instant::now();
    let releasing = holder.join().unwrap();
    assert!(done >= releasing, "{done:?} {releasing:?}");
    assert_eq!(report.runs.len(), 1, "{report:?}");
    assert_eq!(report.runs[0].kind, RunKind::Ran, "{report:?}");
    assert_eq!(
        std::fs::read(file(&pair.member_root, "p.txt")).unwrap(),
        b"eins"
    );
    // Pair lock (`lock_wait` of the run, 600 s): a single-file action of the
    // pair holds it for a moment.
    std::fs::write(file(&pair.hub_root, "q.txt"), b"zwei").unwrap();
    let lock_id = jobs::lock_id(&hub_job(&pair)).unwrap();
    let holder = hold_briefly(move || crate::bisync::PairLock::acquire(&lock_id).unwrap());
    let report = hub_submit(&pair);
    let done = Instant::now();
    let releasing = holder.join().unwrap();
    assert!(done >= releasing, "{done:?} {releasing:?}");
    assert_eq!(report.runs.len(), 1, "{report:?}");
    assert_eq!(report.runs[0].kind, RunKind::Ran, "{report:?}");
    assert!(
        report.result.as_ref().is_some_and(|result| result.ok),
        "{report:?}"
    );
    assert_eq!(
        std::fs::read(file(&pair.member_root, "q.txt")).unwrap(),
        b"zwei"
    );
    cleanup(&pair);
}

/// The refusal text of `begin_hub`; a failure or a pass fails the test.
fn refusal(result: Result<(), Stop>) -> String {
    match result {
        Err(Stop::Refused(text)) => text,
        Err(Stop::Failed(error)) => panic!("failed, not refused: {error}"),
        Ok(()) => panic!("not refused"),
    }
}

/// Tor 2 R42-B-02, R12-N-01: the hub's submit checks under the project lock
/// that the state still is the order it read before waiting, and saves
/// `Submitting` only once it holds the lock; a state that no longer matches
/// is a refusal, not a failure (round 3, R13-N-01).
#[test]
fn project_sync_task_hub_submit_checks_its_order_under_the_project_lock() {
    let dir = tempfile::tempdir().unwrap();
    let pair = pair(dir.path());
    let cancel = AtomicBool::new(false);
    let state = |pair: &Pair| pair.hub.store.work_file(&pair.hub_record.id).unwrap().state;
    start_in(&pair.hub, "Demo", "Parser", "Fehler", waits(), &cancel).unwrap();
    let seq = state(&pair).order_seq().unwrap();

    // Read as idle before the wait, an order started meanwhile: refused,
    // the order stays.
    let error = refusal(begin_hub(&pair.hub, &pair.hub_record, None));
    assert!(error.contains("„Parser“ begonnen"), "{error}");
    assert_eq!(state(&pair).order_seq(), Some(seq));
    assert!(matches!(state(&pair), WorkState::Active { .. }));
    let error = refusal(begin_hub(&pair.hub, &pair.hub_record, Some(seq + 1)));
    assert!(error.contains("begonnen"), "{error}");

    // While the submit waits for the project lock, the order stays
    // `Active` and no window offers „Abgabe fortsetzen“.
    std::fs::write(file(&pair.hub_root, "r.txt"), b"drei").unwrap();
    let lock = crate::project::run_lock::try_lock(&pair.hub_record.id).unwrap();
    let hub = pair.hub.clone();
    let submitting = std::thread::spawn(move || {
        let cancel = AtomicBool::new(false);
        submit_in(&hub, "Demo", Duration::ZERO, &cancel)
    });
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        matches!(state(&pair), WorkState::Active { .. }),
        "{:?}",
        state(&pair)
    );
    let view = crate::project::os::service::status_view_in(&pair.hub, "Demo").unwrap();
    assert!(!view.submit_interrupted, "{view:?}");
    drop(lock);
    let report = submitting.join().unwrap().unwrap();
    assert_eq!(report.runs.len(), 1, "{report:?}");
    assert_eq!(report.runs[0].kind, RunKind::Ran, "{report:?}");
    assert_eq!(report.state, WorkState::Idle);
    let after = state(&pair);

    // The order read before the wait was submitted by another process
    // meanwhile: refused, the state stays.
    let error = refusal(begin_hub(&pair.hub, &pair.hub_record, Some(seq)));
    assert!(
        error.contains("von einem anderen Vorgang abgegeben"),
        "{error}"
    );
    assert_eq!(state(&pair), after);
    cleanup(&pair);
}
