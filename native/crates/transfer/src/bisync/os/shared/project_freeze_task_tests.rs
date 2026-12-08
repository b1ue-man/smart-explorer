//! Project Sync (plan C4): a freeze mark stops every writing taker of the
//! pair lock, reading takers still work, and a frozen refusal of a write
//! makes the run frozen instead of failed.
use super::sync_reliability_task_fixture::{clean, forward, Pair, TIME};
use super::*;
use crate::vfs::{Backend, BackendExtensions, LocalBackend, Scheme, VfsMeta};
use std::io::{self, Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};

/// Clears the hub mark of a pair when the test ends, also after a panic.
struct Mark(String);

impl Mark {
    fn set(lock_id: &str) -> Self {
        freeze_marks::set(
            lock_id,
            "hub",
            &freeze_marks::FreezeInfo {
                project_id: "p-1".into(),
                project_name: "Alpha".into(),
                device_name: "Laptop".into(),
                goal: "Login reparieren".into(),
                since_ms: TIME,
            },
        )
        .expect("set freeze mark");
        Self(lock_id.to_string())
    }
}

impl Drop for Mark {
    fn drop(&mut self) {
        let _ = freeze_marks::clear(&self.0, "hub");
    }
}

fn lock_id(pair: &Pair) -> String {
    pair_lock_id(&pair.a, &pair.roots[0], &pair.b, &pair.roots[1])
}

fn assert_frozen(out: &Outcome) {
    let text = out.frozen.as_deref().expect("frozen outcome");
    assert!(text.starts_with("Eingefroren: Projekt Alpha"), "{text}");
    assert!(out.errors.is_empty(), "{:?}", out.errors);
    assert_eq!(out.stats.errors, 0);
    assert!(!out.busy);
    let (outcome, result) = crate::syncjobs::classify_run(out, false, TIME);
    assert_eq!(outcome, crate::syncjobs::AttemptOutcome::Cancelled);
    assert!(result.note.starts_with("eingefroren: "), "{}", result.note);
}

#[test]
fn project_sync_task_run_on_frozen_pair_is_frozen_and_writes_nothing() {
    let pair = Pair::new();
    let globs = empty_globset();
    let filter = WalkFilter::basic(true, &globs);
    pair.put(PairSide::A, "a.txt", b"A", TIME);
    let mark = Mark::set(&lock_id(&pair));
    let out = pair.run(forward(), &filter);
    assert_frozen(&out);
    assert!(!pair.path(PairSide::B, "a.txt").exists());
    drop(mark);
    let out = pair.run(forward(), &filter);
    clean(&out);
    assert!(out.frozen.is_none());
    assert_eq!(pair.bytes(PairSide::B, "a.txt"), b"A");
}

#[test]
fn project_sync_task_mark_set_between_try_lock_and_check_stops_the_run() {
    let pair = Pair::new();
    let globs = empty_globset();
    let filter = WalkFilter::basic(true, &globs);
    pair.put(PairSide::A, "a.txt", b"A", TIME);
    let id = lock_id(&pair);
    let _mark = Mark(id.clone());
    let target = id.clone();
    pair_lock_hooks::set_after_try_lock(Some(Box::new(move |lock_id: &str| {
        if lock_id == target {
            std::mem::forget(Mark::set(lock_id));
        }
    })));
    let out = pair.run(forward(), &filter);
    pair_lock_hooks::set_after_try_lock(None);
    assert_frozen(&out);
    assert!(!pair.path(PairSide::B, "a.txt").exists());
}

