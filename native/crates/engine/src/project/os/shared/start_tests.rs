use std::path::Path;
use std::sync::Arc;

use super::*;
use crate::project::core::files::Request;
use crate::project::core::types::{Member, ProjectShared, Role};
use crate::project::os::shared_files;
use crate::project::os::signed_io::test_keys;
use crate::project::os::store::{new_project_id, ProjectStore};

fn short() -> StartWaits {
    StartWaits {
        host: Duration::from_millis(200),
        pairs: Duration::from_millis(300),
        answer: Duration::from_millis(300),
    }
}

fn record(dir: &Path, role: Role, other: &Path) -> ProjectRecord {
    let id = new_project_id().unwrap();
    let root = dir.join("own");
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::create_dir_all(other.join("src")).unwrap();
    let mut shared = ProjectShared::new(id.clone(), "Demo".into(), "dev-hub".into(), "PC".into());
    shared.work_folders = vec!["src".into()];
    let other_id = if role == Role::Hub {
        "dev-x"
    } else {
        "dev-hub"
    };
    ProjectRecord {
        id,
        name: "Demo".into(),
        root: root.to_string_lossy().into_owned(),
        role,
        hub_device_id: "dev-hub".into(),
        members: vec![Member {
            device_id: other_id.into(),
            label: "Laptop".into(),
            location: other.to_string_lossy().into_owned(),
        }],
        shared: Some(shared),
        protection: Default::default(),
    }
}

#[test]
fn project_sync_task_hub_start_reports_a_held_pair_as_pending() {
    let dir = tempfile::tempdir().unwrap();
    let (hub, _, _) = test_keys();
    let store = ProjectStore::at(dir.path().join("projects"));
    let record = record(dir.path(), Role::Hub, &dir.path().join("member"));
    store.save(&record).unwrap();
    let env = Env::new(store.clone(), Arc::new(hub), Vec::new(), "PC");
    let setups = jobs::wanted(&record, &[]).unwrap();
    let lock_id = jobs::lock_id(&setups[0].job).unwrap();
    // A run of the pair holds its lock from before the order.
    let run = crate::bisync::PairLock::try_acquire_ignoring_freeze(&lock_id).unwrap();
    let cancel = AtomicBool::new(false);
    let report = start_in(&env, "Demo", "Parser", "Fehler", short(), &cancel).unwrap();
    assert!(!report.joined && report.state.is_active());
    assert!(matches!(
        &report.pairs[0].state,
        FreezeState::Pending { cause } if cause.contains("Paarsperre")
    ));
    assert_eq!(report.reread_hint, REREAD_HINT);
    // Writing into the work folder stays refused until confirmed.
    let inside = Path::new(&record.root).join("src").join("a.rs");
    let check = super::super::work::write_check_local_in(
        &store,
        &inside,
        crate::project::core::policy::Change::Entry,
    )
    .unwrap()
    .unwrap();
    assert!(!check.allowed);
    drop(run);
    // A second start joins the order and confirms the pair now.
    let joined = start_in(&env, "Demo", "anderes Ziel", "Grund", short(), &cancel).unwrap();
    assert!(joined.joined);
    assert_eq!(joined.state.goal(), Some("Parser"));
    assert_eq!(joined.pairs[0].state, FreezeState::Confirmed);
    // `start` in `Submitting` is refused.
    store
        .update_work(&record.id, |work| {
            work.state = WorkState::Submitting { seq: 1 };
            Ok(())
        })
        .unwrap();
    assert!(start_in(&env, "Demo", "x", "y", short(), &cancel).is_err());
    freeze::clear_hub_marks(&store.work_file(&record.id).unwrap()).unwrap();
}

