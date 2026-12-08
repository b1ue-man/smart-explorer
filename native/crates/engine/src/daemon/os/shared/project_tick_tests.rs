//! Tests of the project threads (`project_tick.rs`).
use super::*;

use std::time::Instant;

use crate::daemon::auto_update::Activity;
use crate::daemon::job_project::tests::{hub_pair, Cleanup};
use crate::project::{Request, RequestKind};
use crate::syncjobs::load_job_state;
use crate::updater::auto::AutoTrigger;

/// A queued submit request of `device_id` in `project_id`.
fn submit_request(project_id: &str, device_id: &str) -> QueuedRequests {
    QueuedRequests {
        project_id: project_id.to_owned(),
        device_id: device_id.to_owned(),
        requests: vec![Request {
            id: "anfrage-1".into(),
            kind: RequestKind::Submit,
        }],
    }
}

#[test]
fn project_sync_task_run_start_keeps_stop_and_permission_signals() {
    let stop = AtomicBool::new(false);
    let cancel = AtomicBool::new(true);
    let permitted = AtomicBool::new(true);
    // The cancel flag of an earlier request is cleared for the next one.
    assert_eq!(begin_run(&stop, &cancel, &permitted), Some(true));
    assert!(!cancel.load(Ordering::SeqCst));

    // R2-B-03: `stop_and_join` ran after the loop's stop check, before the
    // reset; the request does not start and the cancel flag stays set.
    stop.store(true, Ordering::SeqCst);
    cancel.store(true, Ordering::SeqCst);
    assert_eq!(begin_run(&stop, &cancel, &permitted), None);
    assert!(cancel.load(Ordering::SeqCst));

    // `set_permitted(false)` before the reset: the request runs paused.
    let running = AtomicBool::new(false);
    permitted.store(false, Ordering::SeqCst);
    cancel.store(true, Ordering::SeqCst);
    assert_eq!(begin_run(&running, &cancel, &permitted), Some(false));
}

#[test]
fn project_sync_task_paused_service_executes_no_submit_request() {
    // M4-24 (C9 „Steuerung“): with „Projektläufe erlaubt“ off the run
    // thread executes a member's submit request paused: no run, the request
    // is answered as waiting and stays open.
    let dir = tempfile::tempdir().unwrap();
    let pair = hub_pair(dir.path());
    let _cleanup = Cleanup(pair.job.id.clone());
    let hub_file = pair.hub_root.join("src").join("neu.txt");
    std::fs::write(
        pair.member_root.join("src").join("neu.txt"),
        b"vom Mitglied",
    )
    .unwrap();
    let cancel = Arc::new(AtomicBool::new(false));
    // One pass of the run thread over the queued request.
    let run_thread = |permitted: bool| {
        let stop = AtomicBool::new(false);
        let queue = Mutex::new(vec![submit_request(&pair.record.id, &pair.member_id)]);
        let (allowed, active) = (AtomicBool::new(permitted), AtomicBool::new(false));
        let mut runs = Vec::new();
        run_queue(&stop, &queue, &cancel, &allowed, &active, |item, paused| {
            stop.store(true, Ordering::SeqCst);
            let result = execute_in(&pair.hub, item, paused, &cancel);
            runs.push((paused, result.clone()));
            result
        });
        runs
    };
    assert_eq!(run_thread(false), vec![(true, Ok(()))]);
    assert!(!hub_file.exists(), "the paused service ran the submit");
    let state = load_job_state(&pair.job.id).unwrap();
    assert!(state.running.is_none());
    assert_eq!(state.last_attempt, None);
    let work = pair.hub.store.work_file(&pair.record.id).unwrap();
    let reply = work.replies.get(&pair.member_id).expect("the hub's reply");
    assert_eq!(
        reply.last_request_id, "",
        "the paused request was acknowledged"
    );
    let result = reply.result.as_ref().expect("the request's result");
    assert_eq!(result.request_id, "anfrage-1");
    assert_eq!(result.kind, "submit");
    assert!(!result.ok);
    assert!(result.waiting);
    assert_eq!(
        result.text,
        "Dienst des Hauptgeräts pausiert – Abgabe wartet"
    );
    // The same open request runs once the service may run again.
    assert_eq!(run_thread(true), vec![(false, Ok(()))]);
    assert_eq!(std::fs::read(&hub_file).unwrap(), b"vom Mitglied");
    let work = pair.hub.store.work_file(&pair.record.id).unwrap();
    let reply = work.replies.get(&pair.member_id).expect("the hub's reply");
    assert_eq!(reply.last_request_id, "anfrage-1");
    let result = reply.result.as_ref().expect("the request's result");
    assert!(result.ok && !result.waiting, "{}", result.text);
}

