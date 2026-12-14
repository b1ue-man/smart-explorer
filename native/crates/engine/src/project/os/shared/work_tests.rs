use super::*;
use crate::project::core::types::{ProjectShared, Role};
use crate::project::core::work::{FreezeState, PairFreeze, WorkFile};

fn project(dir: &Path, role: Role) -> (ProjectStore, ProjectRecord) {
    let store = ProjectStore::at(dir.join("projects"));
    let root = dir.join("demo");
    std::fs::create_dir_all(root.join("src")).unwrap();
    let id = crate::project::os::store::new_project_id().unwrap();
    let mut shared = ProjectShared::new(id.clone(), "Demo".into(), "dev-hub".into(), "PC".into());
    shared.work_folders = vec!["src".into()];
    let record = ProjectRecord {
        id,
        name: "Demo".into(),
        root: root.to_string_lossy().into_owned(),
        role,
        hub_device_id: "dev-hub".into(),
        members: Vec::new(),
        shared: Some(shared),
        protection: Default::default(),
    };
    store.save(&record).unwrap();
    (store, record)
}

fn set_state(store: &ProjectStore, id: &str, change: impl FnOnce(&mut WorkFile)) {
    store
        .update_work(id, |work| {
            change(work);
            Ok(())
        })
        .unwrap();
}

fn active(seq: i64) -> WorkState {
    WorkState::Active {
        seq,
        goal: "Parser".into(),
        reason: "Fehler".into(),
        since_ms: seq,
    }
}

#[test]
fn project_sync_task_write_check_follows_order_host_lock_and_pair_confirmation() {
    let dir = tempfile::tempdir().unwrap();
    let (store, record) = project(dir.path(), Role::Member);
    let root = Path::new(&record.root);
    let inside = root.join("src").join("main.rs");
    let outside = root.join("docs").join("x.md");

    // Without an order: allowed, with the interruption hint inside a work folder.
    let idle = write_check_local_in(&store, &inside, Change::Entry)
        .unwrap()
        .unwrap();
    assert!(
        idle.allowed
            && idle
                .hint
                .as_deref()
                .unwrap()
                .contains("Kein Arbeitsauftrag")
    );
    assert!(
        write_check_local_in(&store, &dir.path().join("elsewhere"), Change::Entry)
            .unwrap()
            .is_none()
    );

    // Member, active, a writer of another device holds the host lock: refused.
    set_state(&store, &record.id, |work| work.state = active(10));
    let holder = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(store.host_lock_path(&record.id))
        .unwrap();
    holder.lock_shared().unwrap();
    let held = write_check_local_in(&store, &inside, Change::Entry)
        .unwrap()
        .unwrap();
    assert!(!held.allowed && held.hint.unwrap().contains("Übertragung"));
    drop(holder);
    // Once the writer closed, the check notes `host_quiet` and allows.
    let quiet = write_check_local_in(&store, &inside, Change::Entry)
        .unwrap()
        .unwrap();
    assert!(quiet.allowed && quiet.hint.is_none());
    assert_eq!(
        store.work_file(&record.id).unwrap().host_quiet_seq,
        Some(10)
    );
    // Outside the work folders during an order: refused (T6).
    assert!(
        !write_check_local_in(&store, &outside, Change::Entry)
            .unwrap()
            .unwrap()
            .allowed
    );
    // `Submitted` writes like without an order.
    set_state(&store, &record.id, |work| {
        work.state = WorkState::Submitted {
            seq: 11,
            request_id: "r".into(),
        }
    });
    assert!(
        write_check_local_in(&store, &outside, Change::Entry)
            .unwrap()
            .unwrap()
            .allowed
    );
}

