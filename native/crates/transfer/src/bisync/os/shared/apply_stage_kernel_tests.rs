//! Copies without a digest consumer go through the kernel (G4 MS4), copies
//! with one keep streaming their MD5; both publish exactly the source bytes.
use super::super::apply_guard::ExpectedFile;
use super::super::apply_transaction::copy;
use super::super::types::{BisyncOptions, PairSide, Throttle};
use super::super::versions::VersionSide;
use crate::vfs::{LocalBackend, StageDurability};
use std::sync::atomic::AtomicBool;

fn slash(path: &std::path::Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// Copies `source/file.bin` to `target/file.bin` and returns the outcome.
fn copy_once(opts: BisyncOptions, throttle: &Throttle, bytes: &[u8]) -> super::CopyOutcome {
    let source = tempfile::tempdir().unwrap();
    let target = tempfile::tempdir().unwrap();
    std::fs::write(source.path().join("file.bin"), bytes).unwrap();
    let backend = LocalBackend::new("/");
    let root = slash(target.path());
    let side = VersionSide {
        side: PairSide::B,
        backend: &backend,
        root: &root,
    };
    let cancel = AtomicBool::new(false);
    let outcome = copy(
        &backend,
        &slash(&source.path().join("file.bin")),
        ExpectedFile::Unknown,
        &side,
        &slash(&target.path().join("file.bin")),
        ExpectedFile::Missing,
        "file.bin",
        opts,
        None,
        StageDurability::Now,
        throttle,
        &cancel,
        None,
        |_| {},
        |_| {},
    )
    .map_err(|error| error.into_io())
    .unwrap();
    assert_eq!(
        std::fs::read(target.path().join("file.bin")).unwrap(),
        bytes
    );
    let staged: Vec<_> = std::fs::read_dir(target.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(staged.len(), 1, "no stage is left behind: {staged:?}");
    outcome
}

fn data() -> Vec<u8> {
    (0..3 * 1024 * 1024 + 7).map(|n| (n % 253) as u8).collect()
}

#[test]
fn speed_task_sync_copy_without_digest_consumer_skips_the_md5() {
    let bytes = data();
    let outcome = copy_once(BisyncOptions::default(), &Throttle::new(0), &bytes);
    assert_eq!(outcome.bytes, bytes.len() as u64);
    assert_eq!(outcome.destination.size, bytes.len() as u64);
    assert_eq!(outcome.source.hash, 0, "no digest was computed or recorded");
    assert_eq!(outcome.destination.hash, 0);
}

#[test]
fn speed_task_sync_verified_copy_keeps_its_streamed_digest() {
    let bytes = data();
    let opts = BisyncOptions {
        verify: true,
        ..Default::default()
    };
    let outcome = copy_once(opts, &Throttle::new(0), &bytes);
    assert_eq!(outcome.digest, md5::compute(&bytes).0);
    assert_ne!(outcome.destination.hash, 0);
}

#[test]
fn speed_task_sync_bandwidth_limit_keeps_the_limited_stream() {
    let bytes = data();
    // A limit above the file size: the stream is throttled, never stalled.
    let throttle = Throttle::new(64 * 1024 * 1024);
    let outcome = copy_once(BisyncOptions::default(), &throttle, &bytes);
    assert_eq!(outcome.digest, md5::compute(&bytes).0);
}

struct NonAuthoritativeSource(LocalBackend);

impl crate::vfs::Backend for NonAuthoritativeSource {
    fn scheme(&self) -> crate::vfs::Scheme {
        crate::vfs::Scheme::Local
    }
    fn root_display(&self) -> String {
        self.0.root_display()
    }
    fn download_name(&self, _path: &str, name: &str) -> String {
        format!("{name}.export")
    }
    fn list_dir(&self, path: &str) -> crate::vfs::VfsResult<Vec<crate::vfs::VfsMeta>> {
        self.0.list_dir(path)
    }
    fn stat(&self, path: &str) -> crate::vfs::VfsResult<crate::vfs::VfsMeta> {
        self.0.stat(path)
    }
    fn open_read(&self, path: &str) -> crate::vfs::VfsResult<Box<dyn std::io::Read + Send>> {
        self.0.open_read(path)
    }
    fn open_write(&self, path: &str) -> crate::vfs::VfsResult<Box<dyn std::io::Write + Send>> {
        self.0.open_write(path)
    }
    fn rename(&self, src: &str, dst: &str) -> crate::vfs::VfsResult<()> {
        self.0.rename(src, dst)
    }
    fn remove_file(&self, path: &str) -> crate::vfs::VfsResult<()> {
        self.0.remove_file(path)
    }
    fn remove_dir(&self, path: &str) -> crate::vfs::VfsResult<()> {
        self.0.remove_dir(path)
    }
    fn mkdir_all(&self, path: &str) -> crate::vfs::VfsResult<()> {
        self.0.mkdir_all(path)
    }
}

struct RootScopedLimitedTarget {
    inner: LocalBackend,
    expected_root: String,
    max_file_size: u64,
    seen_roots: std::sync::Mutex<Vec<String>>,
}

impl crate::vfs::BackendExtensions for RootScopedLimitedTarget {
    fn target_limits(&self, root: &str) -> crate::vfs::TargetLimits {
        self.seen_roots
            .lock()
            .unwrap()
            .push(root.to_string());
        let mut limits = crate::vfs::TargetLimits::default();
        if root == self.expected_root {
            limits.max_file_size = Some(self.max_file_size);
        }
        limits
    }
}

impl crate::vfs::Backend for RootScopedLimitedTarget {
    fn extensions(&self) -> Option<&dyn crate::vfs::BackendExtensions> {
        Some(self)
    }
    fn scheme(&self) -> crate::vfs::Scheme {
        crate::vfs::Scheme::Local
    }
    fn root_display(&self) -> String {
        self.inner.root_display()
    }
    fn list_dir(&self, path: &str) -> crate::vfs::VfsResult<Vec<crate::vfs::VfsMeta>> {
        self.inner.list_dir(path)
    }
    fn stat(&self, path: &str) -> crate::vfs::VfsResult<crate::vfs::VfsMeta> {
        self.inner.stat(path)
    }
    fn open_read(&self, path: &str) -> crate::vfs::VfsResult<Box<dyn std::io::Read + Send>> {
        self.inner.open_read(path)
    }
    fn open_write(&self, path: &str) -> crate::vfs::VfsResult<Box<dyn std::io::Write + Send>> {
        self.inner.open_write(path)
    }
    fn open_write_copy_stage_sized(
        &self,
        path: &str,
        size: u64,
    ) -> crate::vfs::VfsResult<Box<dyn std::io::Write + Send>> {
        self.inner.open_write_copy_stage_sized(path, size)
    }
    fn discard_copy_stage(&self, stage: &str) -> crate::vfs::VfsResult<()> {
        self.inner.discard_copy_stage(stage)
    }
    fn rename(&self, src: &str, dst: &str) -> crate::vfs::VfsResult<()> {
        self.inner.rename(src, dst)
    }
    fn rename_no_replace(&self, src: &str, dst: &str) -> crate::vfs::VfsResult<()> {
        self.inner.rename_no_replace(src, dst)
    }
    fn remove_file(&self, path: &str) -> crate::vfs::VfsResult<()> {
        self.inner.remove_file(path)
    }
    fn remove_dir(&self, path: &str) -> crate::vfs::VfsResult<()> {
        self.inner.remove_dir(path)
    }
    fn mkdir_all(&self, path: &str) -> crate::vfs::VfsResult<()> {
        self.inner.mkdir_all(path)
    }
}

#[test]
fn apply_stage_spool_checks_destination_root_and_rel_limits() {
    let source_dir = tempfile::tempdir().unwrap();
    let target_dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(source_dir.path().join("sub")).unwrap();
    std::fs::write(source_dir.path().join("sub/doc.txt"), b"0123456789").unwrap();

    let source = NonAuthoritativeSource(LocalBackend::new(&slash(source_dir.path())));
    let target_root = slash(target_dir.path());
    let target = RootScopedLimitedTarget {
        inner: LocalBackend::new(&target_root),
        expected_root: target_root.clone(),
        max_file_size: 5,
        seen_roots: std::sync::Mutex::new(Vec::new()),
    };
    let side = VersionSide {
        side: PairSide::B,
        backend: &target,
        root: &target_root,
    };
    let cancel = AtomicBool::new(false);
    let err = copy(
        &source,
        &slash(&source_dir.path().join("sub/doc.txt")),
        ExpectedFile::Unknown,
        &side,
        &slash(&target_dir.path().join("sub/doc.txt")),
        ExpectedFile::Missing,
        "sub/doc.txt",
        BisyncOptions::default(),
        None,
        StageDurability::Now,
        &Throttle::new(0),
        &cancel,
        None,
        |_| {},
        |_| {},
    )
    .unwrap_err()
    .into_io();
    assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
    assert_eq!(
        super::super::apply_boundary::omitted(&err),
        Some(super::super::omissions::OmissionKind::TooLargeForTarget)
    );
    assert!(target
        .seen_roots
        .lock()
        .unwrap()
        .iter()
        .all(|seen| seen == &target_root));
    assert!(!target_dir.path().join("sub/doc.txt").exists());
}
