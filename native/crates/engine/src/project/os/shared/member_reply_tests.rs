//! Tor 2 R3-B-01: open conflicts carry the key of the order whose submit
//! left them, so the stop hook holds that order's sessions and no others.
//! Pure work files; nothing is written.
use super::*;
use crate::project::core::work::{ConflictRecord, SessionMark};

fn conflict() -> ConflictRecord {
    ConflictRecord {
        folder: "src".into(),
        path: "a.rs".into(),
        device_id: "dev-hub".into(),
        device_label: "Hub".into(),
        own_signature: String::new(),
        other_signature: String::new(),
        detail: "beide geändert".into(),
        interrupted: None,
    }
}

fn reply(conflicts: Vec<ConflictRecord>, last_request_id: &str) -> HubReplyFile {
    HubReplyFile {
        conflicts,
        last_request_id: last_request_id.into(),
        ..HubReplyFile::default()
    }
}

fn mark(session: &str, order: i64) -> SessionMark {
    SessionMark {
        session_id: session.into(),
        order,
        ..SessionMark::default()
    }
}

#[test]
fn project_sync_task_member_conflicts_keep_the_submitted_order() {
    let mut work = WorkFile {
        state: WorkState::Submitted {
            seq: 5,
            request_id: "r1".into(),
        },
        sessions: vec![mark("s-order", 5), mark("s-older", 4)],
        last_seq: 5,
        ..WorkFile::default()
    };
    // The answer to the submit of order 5 leaves conflicts: they hold the
    // sessions of order 5 only.
    follow(&mut work, &reply(vec![conflict()], "r1"), None);
    assert!(matches!(work.state, WorkState::Conflicts { .. }));
    assert_eq!(work.conflict_order, Some(5));
    assert!(work.holds(&work.sessions[0]));
    assert!(!work.holds(&work.sessions[1]));
    // A later reply with the conflicts still open keeps the key.
    follow(&mut work, &reply(vec![conflict()], "r1"), None);
    assert_eq!(work.conflict_order, Some(5));
    // Conflicts of a background run that open from `Idle` get a key of their
    // own: no session of an earlier order is held by them.
    follow(&mut work, &reply(Vec::new(), "r1"), None);
    assert_eq!(work.state, WorkState::Idle);
    follow(&mut work, &reply(vec![conflict()], "r1"), None);
    let key = work.conflict_order.expect("a key of its own");
    assert!(key > 5, "{key}");
    assert!(!work.sessions.iter().any(|mark| work.holds(mark)));
    // An order binds the sessions that called `project start` only.
    work.sessions
        .push(mark("s-start", crate::project::STARTING_ORDER));
    work.bind_starting(9);
    assert_eq!(work.sessions[2].order, 9);
    assert_eq!(work.sessions[0].order, 5);
}
