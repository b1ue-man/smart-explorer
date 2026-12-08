//! Project Sync M4 cases of the hub's pair runs and of `resolve` (plan C1,
//! C5; case IDs of `docs/plaene/2026-12-08-project-sync/suite-zuordnung.md`):
//! case B-01 with one base on the hub (M4-20), a member's resolve during the
//! hub's order (M4-75) and the hub's resolve waiting for briefly held locks
//! (M4-79). Hub and member are local folders of one machine (`test_pair`).
use std::path::Path;
use std::sync::mpsc;
use std::time::Instant;

use super::*;
use crate::project::os::start::start_in;
use crate::project::os::test_pair::{cleanup, pair, waits, Pair};
use crate::project::os::{jobs, requests, tick};

/// How long a briefly held lock stays held (M4-79).
const HOLD: Duration = Duration::from_millis(250);

fn write(root: &Path, name: &str, bytes: &[u8]) {
    std::fs::write(root.join("src").join(name), bytes).unwrap();
}

fn read(root: &Path, name: &str) -> Vec<u8> {
    std::fs::read(root.join("src").join(name)).unwrap()
}

fn exists(root: &Path, name: &str) -> bool {
    root.join("src").join(name).exists()
}

fn hub_text(name: &str) -> Vec<u8> {
    format!("{name} hub\n").into_bytes()
}

fn member_text(name: &str) -> Vec<u8> {
    format!("{name} member, longer\n").into_bytes()
}

/// One manual run of the pair on the hub.
fn hub_run(pair: &Pair) -> ProjectRunReport {
    let job = jobs::stored(&pair.hub_record.id).unwrap().remove(0);
    let context = ProjectRunContext {
        runner: Runner::Cli,
        cause: RunCause::Manual,
        started: now_secs(),
        heartbeat: Heartbeat::Own,
        confirmed: None,
        lock_wait: Duration::from_secs(5),
    };
    let cancel = AtomicBool::new(false);
    run_project_job_in(
        &pair.hub,
        &job,
        context,
        &cancel,
        Arc::new(AtomicI64::new(0)),
        None,
    )
}

