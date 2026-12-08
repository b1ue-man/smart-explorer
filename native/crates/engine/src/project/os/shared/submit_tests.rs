use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

use super::*;
use crate::project::core::types::{Member, ProjectShared, Role, SharedMember};
use crate::project::os::signed_io::test_keys;
use crate::project::os::start::{start_in, StartWaits};
use crate::project::os::store::{new_project_id, ProjectStore};
use crate::project::os::{jobs, requests, tick};
use crate::syncjobs::Runner;

struct Pair {
    hub: Env,
    member: Env,
    hub_record: ProjectRecord,
    member_record: ProjectRecord,
    hub_root: PathBuf,
    member_root: PathBuf,
}

fn waits() -> StartWaits {
    StartWaits {
        host: Duration::from_millis(200),
        pairs: Duration::from_millis(300),
        answer: Duration::from_millis(200),
    }
}

fn pair(dir: &Path) -> Pair {
    pair_with(dir, &["src"])
}

/// A hub and a member with the work folders `folders`.
fn pair_with(dir: &Path, folders: &[&str]) -> Pair {
    let (hub_keys, member_keys, _) = test_keys();
    let hub_root = dir.join("hub");
    let member_root = dir.join("member");
    for root in [&hub_root, &member_root] {
        for folder in folders {
            std::fs::create_dir_all(root.join(folder)).unwrap();
        }
    }
    let id = new_project_id().unwrap();
    let mut shared = ProjectShared::new(id.clone(), "Demo".into(), "dev-hub".into(), "PC".into());
    shared.work_folders = folders.iter().map(|folder| folder.to_string()).collect();
    shared.members = vec![SharedMember {
        device_id: "dev-x".into(),
        label: "Laptop".into(),
        export: String::new(),
        path: member_root.to_string_lossy().into_owned(),
    }];
    let record = |role: Role, root: &Path, other: Member| ProjectRecord {
        id: id.clone(),
        name: "Demo".into(),
        root: root.to_string_lossy().into_owned(),
        role,
        hub_device_id: "dev-hub".into(),
        members: vec![other],
        shared: Some(shared.clone()),
    };
    let hub_record = record(
        Role::Hub,
        &hub_root,
        Member {
            device_id: "dev-x".into(),
            label: "Laptop".into(),
            location: member_root.to_string_lossy().into_owned(),
        },
    );
    let member_record = record(
        Role::Member,
        &member_root,
        Member {
            device_id: "dev-hub".into(),
            label: "PC".into(),
            location: hub_root.to_string_lossy().into_owned(),
        },
    );
    let hub = Env::new(
        ProjectStore::at(dir.join("hub-projects")),
        Arc::new(hub_keys),
        Vec::new(),
        "PC",
    );
    let member = Env::new(
        ProjectStore::at(dir.join("member-projects")),
        Arc::new(member_keys),
        Vec::new(),
        "Laptop",
    );
    hub.store.save(&hub_record).unwrap();
    member.store.save(&member_record).unwrap();
    jobs::apply(&hub_record).unwrap();
    Pair {
        hub,
        member,
        hub_record,
        member_record,
        hub_root,
        member_root,
    }
}

fn cleanup(pair: &Pair) {
    let work = pair
        .hub
        .store
        .work_file(&pair.hub_record.id)
        .unwrap_or_default();
    let _ = super::super::freeze::clear_hub_marks(&work);
    let setups = jobs::wanted(&pair.hub_record, &[]).unwrap_or_default();
    let _ = super::super::freeze::align_member_marks(&setups, &work.lock_ids, "dev-x", None);
    let _ = jobs::remove_all(&pair.hub_record.id);
}