#[test]
fn project_sync_task_hub_without_file_access_answers_the_request_waiting() {
    // Tor 2 R22-N-04: an Android hub without „Zugriff auf alle Dateien“
    // (here the registration check stands in for it) runs no request of a
    // member; the member gets the result waiting with the reason, like with
    // a paused service, and the request stays open.
    let dir = tempfile::tempdir().unwrap();
    let pair = hub_pair(dir.path());
    let _cleanup = Cleanup(pair.job.id.clone());
    let hub_file = pair.hub_root.join("src").join("neu.txt");
    std::fs::write(
        pair.member_root.join("src").join("neu.txt"),
        b"vom Mitglied",
    )
    .unwrap();
    let cancel = Arc::new(AtomicBool::new(false));
    let item = submit_request(&pair.record.id, &pair.member_id);
    let missing = |_: &crate::daemon::StorageRunGuard| true;
    let reply = || {
        let work = pair.hub.store.work_file(&pair.record.id).unwrap();
        work.replies
            .get(&pair.member_id)
            .cloned()
            .expect("the hub's reply")
    };
    assert_eq!(
        execute_checked(&pair.hub, &item, false, &cancel, missing),
        Ok(())
    );
    assert!(!hub_file.exists(), "the request ran without file access");
    let state = load_job_state(&pair.job.id).unwrap();
    assert!(state.running.is_none());
    assert_eq!(state.last_attempt, None);
    let answered = reply();
    assert_eq!(answered.last_request_id, "", "the request was acknowledged");
    let result = answered.result.clone().expect("the request's result");
    assert_eq!(
        (result.request_id.as_str(), result.kind.as_str()),
        ("anfrage-1", "submit")
    );
    assert!(!result.ok && result.waiting, "{result:?}");
    assert_eq!(
        result.text,
        format!(
            "Abgabe wartet – Hauptgerät: {}",
            crate::project::jobs::STORAGE_MISSING
        )
    );
    // The next pass of the run thread leaves the same answer as it is and
    // writes neither the work file nor the reply (R23-N-01: a new reply
    // would first save the work file with a new sequence number).
    let before = pair.hub.store.work_file(&pair.record.id).unwrap();
    assert_eq!(
        execute_checked(&pair.hub, &item, false, &cancel, missing),
        Ok(())
    );
    assert_eq!(pair.hub.store.work_file(&pair.record.id).unwrap(), before);
    let again = reply().result.expect("the request's result");
    assert_eq!((again.at_ms, again.text), (result.at_ms, result.text));
    // Once the access is back, the same open request runs and is acknowledged.
    assert_eq!(execute_in(&pair.hub, &item, false, &cancel), Ok(()));
    assert_eq!(std::fs::read(&hub_file).unwrap(), b"vom Mitglied");
    let done = reply();
    assert_eq!(done.last_request_id, "anfrage-1");
    assert!(done
        .result
        .is_some_and(|result| result.ok && !result.waiting));
}

