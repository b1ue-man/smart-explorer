use super::*;

fn unique_id() -> String {
    let mut bytes = [0u8; 8];
    getrandom::getrandom(&mut bytes).expect("random lock id");
    format!("{:016x}", u64::from_be_bytes(bytes))
}

#[test]
fn review_task_pair_lock_excludes_a_second_holder_until_dropped() {
    let id = unique_id();
    let first = PairLock::acquire(&id).expect("first holder");
    assert_eq!(first.id(), id);
    assert_eq!(
        PairLock::acquire(&id).unwrap_err().kind(),
        io::ErrorKind::WouldBlock
    );
    let cancel = AtomicBool::new(false);
    assert_eq!(
        PairLock::acquire_wait(&id, Duration::from_millis(50), &cancel)
            .unwrap_err()
            .kind(),
        io::ErrorKind::WouldBlock
    );
    cancel.store(true, Ordering::Release);
    assert_eq!(
        PairLock::acquire_wait(&id, Duration::from_secs(5), &cancel)
            .unwrap_err()
            .kind(),
        io::ErrorKind::Interrupted
    );
    drop(first);
    let again = PairLock::acquire(&id.to_ascii_uppercase()).expect("free again");
    assert_eq!(again.id(), id);
    assert_eq!(
        PairLock::acquire("not a hex id").unwrap_err().kind(),
        io::ErrorKind::InvalidInput
    );
}

#[test]
fn review_task_pair_lock_id_ignores_the_side_order() {
    let left = crate::vfs::LocalBackend::new("/left");
    let right = crate::vfs::LocalBackend::new("/right");
    let forward = pair_lock_id(&left, "/left/a", &right, "/right/b");
    assert_eq!(forward, pair_lock_id(&right, "/right/b", &left, "/left/a"));
    assert_ne!(forward, pair_lock_id(&left, "/left/a", &right, "/right/c"));
    assert_eq!(forward.len(), 16);
}

fn mark(id: &str) {
    super::super::freeze_marks::set(
        id,
        "hub",
        &super::super::freeze_marks::FreezeInfo {
            project_id: "p-1".into(),
            project_name: "Alpha".into(),
            device_name: "Laptop".into(),
            goal: "Login reparieren".into(),
            since_ms: 1,
        },
    )
    .expect("set mark");
}

#[test]
fn project_sync_task_pair_lock_refuses_a_frozen_pair_at_once() {
    let id = unique_id();
    mark(&id);
    let error = PairLock::acquire(&id).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::Other);
    let frozen = super::super::frozen_pair(&error).expect("FrozenPair");
    assert_eq!(frozen.project, "Alpha");
    assert_eq!(frozen.device, "Laptop");
    assert_eq!(frozen.goal, "Login reparieren");
    assert!(error.to_string().starts_with("Eingefroren: Projekt Alpha"));
    let cancel = AtomicBool::new(false);
    let started = Instant::now();
    let waited = PairLock::acquire_wait(&id, Duration::from_secs(30), &cancel).unwrap_err();
    assert!(super::super::frozen_pair(&waited).is_some());
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "a frozen pair returns without waiting for lock_wait"
    );
    // The refusal released the lock again: a reading taker gets it.
    drop(PairLock::acquire_for_reading(&id).expect("released after refusal"));
    // Identity migration: a run's guard under a marked old identity is
    // refused, a preview's reading guard is not (N7-03 Nr. 10).
    let guard = <PairLock as PairHeld>::acquire_alongside(&id).unwrap_err();
    assert!(super::super::frozen_pair(&guard).is_some());
    drop(<PairReadLock as PairHeld>::acquire_alongside(&id).expect("reading guard"));
    super::super::freeze_marks::clear(&id, "hub").unwrap();
    drop(PairLock::acquire(&id).expect("free after clear"));
}

#[test]
fn project_sync_task_pair_lock_checks_marks_after_try_lock() {
    let id = unique_id();
    hooks::set_after_try_lock(Some(Box::new(|lock_id: &str| mark(lock_id))));
    let result = PairLock::acquire(&id);
    hooks::set_after_try_lock(None);
    let error = result.expect_err("a mark set after try_lock still refuses");
    assert!(super::super::frozen_pair(&error).is_some());
    super::super::freeze_marks::clear(&id, "hub").unwrap();
}

#[test]
fn project_sync_task_probe_and_read_lock_ignore_marks_and_exclude_writers() {
    let id = unique_id();
    mark(&id);
    let cancel = AtomicBool::new(false);
    let probe = PairLock::try_acquire_ignoring_freeze(&id).expect("probe despite mark");
    assert_eq!(probe.id(), id);
    super::super::freeze_marks::clear(&id, "hub").unwrap();
    assert_eq!(
        PairLock::acquire(&id).unwrap_err().kind(),
        io::ErrorKind::WouldBlock,
        "the probe excludes a writing taker"
    );
    assert_eq!(
        PairLock::try_acquire_ignoring_freeze(&id)
            .unwrap_err()
            .kind(),
        io::ErrorKind::WouldBlock
    );
    probe.release();
    mark(&id);
    let probe = PairLock::acquire_ignoring_freeze_wait(&id, Duration::from_millis(50), &cancel)
        .expect("waiting probe despite mark");
    drop(probe);
    let read = PairLock::acquire_for_reading(&id).expect("reading despite mark");
    assert_eq!(PairHeld::id(&read), id);
    super::super::freeze_marks::clear(&id, "hub").unwrap();
    assert_eq!(
        PairLock::acquire(&id).unwrap_err().kind(),
        io::ErrorKind::WouldBlock,
        "the reading lock excludes a writing taker"
    );
    assert_eq!(
        PairLock::acquire_for_reading_wait(&id, Duration::from_millis(50), &cancel)
            .unwrap_err()
            .kind(),
        io::ErrorKind::WouldBlock
    );
    drop(read);
    mark(&id);
    let read = PairLock::acquire_for_reading_wait(&id, Duration::from_millis(50), &cancel)
        .expect("waiting reader despite mark");
    drop(read);
    super::super::freeze_marks::clear(&id, "hub").unwrap();
}