#[test]
fn project_sync_task_readers_work_and_resolution_refuses_on_frozen_pair() {
    let pair = Pair::new();
    let globs = empty_globset();
    let filter = WalkFilter::basic(true, &globs);
    let opts = BisyncOptions {
        direction: Direction::Both,
        conflict: ConflictMode::FileLevel,
        compare: CompareMode::Checksum,
        ..forward()
    };
    pair.put(PairSide::A, "file.txt", b"original", TIME);
    clean(&pair.run(opts, &filter));
    pair.put(PairSide::A, "file.txt", b"alpha-newer-long", TIME + 20_000);
    pair.put(PairSide::B, "file.txt", b"bravo", TIME + 10_000);
    let out = pair.run(opts, &filter);
    assert_eq!(out.conflicts.len(), 1);
    let key = out.state.clone().expect("state key");
    let _mark = Mark::set(&lock_id(&pair));

    let planned = pair.preview(opts, &filter);
    assert!(planned.error.is_none(), "{:?}", planned.error);
    assert!(planned.state.is_some());
    let paths = recorded_original_paths_for_key(
        &pair.a,
        &pair.roots[0],
        &pair.b,
        &pair.roots[1],
        &key,
        "file.txt",
    )
    .expect("recorded paths on a frozen pair");
    assert_eq!(paths.rel_a, "file.txt");
    let pending = pending_merge_for_key(
        &pair.a,
        &pair.roots[0],
        &pair.b,
        &pair.roots[1],
        &key,
        "file.txt",
    )
    .expect("pending merge on a frozen pair");
    assert!(pending.is_none());

    let refused = resolve_recorded(
        &pair.a,
        &pair.roots[0],
        &pair.b,
        &pair.roots[1],
        &out.conflicts[0],
        true,
        None,
        &key,
        &pair.cancel,
        |_| {},
    )
    .expect_err("resolution writes and is refused");
    assert!(refused.to_string().starts_with("Eingefroren"), "{refused}");
    assert!(frozen_pair(&refused).is_some());
    assert_eq!(pair.bytes(PairSide::B, "file.txt"), b"bravo");
}

#[test]
fn project_sync_task_frozen_write_refusal_makes_the_run_frozen() {
    let dir = tempfile::tempdir().unwrap();
    let roots = [dir.path().join("a"), dir.path().join("b")];
    for root in &roots {
        std::fs::create_dir(root).unwrap();
    }
    let roots = roots.map(|path| path.to_str().unwrap().replace('\\', "/"));
    let a = FrozenHost::new(roots[0].clone());
    let b = FrozenHost::new(roots[1].clone());
    let cancel = AtomicBool::new(false);
    let globs = empty_globset();
    let filter = WalkFilter::basic(true, &globs);
    std::fs::write(format!("{}/seed.txt", roots[0]), b"seed").unwrap();
    let seeded = run(&a, &roots[0], &b, &roots[1], forward(), &cancel, &filter);
    clean(&seeded);
    std::fs::write(format!("{}/new.txt", roots[0]), b"new").unwrap();
    b.refuse.store(true, Ordering::Release);
    let out = run(&a, &roots[0], &b, &roots[1], forward(), &cancel, &filter);
    b.refuse.store(false, Ordering::Release);
    let text = out.frozen.as_deref().expect("frozen by the write refusal");
    assert!(text.starts_with("Eingefroren"), "{text}");
    assert!(out.errors.is_empty(), "{:?}", out.errors);
    assert_eq!(out.stats.errors, 0);
    assert_eq!(
        crate::syncjobs::classify_run(&out, false, TIME).0,
        crate::syncjobs::AttemptOutcome::Cancelled
    );
    assert!(!std::path::Path::new(&format!("{}/new.txt", roots[1])).exists());
    for state in [&seeded.state, &out.state].into_iter().flatten() {
        let _ = forget_pair_state(&state.pair_id);
    }
}

/// Local I/O whose staged file writes a share host refuses as frozen
/// (`PermissionDenied` carrying `FrozenPair`, plan B7-04) while `refuse` is set.
struct FrozenHost {
    inner: LocalBackend,
    root: String,
    refuse: AtomicBool,
}

impl FrozenHost {
    fn new(root: String) -> Self {
        Self {
            inner: LocalBackend::new(&root),
            root,
            refuse: AtomicBool::new(false),
        }
    }

    fn refusal(&self, path: &str) -> io::Result<()> {
        if self.refuse.load(Ordering::Acquire) && !path.contains(REPLICA_MARKER_NAME) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                FrozenPair::new("Alpha", "Laptop", "Login reparieren"),
            ));
        }
        Ok(())
    }
}