#[test]
fn project_sync_task_hub_write_waits_for_its_pair_confirmation() {
    let dir = tempfile::tempdir().unwrap();
    let (store, mut record) = project(dir.path(), Role::Hub);
    record.role = Role::Hub;
    let inside = Path::new(&record.root).join("src").join("main.rs");
    let random = crate::project::os::store::new_project_id().unwrap();
    let lock_id = &random[..16];
    let pair = PairFreeze {
        job_id: "prj-test".into(),
        lock_id: lock_id.into(),
        device_id: "dev-x".into(),
        folder: "src".into(),
        state: FreezeState::Pending {
            cause: freeze::NOT_PROBED.into(),
        },
        seq: 20,
        previous_lock_id: None,
    };
    set_state(&store, &record.id, |work| {
        work.state = active(20);
        work.host_quiet_seq = Some(20);
        work.lock_ids.insert("prj-test".into(), lock_id.into());
        work.pairs = vec![pair];
    });
    // No mark `hub`: the pair stays pending and writing is refused.
    let refused = write_check_local_in(&store, &inside, Change::Entry)
        .unwrap()
        .unwrap();
    assert!(!refused.allowed && refused.hint.unwrap().contains("nicht bestätigt"));
    // Mark set and the pair lock held by a run that began earlier: pending.
    let info = freeze::info(&record, "PC", "Parser", 20);
    crate::bisync::freeze_marks::set(lock_id, super::super::jobs::HUB_REASON, &info).unwrap();
    let run = crate::bisync::PairLock::try_acquire_ignoring_freeze(lock_id).unwrap();
    assert!(
        !write_check_local_in(&store, &inside, Change::Entry)
            .unwrap()
            .unwrap()
            .allowed
    );
    // The run ended: the check confirms locally and allows.
    drop(run);
    assert!(
        write_check_local_in(&store, &inside, Change::Entry)
            .unwrap()
            .unwrap()
            .allowed
    );
    let work = store.work_file(&record.id).unwrap();
    assert_eq!(work.pairs[0].state, FreezeState::Confirmed);
    // A writing taker of the pair lock now gets the freeze.
    let error = crate::bisync::PairLock::acquire(lock_id).unwrap_err();
    assert!(crate::bisync::frozen_pair(&error).is_some());
    crate::bisync::freeze_marks::clear(lock_id, super::super::jobs::HUB_REASON).unwrap();
}

#[test]
fn project_sync_task_hub_pair_confirms_only_under_its_current_lock_id() {
    let dir = tempfile::tempdir().unwrap();
    let (store, mut record) = project(dir.path(), Role::Hub);
    record.role = Role::Hub;
    let inside = Path::new(&record.root).join("src").join("main.rs");
    let first = crate::project::os::store::new_project_id().unwrap();
    let second = crate::project::os::store::new_project_id().unwrap();
    let (old_id, new_id) = (&first[..16], &second[..16]);
    let hub = super::super::jobs::HUB_REASON;
    let marked = |id: &str| freeze::has_mark(id, hub).unwrap();
    // A confirmed pair under the old ID; the current ID (a joining `start`,
    // a run) is another one now (Tor 2 R2-B-01).
    let pair = PairFreeze {
        job_id: "prj-test".into(),
        lock_id: old_id.into(),
        device_id: "dev-x".into(),
        folder: "src".into(),
        state: FreezeState::Confirmed,
        seq: 30,
        previous_lock_id: None,
    };
    set_state(&store, &record.id, |work| {
        work.state = active(30);
        work.host_quiet_seq = Some(30);
        work.lock_ids.insert("prj-test".into(), new_id.into());
        work.pairs = vec![pair];
    });
    let info = freeze::info(&record, "PC", "Parser", 30);
    crate::bisync::freeze_marks::set(old_id, hub, &info).unwrap();
    // A run under the new ID holds its lock from before: `write_check`
    // alone (no tick) moves the pair and its mark, and keeps it pending.
    let run = crate::bisync::PairLock::try_acquire_ignoring_freeze(new_id).unwrap();
    let held = write_check_local_in(&store, &inside, Change::Entry)
        .unwrap()
        .unwrap();
    assert!(!held.allowed, "{held:?}");
    let work = store.work_file(&record.id).unwrap();
    assert_eq!(work.pairs[0].lock_id, new_id);
    assert_eq!(work.pairs[0].previous_lock_id.as_deref(), Some(old_id));
    assert!(matches!(work.pairs[0].state, FreezeState::Pending { .. }));
    assert!(marked(new_id) && marked(old_id), "both marks while pending");
    // The run ended: confirmed under the new ID, the old mark goes.
    drop(run);
    assert!(
        write_check_local_in(&store, &inside, Change::Entry)
            .unwrap()
            .unwrap()
            .allowed
    );
    let work = store.work_file(&record.id).unwrap();
    assert_eq!(work.pairs[0].state, FreezeState::Confirmed);
    assert_eq!(work.pairs[0].lock_id, new_id);
    assert!(work.pairs[0].previous_lock_id.is_none());
    assert!(marked(new_id) && !marked(old_id));
    // A writing taker under the new ID gets the freeze.
    let error = crate::bisync::PairLock::acquire(new_id).unwrap_err();
    assert!(crate::bisync::frozen_pair(&error).is_some());
    freeze::clear_reason([old_id, new_id], hub).unwrap();
}

