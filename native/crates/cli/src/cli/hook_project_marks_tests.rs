//! The marks of `project submit` without a running order (plan C6; Tor 2
//! R32-N-01, R33-N-01, R33-N-02), split from `hook_project_tests.rs`: the
//! hook notes them, the fixture binds them as the engine does.
use super::{order, Fixture, ID};
use crate::project::{self, WorkState};

fn conflicts() -> WorkState {
    WorkState::Conflicts {
        conflicts: Vec::new(),
        waiting_for_hub: false,
    }
}

fn order_of(f: &Fixture, session: &str) -> Option<i64> {
    f.store
        .work_file(ID)
        .unwrap()
        .sessions
        .into_iter()
        .find(|mark| mark.session_id == session)
        .map(|mark| mark.order)
}

#[test]
fn project_sync_task_hook_submit_marks_wait_for_their_submit() {
    let f = Fixture::new();
    // In `Conflicts` the submit notes the conflicts' key: they hold the
    // session before the submit changes the state, also when it fails
    // before (R33-N-02); its submit binds it, so the conflicts it leaves
    // hold it again (R32-N-01).
    f.set_state(conflicts());
    let key = f.store.work_file(ID).unwrap().conflict_order;
    assert!(key.is_some_and(|key| key > 0), "{key:?}");
    f.action("s-again", "submit");
    assert_eq!(order_of(&f, "s-again"), key);
    assert!(f.stop("s-again", 1).unwrap().contains("`project resolve`"));
    f.set_state(WorkState::Submitting { seq: 20 });
    f.set_state(conflicts());
    assert!(f.stop("s-again", 2).unwrap().contains("`project resolve`"));

    // From `Idle` the submit notes an open mark of its own, which a start
    // does not bind: an order started while the submit waits for the
    // project lock holds the starting session, not the one of the submit
    // it then refuses (R33-N-01); that session's stop drops the mark.
    f.set_state(WorkState::Idle);
    f.action("s-refused", "submit");
    f.action("s-start", "start");
    assert_eq!(order_of(&f, "s-refused"), Some(project::SUBMITTING_ORDER));
    assert_eq!(order_of(&f, "s-start"), Some(project::STARTING_ORDER));
    f.set_state(order(25));
    assert_eq!(order_of(&f, "s-refused"), Some(project::SUBMITTING_ORDER));
    assert_eq!(order_of(&f, "s-start"), Some(25));
    assert!(f.stop("s-start", 1).is_some());
    assert_eq!(f.stop("s-refused", 1), None);
    assert_eq!(order_of(&f, "s-refused"), None);

    // A submit from `Idle` binds its open mark to the order it takes; the
    // running submit holds the session.
    f.set_state(WorkState::Idle);
    f.action("s-idle", "submit");
    f.set_state(WorkState::Submitting { seq: 30 });
    assert_eq!(order_of(&f, "s-idle"), Some(30));
    assert!(f.stop("s-idle", 1).unwrap().contains("Abgabe"));
}
