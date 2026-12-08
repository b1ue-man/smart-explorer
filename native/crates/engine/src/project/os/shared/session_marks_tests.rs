//! The session marks the engine binds and the conflict keys it sets (plan
//! C6; Tor 2 R3-B-01, R32-N-01, R32-N-02, R32-N-05, R33-N-01), through `start_in`,
//! `submit_in` and `pair_gate::record_conflicts` on a hub and a member in
//! temporary folders (`test_pair`). The stop hook reads these marks
//! (`cli/hook_project_stop.rs`).
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use super::start_in;
use crate::project::core::types::ProjectRecord;
use crate::project::core::work::{
    ConflictRecord, SessionMark, WorkFile, WorkState, STARTING_MAX_MS, STARTING_ORDER,
    SUBMITTING_ORDER,
};
use crate::project::os::env::{now_ms, Env};
use crate::project::os::pair_gate::record_conflicts;
use crate::project::os::submit::submit_in;
use crate::project::os::test_pair::{cleanup, pair, waits};

/// A member's submit waits this long for the hub's result.
const MEMBER_WAIT: Duration = Duration::from_millis(200);

fn mark(session: &str, order: i64, last_ms: i64) -> SessionMark {
    SessionMark {
        session_id: session.into(),
        order,
        last_ms,
        ..SessionMark::default()
    }
}

/// Notes `marks` as the hook does, outside any engine call.
fn add_marks(env: &Env, record: &ProjectRecord, marks: Vec<SessionMark>) {
    env.store
        .update_work(&record.id, |work| {
            work.sessions.extend(marks);
            Ok(())
        })
        .unwrap();
}

fn work_of(env: &Env, record: &ProjectRecord) -> WorkFile {
    env.store.work_file(&record.id).unwrap()
}

fn order_of(work: &WorkFile, session: &str) -> Option<i64> {
    work.sessions
        .iter()
        .find(|mark| mark.session_id == session)
        .map(|mark| mark.order)
}

/// Whether the stop hook holds `session` in `work`.
fn holds(work: &WorkFile, session: &str) -> bool {
    work.sessions
        .iter()
        .any(|mark| mark.session_id == session && work.holds(mark))
}

fn conflict(path: &str) -> ConflictRecord {
    ConflictRecord {
        folder: "src".into(),
        path: path.into(),
        device_id: "dev-x".into(),
        device_label: "Laptop".into(),
        own_signature: String::new(),
        other_signature: String::new(),
        detail: "auf beiden Geräten geändert".into(),
        interrupted: None,
    }
}

#[test]
fn project_sync_task_start_binds_only_open_session_marks() {
    let dir = tempfile::tempdir().unwrap();
    let p = pair(dir.path());
    let cancel = AtomicBool::new(false);
    let stale = now_ms() - STARTING_MAX_MS - 60_000;
    // Hub: a session that called `start`, one whose `start` an hour ago
    // never ran (R32-N-02), one of an earlier order and one whose `submit`
    // in `Idle` waits for the project lock (R33-N-01).
    add_marks(
        &p.hub,
        &p.hub_record,
        vec![
            mark("s-start", STARTING_ORDER, now_ms()),
            mark("s-stale", STARTING_ORDER, stale),
            mark("s-older", 4, now_ms()),
            mark("s-waits", SUBMITTING_ORDER, now_ms()),
            mark("s-gone", SUBMITTING_ORDER, stale),
        ],
    );
    let report = start_in(&p.hub, "Demo", "Ziel", "Grund", waits(), &cancel).unwrap();
    let seq = report.state.order_seq().expect("the order runs");
    let work = work_of(&p.hub, &p.hub_record);
    assert_eq!(order_of(&work, "s-start"), Some(seq));
    assert!(holds(&work, "s-start"));
    assert_eq!(order_of(&work, "s-stale"), None);
    assert_eq!(order_of(&work, "s-older"), Some(4));
    assert!(!holds(&work, "s-older"));
    // A start binds no submit's mark; an hour-old one goes.
    assert_eq!(order_of(&work, "s-waits"), Some(SUBMITTING_ORDER));
    assert!(!holds(&work, "s-waits"));
    assert_eq!(order_of(&work, "s-gone"), None);
    // A second start joins the order and binds its own session.
    add_marks(
        &p.hub,
        &p.hub_record,
        vec![mark("s-join", STARTING_ORDER, now_ms())],
    );
    let joined = start_in(&p.hub, "Demo", "Ziel", "Grund", waits(), &cancel).unwrap();
    assert!(joined.joined);
    assert_eq!(
        order_of(&work_of(&p.hub, &p.hub_record), "s-join"),
        Some(seq)
    );

    // Member: a new order and a joining start bind the same way.
    add_marks(
        &p.member,
        &p.member_record,
        vec![
            mark("m-start", STARTING_ORDER, now_ms()),
            mark("m-stale", STARTING_ORDER, stale),
        ],
    );
    let report = start_in(&p.member, "Demo", "Ziel", "Grund", waits(), &cancel).unwrap();
    let member_seq = report.state.order_seq().expect("the member's order runs");
    let work = work_of(&p.member, &p.member_record);
    assert_eq!(order_of(&work, "m-start"), Some(member_seq));
    assert!(holds(&work, "m-start"));
    assert_eq!(order_of(&work, "m-stale"), None);
    add_marks(
        &p.member,
        &p.member_record,
        vec![mark("m-join", STARTING_ORDER, now_ms())],
    );
    let joined = start_in(&p.member, "Demo", "Ziel", "Grund", waits(), &cancel).unwrap();
    assert!(joined.joined);
    let work = work_of(&p.member, &p.member_record);
    assert_eq!(order_of(&work, "m-join"), Some(member_seq));
    cleanup(&p);
}