#[test]
fn project_sync_task_hub_mark_under_an_intermediate_lock_id_goes() {
    let dir = tempfile::tempdir().unwrap();
    let (store, record) = project(dir.path(), Role::Hub);
    let ids: Vec<String> = (0..3)
        .map(|_| crate::project::os::store::new_project_id().unwrap()[..16].to_owned())
        .collect();
    let (a, b, c) = (ids[0].as_str(), ids[1].as_str(), ids[2].as_str());
    let hub = super::super::jobs::HUB_REASON;
    let marked = |id: &str| freeze::has_mark(id, hub).unwrap();
    // A confirmed pair under A; the current ID is B now.
    let pair = PairFreeze {
        job_id: "prj-test".into(),
        lock_id: a.into(),
        device_id: "dev-x".into(),
        folder: "src".into(),
        state: FreezeState::Confirmed,
        seq: 40,
        previous_lock_id: None,
    };
    set_state(&store, &record.id, |work| {
        work.state = active(40);
        work.host_quiet_seq = Some(40);
        work.lock_ids.insert("prj-test".into(), b.into());
        work.pairs = vec![pair];
    });
    let info = freeze::info(&record, "PC", "Parser", 40);
    crate::bisync::freeze_marks::set(a, hub, &info).unwrap();
    // A run holds the lock under B: the pair moves to B and stays pending.
    let run = crate::bisync::PairLock::try_acquire_ignoring_freeze(b).unwrap();
    confirm(&store, &record.id).unwrap();
    let work = store.work_file(&record.id).unwrap();
    assert_eq!(work.pairs[0].lock_id, b);
    assert_eq!(work.pairs[0].previous_lock_id.as_deref(), Some(a));
    assert!(marked(a) && marked(b));
    // Tor 2 R22-N-01: the tick's step takes the next ID C while the pair is
    // still pending under B. The pair was never confirmed under B, so its
    // mark there goes at once; A stays until the confirmation under C.
    let fresh = std::collections::BTreeMap::from([("prj-test".to_owned(), c.to_owned())]);
    store
        .update_work(&record.id, |work| {
            freeze::relocate_locked(work, &fresh, Some(&info))
        })
        .unwrap();
    let work = store.work_file(&record.id).unwrap();
    assert_eq!(work.pairs[0].lock_id, c);
    assert_eq!(work.pairs[0].previous_lock_id.as_deref(), Some(a));
    assert!(marked(c) && marked(a));
    assert!(!marked(b), "the mark under the intermediate ID stayed");
    drop(run);
    // Confirmed under C: the mark under A goes, only C's stays.
    assert!(confirm(&store, &record.id).unwrap().is_empty());
    let work = store.work_file(&record.id).unwrap();
    assert_eq!(work.pairs[0].state, FreezeState::Confirmed);
    assert!(work.pairs[0].previous_lock_id.is_none());
    assert!(marked(c) && !marked(a) && !marked(b));
    // `submit` clears the project's marks: none is left under any of them.
    freeze::clear_hub_marks(&work).unwrap();
    assert!(!marked(a) && !marked(b) && !marked(c));
    freeze::clear_reason([a, b, c], hub).unwrap();
}