#[test]
fn project_sync_task_member_start_without_hub_answer_still_allows_work() {
    let dir = tempfile::tempdir().unwrap();
    let (_, member, _) = test_keys();
    let store = ProjectStore::at(dir.path().join("projects"));
    let record = record(dir.path(), Role::Member, &dir.path().join("hub"));
    store.save(&record).unwrap();
    let env = Env::new(store.clone(), Arc::new(member), Vec::new(), "Laptop");
    // Open conflicts with a resolve request the hub has not acknowledged
    // (N7-03 Nr. 9): the new order withdraws it and says so.
    store
        .update_work(&record.id, |work| {
            work.state = WorkState::Conflicts {
                conflicts: Vec::new(),
                waiting_for_hub: false,
            };
            work.requests = vec![Request {
                id: "r-1".into(),
                kind: RequestKind::Resolve {
                    path: "src/a.rs".into(),
                    keep: crate::project::core::work::Keep::This,
                },
            }];
            Ok(())
        })
        .unwrap();
    let cancel = AtomicBool::new(false);
    let report = start_in(&env, "Demo", "Parser", "Fehler", short(), &cancel).unwrap();
    assert!(report.host_quiet);
    assert!(report.hub_answer.is_none());
    assert!(report.notes.iter().any(|note| note.contains("ausstehend")));
    assert!(
        report
            .notes
            .iter()
            .any(|note| note.contains("zurückgezogen") && note.contains("src/a.rs (this)")),
        "{:?}",
        report.notes
    );
    let work = store.work_file(&record.id).unwrap();
    assert!(work.requests.is_empty(), "{:?}", work.requests);
    assert!(work
        .results
        .iter()
        .any(|result| result.request_id == "r-1" && !result.ok && !result.waiting));
    // The frozen state for the hub lies signed in the own folder.
    let state = shared_files::state_path(&record.root, "dev-x");
    assert!(Path::new(&state).exists());
    let inside = Path::new(&record.root).join("src").join("a.rs");
    let check = super::super::work::write_check_local_in(
        &store,
        &inside,
        crate::project::core::policy::Change::Entry,
    )
    .unwrap()
    .unwrap();
    assert!(check.allowed);
    // `start` in `Submitted` is refused.
    store
        .update_work(&record.id, |work| {
            work.state = WorkState::Submitted {
                seq: 2,
                request_id: "r".into(),
            };
            Ok(())
        })
        .unwrap();
    assert!(start_in(&env, "Demo", "x", "y", short(), &cancel)
        .unwrap_err()
        .contains("Abgabe läuft"));
}

#[test]
fn project_sync_task_joining_start_moves_pairs_to_the_current_lock_id() {
    let dir = tempfile::tempdir().unwrap();
    let (hub, _, _) = test_keys();
    let store = ProjectStore::at(dir.path().join("projects"));
    let record = record(dir.path(), Role::Hub, &dir.path().join("member"));
    store.save(&record).unwrap();
    let env = Env::new(store.clone(), Arc::new(hub), Vec::new(), "PC");
    let setups = jobs::wanted(&record, &[]).unwrap();
    let current = jobs::lock_id(&setups[0].job).unwrap();
    let cancel = AtomicBool::new(false);
    let report = start_in(&env, "Demo", "Parser", "Fehler", short(), &cancel).unwrap();
    assert_eq!(report.pairs[0].state, FreezeState::Confirmed);
    // The pair and its mark sit under an older ID; the backend identity
    // changed since (Tor 2 R2-B-01).
    let random = new_project_id().unwrap();
    let old = &random[..16];
    let hub_mark = |id: &str| freeze::has_mark(id, jobs::HUB_REASON).unwrap();
    let info = freeze::info(&record, "PC", "Parser", 1);
    crate::bisync::freeze_marks::set(old, jobs::HUB_REASON, &info).unwrap();
    freeze::clear_reason([current.as_str()], jobs::HUB_REASON).unwrap();
    store
        .update_work(&record.id, |work| {
            work.pairs[0].lock_id = old.into();
            work.lock_ids
                .insert(work.pairs[0].job_id.clone(), old.into());
            Ok(())
        })
        .unwrap();
    // A joining start takes the fresh ID with the pair: the mark moves, the
    // pair is confirmed under the current ID only, the old mark goes.
    let joined = start_in(&env, "Demo", "anderes Ziel", "Grund", short(), &cancel).unwrap();
    assert!(joined.joined);
    assert_eq!(joined.pairs[0].lock_id, current);
    assert_eq!(joined.pairs[0].state, FreezeState::Confirmed);
    assert!(joined.pairs[0].previous_lock_id.is_none());
    assert!(hub_mark(&current) && !hub_mark(old));
    freeze::clear_hub_marks(&store.work_file(&record.id).unwrap()).unwrap();
    freeze::clear_reason([old], jobs::HUB_REASON).unwrap();
}