#[test]
fn project_sync_task_hub_submit_transfers_and_thaws() {
    let dir = tempfile::tempdir().unwrap();
    let pair = pair(dir.path());
    let cancel = AtomicBool::new(false);
    start_in(&pair.hub, "Demo", "Parser", "Fehler", waits(), &cancel).unwrap();
    std::fs::write(pair.hub_root.join("src").join("a.txt"), b"eins").unwrap();
    // A window's submit records its own runner (Tor 2 R4-N-05).
    let desktop = pair.hub.clone().with_runner(Runner::Desktop);
    let report = submit_in(&desktop, "Demo", Duration::ZERO, &cancel).unwrap();
    assert_eq!(report.runs.len(), 1, "{report:?}");
    assert_eq!(report.runs[0].kind, RunKind::Ran, "{report:?}");
    assert_eq!(report.state, WorkState::Idle);
    let state = crate::syncjobs::load_job_state(&report.runs[0].job_id).unwrap();
    assert_eq!(state.last_runner, Some(Runner::Desktop), "{state:?}");
    assert_eq!(
        std::fs::read(pair.member_root.join("src").join("a.txt")).unwrap(),
        b"eins"
    );
    let work = pair.hub.store.work_file(&pair.hub_record.id).unwrap();
    for id in work.lock_ids.values() {
        assert!(crate::bisync::freeze_marks::reasons(id).unwrap().is_empty());
    }
    cleanup(&pair);
}

#[test]
fn project_sync_task_status_view_reports_an_interrupted_submit_without_resuming() {
    let dir = tempfile::tempdir().unwrap();
    let pair = pair(dir.path());
    let cancel = AtomicBool::new(false);
    start_in(&pair.hub, "Demo", "Parser", "Fehler", waits(), &cancel).unwrap();
    std::fs::write(pair.hub_root.join("src").join("b.txt"), b"zwei").unwrap();
    // The process of a submit ended after `Submitting` (C4).
    pair.hub
        .store
        .update_work(&pair.hub_record.id, |work| {
            let seq = work.state.order_seq().unwrap_or(1);
            work.state = WorkState::Submitting { seq };
            Ok(())
        })
        .unwrap();
    // R4-B-02: the windows' read reports it and leaves it to „Abgeben“.
    let view = crate::project::status_view_in(&pair.hub, "Demo").unwrap();
    assert!(view.submit_interrupted, "{view:?}");
    assert!(view
        .warnings
        .iter()
        .any(|w| w == crate::project::SUBMIT_INTERRUPTED));
    assert!(
        matches!(view.state, WorkState::Submitting { .. }),
        "{view:?}"
    );
    assert!(!pair.member_root.join("src").join("b.txt").exists());
    // A process that holds the project lock submits right now.
    {
        let _held = crate::project::run_lock::try_lock(&pair.hub_record.id).unwrap();
        let view = crate::project::status_view_in(&pair.hub, "Demo").unwrap();
        assert!(!view.submit_interrupted, "{view:?}");
    }
    // CLI and MCP `status` resume it (C4 „Arbeitszustände“).
    let status = crate::project::status_in(&pair.hub, "Demo").unwrap();
    assert!(!status.submit_interrupted);
    assert_eq!(status.state, WorkState::Idle, "{status:?}");
    assert_eq!(
        std::fs::read(pair.member_root.join("src").join("b.txt")).unwrap(),
        b"zwei"
    );
    cleanup(&pair);
}

#[test]
fn project_sync_task_member_submit_runs_through_the_hub_tick() {
    let dir = tempfile::tempdir().unwrap();
    let pair = pair(dir.path());
    let cancel = AtomicBool::new(false);
    start_in(&pair.member, "Demo", "Parser", "Fehler", waits(), &cancel).unwrap();
    std::fs::write(pair.member_root.join("src").join("b.txt"), b"zwei").unwrap();
    // The hub's tick sees the frozen member: marks set, its pair does not run.
    tick::background_tick(&pair.hub, true, false);
    let job = &jobs::wanted(&pair.hub_record, &[]).unwrap()[0].job;
    let held = crate::daemon::job_project::run_project_job_in(
        &pair.hub,
        job,
        crate::daemon::ProjectRunContext {
            runner: Runner::Cli,
            cause: crate::syncjobs::RunCause::Manual,
            started: now_ms() / 1000,
            heartbeat: crate::daemon::Heartbeat::Own,
            confirmed: None,
            lock_wait: Duration::ZERO,
        },
        &cancel,
        Arc::new(std::sync::atomic::AtomicI64::new(0)),
        None,
    );
    assert_eq!(held.kind, RunKind::Frozen, "{held:?}");
    assert!(!pair.hub_root.join("src").join("b.txt").exists());
    // The member submits; the hub executes the request in its run thread.
    let report = submit_in(&pair.member, "Demo", Duration::from_millis(100), &cancel).unwrap();
    assert!(
        matches!(report.state, WorkState::Submitted { .. }),
        "{report:?}"
    );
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
    .unwrap();
    assert_eq!(
        std::fs::read(pair.hub_root.join("src").join("b.txt")).unwrap(),
        b"zwei"
    );
    // The member takes the result over and is idle again.
    super::super::member_reply::poll(&pair.member, &pair.member_record).unwrap();
    let work = pair.member.store.work_file(&pair.member_record.id).unwrap();
    assert_eq!(work.state, WorkState::Idle, "{work:?}");
    assert!(work.results.last().is_some_and(|result| result.ok));
    // A second tick queues nothing: each request ID runs once.
    assert!(tick::background_tick(&pair.hub, false, false)
        .queued
        .is_empty());
    cleanup(&pair);
}