/// `names` synced once, then changed on both devices (other sizes), then a
/// run: each is a conflict of the pair.
fn conflicts(pair: &Pair, names: &[&str]) {
    for name in names {
        write(&pair.hub_root, name, b"base\n");
    }
    let first = hub_run(pair);
    assert_eq!(first.kind, RunKind::Ran, "{first:?}");
    for name in names {
        write(&pair.hub_root, name, &hub_text(name));
        write(&pair.member_root, name, &member_text(name));
    }
    let second = hub_run(pair);
    for name in names {
        assert!(
            second.conflicts.iter().any(|c| c.path == *name),
            "{name}: {second:?}"
        );
    }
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
fn project_sync_task_member_change_then_hub_change_and_delete_is_no_conflict() {
    let dir = tempfile::tempdir().unwrap();
    let pair = pair(dir.path());
    write(&pair.hub_root, "a.txt", b"a base\n");
    write(&pair.hub_root, "b.txt", b"b base\n");
    let first = hub_run(&pair);
    assert_eq!(first.kind, RunKind::Ran, "{first:?}");
    assert_eq!(read(&pair.member_root, "b.txt"), b"b base\n");
    // M4-20 (case B-01): a change on X reaches the hub ...
    write(&pair.member_root, "a.txt", b"a changed on the member\n");
    let second = hub_run(&pair);
    assert_eq!(second.kind, RunKind::Ran, "{second:?}");
    assert_eq!(read(&pair.hub_root, "a.txt"), b"a changed on the member\n");
    // ... then the hub changes that file and deletes another ...
    write(
        &pair.hub_root,
        "a.txt",
        b"a changed again on the hub, longer\n",
    );
    std::fs::remove_file(pair.hub_root.join("src").join("b.txt")).unwrap();
    // ... and the next run of the one base carries both to X: no conflict,
    // the deleted file is not restored on either side.
    let third = hub_run(&pair);
    assert_eq!(third.kind, RunKind::Ran, "{third:?}");
    assert_eq!(third.errors, 0, "{third:?}");
    assert!(third.conflicts.is_empty(), "{third:?}");
    assert!(third.engine_conflicts.is_empty(), "{third:?}");
    assert_eq!(
        read(&pair.member_root, "a.txt"),
        b"a changed again on the hub, longer\n"
    );
    assert_eq!(
        read(&pair.hub_root, "a.txt"),
        b"a changed again on the hub, longer\n"
    );
    assert!(!exists(&pair.member_root, "b.txt"));
    assert!(!exists(&pair.hub_root, "b.txt"));
    let work = pair.hub.store.work_file(&pair.hub_record.id).unwrap();
    assert!(work.conflicts.is_empty(), "{work:?}");
    assert_eq!(work.state, WorkState::Idle, "{work:?}");
    cleanup(&pair);
}

#[test]
fn project_sync_task_member_resolve_during_the_hub_order_waits_for_the_hub() {
    let dir = tempfile::tempdir().unwrap();
    let pair = pair(dir.path());
    let cancel = AtomicBool::new(false);
    conflicts(&pair, &["a.txt"]);
    // The member takes the conflict over from the hub's reply (its tick).
    member_reply::poll(&pair.member, &pair.member_record).unwrap();
    let work = pair.member.store.work_file(&pair.member_record.id).unwrap();
    assert!(
        matches!(
            work.state,
            WorkState::Conflicts {
                waiting_for_hub: false,
                ..
            }
        ),
        "{work:?}"
    );
    // The hub begins an order; then X asks to resolve its conflict.
    start_in(&pair.hub, "Demo", "Parser", "Fehler", waits(), &cancel).unwrap();
    let asked = resolve_in(
        &pair.member,
        "Demo",
        "src/a.txt",
        Keep::This,
        None,
        Duration::ZERO,
        &cancel,
    )
    .unwrap();
    assert!(!asked.ok && asked.text == RESULT_FOLLOWS, "{asked:?}");
    // M4-75: the hub's run thread answers „Hauptgerät arbeitet“ and leaves
    // the request open.
    let outcome = tick::background_tick(&pair.hub, false, false);
    assert_eq!(outcome.queued.len(), 1, "{outcome:?}");
    let queued = &outcome.queued[0];
    assert!(
        matches!(
            &queued.requests[0].kind,
            RequestKind::Resolve { path, keep: Keep::This } if path.as_str() == "src/a.txt"
        ),
        "{queued:?}"
    );
    let done = with_project_lock(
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
    assert_eq!(done, 0);
    member_reply::poll(&pair.member, &pair.member_record).unwrap();
    let work = pair.member.store.work_file(&pair.member_record.id).unwrap();
    assert!(
        matches!(&work.state, WorkState::Conflicts { conflicts: open, waiting_for_hub: true } if !open.is_empty()),
        "{work:?}"
    );
    // The stop hook does not hold a session while X waits for the hub (C6).
    assert!(!work.state.holds_sessions(), "{work:?}");
    let answer = work.results.last().expect("the hub's answer");
    assert_eq!(answer.text, HUB_WORKING);
    assert!(
        answer.waiting && !answer.ok && answer.kind == "resolve",
        "{answer:?}"
    );
    assert_eq!(work.requests.len(), 1, "the request stays open: {work:?}");
    assert_eq!(read(&pair.hub_root, "a.txt"), hub_text("a.txt"));
    assert_eq!(read(&pair.member_root, "a.txt"), member_text("a.txt"));
    cleanup(&pair);
}

#[test]
fn project_sync_task_hub_resolve_waits_for_briefly_held_locks() {
    let dir = tempfile::tempdir().unwrap();
    let pair = pair(dir.path());
    let cancel = AtomicBool::new(false);
    conflicts(&pair, &["a.txt", "b.txt"]);
    // M4-79, project lock (`run_lock::lock_wait`, 600 s): a run of the
    // project holds it for a moment.
    let id = pair.hub_record.id.clone();
    let holder = hold_briefly(move || crate::project::run_lock::try_lock(&id).unwrap());
    let report = resolve_in(
        &pair.hub,
        "Demo",
        "src/a.txt",
        Keep::Other,
        None,
        LONG_WAIT,
        &cancel,
    )
    .unwrap();
    let done = Instant::now();
    let releasing = holder.join().unwrap();
    assert!(done >= releasing, "{done:?} {releasing:?}");
    assert!(report.ok, "{report:?}");
    assert_eq!(read(&pair.hub_root, "a.txt"), member_text("a.txt"));
    // Pair lock (`lock_wait` of the fresh run, 600 s): a single-file action
    // of the pair holds it for a moment.
    let lock_id = jobs::lock_id(&jobs::stored(&pair.hub_record.id).unwrap()[0]).unwrap();
    let holder = hold_briefly(move || crate::bisync::PairLock::acquire(&lock_id).unwrap());
    let report = resolve_in(
        &pair.hub,
        "Demo",
        "src/b.txt",
        Keep::Other,
        None,
        LONG_WAIT,
        &cancel,
    )
    .unwrap();
    let done = Instant::now();
    let releasing = holder.join().unwrap();
    assert!(done >= releasing, "{done:?} {releasing:?}");
    assert!(report.ok, "{report:?}");
    assert_eq!(read(&pair.hub_root, "b.txt"), member_text("b.txt"));
    assert_eq!(read(&pair.member_root, "b.txt"), member_text("b.txt"));
    assert!(report.conflicts.is_empty(), "{report:?}");
    assert_eq!(report.state, WorkState::Idle, "{report:?}");
    cleanup(&pair);
}
