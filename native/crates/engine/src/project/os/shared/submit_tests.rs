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
    let (hub_keys, member_keys, _) = test_keys();
    let hub_root = dir.join("hub");
    let member_root = dir.join("member");
    for root in [&hub_root, &member_root] {
        std::fs::create_dir_all(root.join("src")).unwrap();
    }
    let id = new_project_id().unwrap();
    let mut shared = ProjectShared::new(id.clone(), "Demo".into(), "dev-hub".into(), "PC".into());
    shared.work_folders = vec!["src".into()];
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
    let report = submit_in(&pair.hub, "Demo", Duration::ZERO, &cancel).unwrap();
    assert_eq!(report.runs.len(), 1, "{report:?}");
    assert_eq!(report.runs[0].kind, RunKind::Ran, "{report:?}");
    assert_eq!(report.state, WorkState::Idle);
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