#[test]
fn project_sync_task_cancelled_submit_names_unreached_pairs_and_stays_open() {
    let dir = tempfile::tempdir().unwrap();
    let pair = pair_with(dir.path(), &["src", "lib"]);
    let go = AtomicBool::new(false);
    let stop = AtomicBool::new(true);
    let (ran, cut) = crate::daemon::job_project::with_project_lock(
        &pair.hub_record.id,
        Duration::from_secs(5),
        &go,
        |guard| {
            let (env, record) = (&pair.hub, &pair.hub_record);
            let ran = requests::run_pairs(env, record, None, Runner::Cli, guard, &go);
            let cut = requests::run_pairs(env, record, None, Runner::Cli, guard, &stop);
            (ran.unwrap(), cut.unwrap())
        },
    )
    .unwrap();
    assert_eq!(ran.len(), 2, "{ran:?}");
    assert!(ran.iter().all(|run| run.kind == RunKind::Ran), "{ran:?}");
    // Cancelled before a pair: every pair not reached is named (Tor 2 R2-B-07).
    assert_eq!(cut.len(), 2, "{cut:?}");
    assert!(cut
        .iter()
        .all(|run| run.kind == RunKind::Skipped && run.text == requests::NOT_REACHED));
    // Cancelled between the two pairs: the first ran, the second is named
    // in the text and under `skipped`, and the submit is not `ok`.
    let between = vec![ran[0].clone(), cut[1].clone()];
    let (ok, text) = requests::runs_text(&between);
    assert!(!ok, "{text}");
    let missing = format!("{}: {}", cut[1].folder, requests::NOT_REACHED);
    assert!(text.contains(&missing), "{text}");
    let work = pair.hub.store.work_file(&pair.hub_record.id).unwrap();
    let report = report_of(&pair.hub_record, between.clone(), &work, Vec::new());
    assert_eq!(report.skipped.len(), 1, "{report:?}");
    assert!(
        report.skipped[0].contains(requests::NOT_REACHED),
        "{report:?}"
    );
    // A member's submit cut short is not done: its result waits, the
    // request is not acknowledged and the member stays `Submitted`.
    let result = requests::submit_result("r-1", &between, true);
    assert!(!result.ok && result.waiting, "{result:?}");
    assert!(result.text.starts_with(requests::SUBMIT_CUT), "{result:?}");
    let reply = crate::project::core::files::HubReplyFile {
        result: Some(result.clone()),
        ..Default::default()
    };
    let mut member = WorkFile {
        state: WorkState::Submitted {
            seq: 5,
            request_id: "r-1".into(),
        },
        ..WorkFile::default()
    };
    super::super::member_reply::follow(&mut member, &reply, Some(&result));
    assert!(
        matches!(member.state, WorkState::Submitted { .. }),
        "{member:?}"
    );
    // Without a cancel the same runs are a finished, failed submit.
    let failed = requests::submit_result("r-1", &between, false);
    assert!(!failed.ok && !failed.waiting, "{failed:?}");
    cleanup(&pair);
}