#[test]
fn project_sync_task_submit_keys_its_conflicts_and_binds_its_sessions() {
    let dir = tempfile::tempdir().unwrap();
    let p = pair(dir.path());
    let cancel = AtomicBool::new(false);
    let hub_file = p.hub_root.join("src").join("a.txt");
    let member_file = p.member_root.join("src").join("a.txt");
    // A file synced once, then changed on both sides (other sizes).
    std::fs::write(&hub_file, b"base\n").unwrap();
    start_in(&p.hub, "Demo", "Ziel", "Grund", waits(), &cancel).unwrap();
    let first = submit_in(&p.hub, "Demo", MEMBER_WAIT, &cancel).unwrap();
    assert_eq!(first.state, WorkState::Idle, "{:?}", first.skipped);
    assert_eq!(std::fs::read(&member_file).unwrap(), b"base\n");
    std::fs::write(&hub_file, b"hub version\n").unwrap();
    std::fs::write(&member_file, b"member version, longer\n").unwrap();

    // The submit of an order leaves conflicts: they carry its number and
    // hold its sessions only (submit.rs `finish_hub`).
    let report = start_in(&p.hub, "Demo", "Ziel", "Grund", waits(), &cancel).unwrap();
    let order = report.state.order_seq().expect("the order runs");
    add_marks(
        &p.hub,
        &p.hub_record,
        vec![
            mark("s-order", order, now_ms()),
            mark("s-older", 4, now_ms()),
        ],
    );
    let submitted = submit_in(&p.hub, "Demo", MEMBER_WAIT, &cancel).unwrap();
    assert!(
        matches!(submitted.state, WorkState::Conflicts { .. }),
        "{:?}",
        submitted.state
    );
    let work = work_of(&p.hub, &p.hub_record);
    assert_eq!(work.conflict_order, Some(order));
    assert!(holds(&work, "s-order"));
    assert!(!holds(&work, "s-older"));

    // R32-N-01: a submit without a running order binds the open mark of the
    // session that called it and the marks its open conflicts held; the
    // conflicts it leaves carry its own number.
    add_marks(
        &p.hub,
        &p.hub_record,
        vec![mark("s-submit", STARTING_ORDER, now_ms())],
    );
    let again = submit_in(&p.hub, "Demo", MEMBER_WAIT, &cancel).unwrap();
    assert!(
        matches!(again.state, WorkState::Conflicts { .. }),
        "{:?}",
        again.state
    );
    let work = work_of(&p.hub, &p.hub_record);
    let key = work.conflict_order.expect("the conflicts stay open");
    assert!(key > order, "{key}");
    for session in ["s-order", "s-submit"] {
        assert_eq!(order_of(&work, session), Some(key), "{session}");
        assert!(holds(&work, session), "{session}");
    }
    assert_eq!(order_of(&work, "s-older"), Some(4));

    // Conflicts of a background run that open from `Idle` get a number of
    // their own and hold none of these sessions (pair_gate.rs).
    record_conflicts(&p.hub, &p.hub_record, "dev-x", "src", &[]).unwrap();
    assert_eq!(work_of(&p.hub, &p.hub_record).state, WorkState::Idle);
    record_conflicts(&p.hub, &p.hub_record, "dev-x", "src", &[conflict("z.txt")]).unwrap();
    let work = work_of(&p.hub, &p.hub_record);
    assert!(matches!(work.state, WorkState::Conflicts { .. }));
    let own = work.conflict_order.expect("a number of its own");
    assert!(own > key, "{own}");
    assert!(!work.sessions.iter().any(|mark| work.holds(mark)));

    // R32-N-01 on the member: its submit from `Idle` binds the open mark of
    // its session (R33-N-01: the submit's own kind) and of a waiting start
    // to the order it takes; an hour-old one goes (R32-N-02).
    let stale = now_ms() - STARTING_MAX_MS - 60_000;
    add_marks(
        &p.member,
        &p.member_record,
        vec![
            mark("m-submit", SUBMITTING_ORDER, now_ms()),
            mark("m-start", STARTING_ORDER, now_ms()),
            mark("m-stale", SUBMITTING_ORDER, stale),
        ],
    );
    let sent = submit_in(&p.member, "Demo", MEMBER_WAIT, &cancel).unwrap();
    let WorkState::Submitted { seq, .. } = &sent.state else {
        panic!("the member's submit waits for the hub: {:?}", sent.state);
    };
    let work = work_of(&p.member, &p.member_record);
    assert_eq!(order_of(&work, "m-submit"), Some(*seq));
    assert_eq!(order_of(&work, "m-start"), Some(*seq));
    assert_eq!(order_of(&work, "m-stale"), None);
    cleanup(&p);
}