impl Backend for FrozenHost {
    fn scheme(&self) -> Scheme {
        self.inner.scheme()
    }
    fn root_display(&self) -> String {
        self.root.clone()
    }
    fn state_identity(&self) -> String {
        format!("frozen-task:{}", self.root)
    }
    fn namespace_identity(&self) -> String {
        self.inner.namespace_identity()
    }
    fn extensions(&self) -> Option<&dyn BackendExtensions> {
        Some(self)
    }
    fn list_dir(&self, path: &str) -> io::Result<Vec<VfsMeta>> {
        self.inner.list_dir(path)
    }
    fn stat(&self, path: &str) -> io::Result<VfsMeta> {
        self.inner.stat(path)
    }
    fn open_read(&self, path: &str) -> io::Result<Box<dyn Read + Send>> {
        self.inner.open_read(path)
    }
    fn open_write(&self, path: &str) -> io::Result<Box<dyn Write + Send>> {
        self.refusal(path)?;
        self.inner.open_write(path)
    }
    fn open_write_new(&self, path: &str) -> io::Result<Box<dyn Write + Send>> {
        self.refusal(path)?;
        self.inner.open_write_new(path)
    }
    fn open_write_copy_stage_sized(
        &self,
        path: &str,
        size: u64,
    ) -> io::Result<Box<dyn Write + Send>> {
        self.refusal(path)?;
        self.inner.open_write_copy_stage_sized(path, size)
    }
    fn rename(&self, source: &str, destination: &str) -> io::Result<()> {
        self.inner.rename(source, destination)
    }
    fn rename_no_replace(&self, source: &str, destination: &str) -> io::Result<()> {
        self.inner.rename_no_replace(source, destination)
    }
    fn promote_staged(&self, stage: &str, destination: &str) -> io::Result<()> {
        self.inner.promote_staged(stage, destination)
    }
    fn promote_staged_no_replace(&self, stage: &str, destination: &str) -> io::Result<()> {
        self.inner.promote_staged_no_replace(stage, destination)
    }
    fn remove_file(&self, path: &str) -> io::Result<()> {
        self.inner.remove_file(path)
    }
    fn remove_dir(&self, path: &str) -> io::Result<()> {
        self.inner.remove_dir(path)
    }
    fn mkdir_all(&self, path: &str) -> io::Result<()> {
        self.inner.mkdir_all(path)
    }
    fn discard_copy_stage(&self, path: &str) -> io::Result<()> {
        self.inner.discard_copy_stage(path)
    }
    fn rename_overwrites(&self) -> bool {
        true
    }
    fn case_sensitive_paths(&self, root: &str) -> bool {
        self.inner.case_sensitive_paths(root)
    }
    // Skip local-only shortcuts so the refusal passes the shared VFS boundary.
    fn is_local(&self) -> bool {
        false
    }
}

impl BackendExtensions for FrozenHost {
    fn list_dir_tolerant(&self, path: &str) -> io::Result<crate::vfs::VfsListing> {
        Ok(crate::vfs::VfsListing::complete(self.list_dir(path)?))
    }
    fn open_read_regular(&self, path: &str, id: Option<&str>) -> io::Result<Box<dyn Read + Send>> {
        crate::vfs::open_read_regular(&self.inner, path, id)
    }
    fn finish_stage(
        &self,
        path: &str,
        finish: crate::vfs::StageFinish,
    ) -> io::Result<crate::vfs::StageFinished> {
        crate::vfs::finish_stage(&self.inner, path, finish)
    }
    fn confirm_namespace(&self, path: &str) -> io::Result<bool> {
        crate::vfs::confirm_namespace(&self.inner, path)
    }
    fn target_limits(&self, path: &str) -> crate::vfs::TargetLimits {
        crate::vfs::target_limits(&self.inner, path)
    }
    fn volume_identity(&self, path: &str) -> io::Result<Option<crate::vfs::VolumeIdentity>> {
        crate::vfs::volume_identity(&self.inner, path)
    }
}