#[test]
#[ignore = "sets the run thread's activity flag; Suite project-sync-task"]
fn project_sync_task_running_request_keeps_auto_update_from_idle() {
    // M4-77 (C9 „Auto-Update“, B4-11): while the run thread executes a
    // request, the worker's activity (`auto_update.rs` `tick`:
    // `project_runs: project_tick::runs_active()`) is not idle.
    let stop = AtomicBool::new(false);
    let queue = Mutex::new(vec![submit_request("projekt", "dev-x")]);
    let (cancel, permitted) = (AtomicBool::new(false), AtomicBool::new(true));
    let mut during = None;
    run_queue(
        &stop,
        &queue,
        &cancel,
        &permitted,
        &RUNS_ACTIVE,
        |_item, _paused| {
            let activity = Activity {
                project_runs: runs_active(),
                ..Activity::default()
            };
            during = Some((activity.project_runs, activity.trigger()));
            stop.store(true, Ordering::SeqCst);
            Ok(())
        },
    );
    assert_eq!(during, Some((true, AutoTrigger::Observer)));
    // After the request the worker is idle again.
    let after = Activity {
        project_runs: runs_active(),
        ..Activity::default()
    };
    assert!(!after.project_runs);
    assert_eq!(after.trigger(), AutoTrigger::IdleWorker);
}

#[test]
#[ignore = "sets the project threads' statics; Suite project-sync-task"]
fn project_sync_task_service_stop_cancels_and_joins_both_project_threads() {
    // M4-78 (C9, B4-11): `stop_daemon` calls `stop_threads`, which cancels a
    // running request and joins the tick thread and the run thread.
    let (started_tx, started_rx) = crossbeam_channel::bounded::<()>(1);
    let tick_ended = Arc::new(AtomicBool::new(false));
    let runs_ended = Arc::new(AtomicBool::new(false));
    let cancelled = Arc::new(AtomicBool::new(false));
    // Each thread ends a little after its stop signal, so only a join sees
    // its flag set at once.
    let linger = Duration::from_millis(100);
    let tick = {
        let tick_ended = tick_ended.clone();
        move |stop: &AtomicBool, _queue: &Mutex<Vec<QueuedRequests>>| {
            while !stop.load(Ordering::Acquire) {
                std::thread::sleep(Duration::from_millis(10));
            }
            std::thread::sleep(linger);
            tick_ended.store(true, Ordering::SeqCst);
        }
    };
    let runs = {
        let (runs_ended, cancelled) = (runs_ended.clone(), cancelled.clone());
        move |stop: &AtomicBool, _queue: &Mutex<Vec<QueuedRequests>>| {
            let queue = Mutex::new(vec![submit_request("projekt", "dev-x")]);
            run_queue(
                stop,
                &queue,
                &CANCEL_RUN,
                &PERMITTED,
                &RUNS_ACTIVE,
                |_item, _paused| {
                    let _ = started_tx.send(());
                    let deadline = Instant::now() + Duration::from_millis(1500);
                    while !CANCEL_RUN.load(Ordering::SeqCst) && Instant::now() < deadline {
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    cancelled.store(CANCEL_RUN.load(Ordering::SeqCst), Ordering::SeqCst);
                    Ok(())
                },
            );
            std::thread::sleep(linger);
            runs_ended.store(true, Ordering::SeqCst);
        }
    };
    let threads = ProjectThreads::start_with(tick, runs);
    *THREADS.lock().unwrap_or_else(|e| e.into_inner()) = Some(threads);
    started_rx
        .recv_timeout(Duration::from_secs(1))
        .expect("the run thread started the request");
    stop_threads();
    assert!(THREADS.lock().unwrap_or_else(|e| e.into_inner()).is_none());
    assert!(
        cancelled.load(Ordering::SeqCst),
        "the running request was not cancelled"
    );
    assert!(
        tick_ended.load(Ordering::SeqCst),
        "the tick thread was not joined"
    );
    assert!(
        runs_ended.load(Ordering::SeqCst),
        "the run thread was not joined"
    );
    assert!(!runs_active());
}
