//! The snapshot walk applies a setup's `keep` and `fixed` rules (plan
//! docs/plaene/2026-12-08-project-sync C3, M5): a re-included folder below
//! an excluded one is walked on a local and a remote side alike, and a fixed
//! host setting is never transferred, not even with a `!` line for it.
use super::super::test_remote::{FakeRemote, REMOTE_ROOT};
use super::super::*;
use super::walk_snapshot;
use crate::syncjobs::SyncJob;
use crate::vfs::LocalBackend;
use std::path::Path;
use std::sync::atomic::AtomicBool;

fn forward(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn write(root: &Path, rel: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, rel.as_bytes()).unwrap();
}

fn lines(patterns: &[&str]) -> Vec<String> {
    patterns.iter().map(|pattern| pattern.to_string()).collect()
}

fn tree_of(backend: &dyn crate::vfs::Backend, root: &str, filter: &WalkFilter) -> Vec<String> {
    let cancel = AtomicBool::new(false);
    let snapshot = walk_snapshot(
        backend,
        root,
        &cancel,
        filter,
        HashMode::None,
        None,
        false,
        false,
    )
    .unwrap();
    snapshot.tree.keys().cloned().collect()
}

#[test]
fn project_sync_task_walk_enters_reincluded_folders_only() {
    let root = tempfile::tempdir().unwrap();
    for rel in [
        "node_modules/pkg/index.js",
        "node_modules/other/x.js",
        "node_modules/top.js",
        "src/a.rs",
        "native/src/bin/se.rs",
        "native/target/debug/se",
        "src/gen/build/out.o",
        "src/main/build/res.txt",
    ] {
        write(root.path(), rel);
    }
    let mut job = SyncJob::new("keep".into(), forward(root.path()), "/elsewhere".into());
    job.ignore = lines(&["**/node_modules", "**/target", "**/bin", "**/build"]);
    job.keep = lines(&[
        "!node_modules/pkg",
        "!**/src/**/bin",
        "!**/src/**/build",
        "src/gen/build",
    ]);
    let ignore = job.checked_ignore().unwrap();
    let filter = ignore.walk_filter(true, (0, 0, 0, 0));
    let expected = [
        "native/src/bin/se.rs",
        "node_modules/pkg/index.js",
        "src/a.rs",
        "src/main/build/res.txt",
    ];
    let local = LocalBackend::new(&forward(root.path()));
    assert_eq!(tree_of(&local, &forward(root.path()), &filter), expected);
    let remote = FakeRemote::new(root.path(), "keep");
    assert_eq!(tree_of(&remote, REMOTE_ROOT, &filter), expected);

    // Without `keep` the same `ignore` leaves the whole folder out, as before.
    let plain = WalkFilter::basic(true, &ignore.globs);
    let tree = tree_of(&local, &forward(root.path()), &plain);
    assert_eq!(tree, ["src/a.rs"]);
}

#[test]
fn project_sync_task_fixed_host_setting_is_never_transferred() {
    let a = tempfile::tempdir().unwrap();
    let b = tempfile::tempdir().unwrap();
    let versions = tempfile::tempdir().unwrap();
    write(a.path(), ".claude/settings.json");
    write(a.path(), ".claude/commands/x.md");
    let (ra, rb) = (forward(a.path()), forward(b.path()));
    let mut job = SyncJob::new("fixed".into(), ra.clone(), rb.clone());
    job.ignore = lines(&["**/.claude/settings.json"]);
    job.keep = lines(&["!.claude/settings.json"]);
    job.fixed = lines(&["**/.claude/settings.json"]);
    let ignore = job.checked_ignore().unwrap();
    let filter = ignore.walk_filter(true, (0, 0, 0, 0));
    let (side_a, side_b) = (LocalBackend::new(&ra), LocalBackend::new(&rb));
    let cancel = AtomicBool::new(false);
    let at = walk_files(&side_a, &ra, &cancel, &filter, HashMode::None, None).unwrap();
    let bt = walk_files(&side_b, &rb, &cancel, &filter, HashMode::None, None).unwrap();
    assert_eq!(at.keys().collect::<Vec<_>>(), [".claude/commands/x.md"]);
    let opts = BisyncOptions::default();
    let (actions, conflicts, _) = plan(&at, &bt, &Baseline::new(), opts);
    assert!(conflicts.is_empty());
    let mut errors = Vec::new();
    apply(
        &actions,
        &side_a,
        &ra,
        &side_b,
        &rb,
        opts,
        versions.path(),
        &mut errors,
        &cancel,
    );
    assert!(errors.is_empty(), "{errors:?}");
    assert!(b.path().join(".claude/commands/x.md").is_file());
    assert!(!b.path().join(".claude/settings.json").exists());
}
