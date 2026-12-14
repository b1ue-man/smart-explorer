//! Additional `GuardedBackend` contract tests invoked from
//! `mcp_protect_worker_tests.rs` (Tor 2 R5-01, R5-02, R5-03, R5-09):
//! - Duplicate active stage reservation (`AlreadyExists`) + multi-stage pin preservation.
//! - `confined_local_root` nested-root isolation (handle + prefix + dropped outer anchors).
//! - Platform-native `copy_file` permissions (Unix mode intersection, Windows readonly).
//! - True mid-transfer `copy_file` read failure (original intact, stage cleaned, pin released).
use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::Arc;

use super::super::guarded_backend::GuardedBackend;
use super::super::project_guard::ProjectGuard;
use super::super::targets::Targets;
use crate::project::Change;
use crate::vfs::{
    Backend, BackendExtensions, BackendHandle, LocalBackend, Scheme, VfsMeta, VfsResult,
};

struct PartialFailReader {
    sent: bool,
}

impl Read for PartialFailReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if !self.sent {
            self.sent = true;
            let chunk = b"partial-bytes";
            let n = chunk.len().min(buf.len());
            buf[..n].copy_from_slice(&chunk[..n]);
            return Ok(n);
        }
        Err(io::Error::new(
            io::ErrorKind::BrokenPipe,
            "simulated mid-transfer read failure",
        ))
    }
}

struct MidFailBackend {
    inner: LocalBackend,
}

impl Backend for MidFailBackend {
    fn scheme(&self) -> Scheme {
        Scheme::Local
    }
    fn root_display(&self) -> String {
        self.inner.root_display()
    }
    fn namespace_identity(&self) -> String {
        self.inner.namespace_identity()
    }
    fn is_local(&self) -> bool {
        true
    }
    fn extensions(&self) -> Option<&dyn BackendExtensions> {
        self.inner.extensions()
    }
    fn list_dir(&self, path: &str) -> VfsResult<Vec<VfsMeta>> {
        self.inner.list_dir(path)
    }
    fn stat(&self, path: &str) -> VfsResult<VfsMeta> {
        self.inner.stat(path)
    }
    fn open_read(&self, _path: &str) -> VfsResult<Box<dyn Read + Send>> {
        Ok(Box::new(PartialFailReader { sent: false }))
    }
    fn open_write(&self, path: &str) -> VfsResult<Box<dyn Write + Send>> {
        self.inner.open_write(path)
    }
    fn rename(&self, src: &str, dst: &str) -> VfsResult<()> {
        self.inner.rename(src, dst)
    }
    fn remove_file(&self, path: &str) -> VfsResult<()> {
        self.inner.remove_file(path)
    }
    fn remove_dir(&self, path: &str) -> VfsResult<()> {
        self.inner.remove_dir(path)
    }
    fn mkdir_all(&self, path: &str) -> VfsResult<()> {
        self.inner.mkdir_all(path)
    }
}

pub(super) fn run_guarded_contract_checks(targets: &Targets, guard: &ProjectGuard, free: &Path) {
    let vfs_path = |p: &Path| targets.resolve(&p.to_string_lossy()).unwrap().path.clone();

    // 1. R5-01: Duplicate active reservation returns `AlreadyExists` WITHOUT dropping the first
    //    stage's pin; two distinct stages in the same parent keep the parent pinned after the
    //    first promotes!
    let dup_root = free.join("dup_root");
    let dup_sub = dup_root.join("sub");
    let dup_sub_old = dup_root.join("sub_old");
    std::fs::create_dir_all(&dup_sub).unwrap();
    let r_dup = targets.resolve(&dup_root.to_string_lossy()).unwrap();
    let b_dup = guard.bind_local(&r_dup, Change::Tree).unwrap().unwrap();
    let g_dup = guard.guard_target(&r_dup, vec![b_dup], None).unwrap();

    let s1 = vfs_path(&dup_sub.join("s1.se-tmp"));
    let s2 = vfs_path(&dup_sub.join("s2.se-tmp"));
    let d1 = vfs_path(&dup_sub.join("d1.txt"));
    let d2 = vfs_path(&dup_sub.join("d2.txt"));
    let mut w1 = g_dup.backend.open_write_new(&s1).unwrap();
    w1.write_all(b"one").unwrap();
    drop(w1);
    let dup_err = g_dup
        .backend
        .open_write_new(&s1)
        .err()
        .expect("duplicate active stage reservation must fail");
    assert_eq!(dup_err.kind(), io::ErrorKind::AlreadyExists);
    // Open second distinct stage, promote first, then swap `sub` -> second MUST still fail!
    let mut w2 = g_dup.backend.open_write_new(&s2).unwrap();
    w2.write_all(b"two").unwrap();
    drop(w2);
    g_dup.backend.promote_staged(&s1, &d1).unwrap();
    std::fs::rename(&dup_sub, &dup_sub_old).unwrap();
    std::fs::create_dir_all(&dup_sub).unwrap();
    std::fs::write(dup_sub.join("s2.se-tmp"), "decoy").unwrap();
    let second_swap = g_dup
        .backend
        .promote_staged(&s2, &d2)
        .unwrap_err()
        .to_string();
    assert!(
        second_swap.contains("Unterordner") && second_swap.contains("ausgetauscht"),
        "second active stage must keep parent pinned after first promotes, got: {second_swap}"
    );
    assert!(!dup_sub.join("d2.txt").exists());

    // 2. R5-02: `confined_local_root` derives handle + prefix + identity from `root` and
    //    drops wider ancestor anchors (same-named files inside vs outside stay distinct!).
    let conf_outer = free.join("conf_outer");
    let conf_inner = conf_outer.join("inner");
    std::fs::create_dir_all(&conf_inner).unwrap();
    std::fs::write(conf_outer.join("same.txt"), "outer\n").unwrap();
    std::fs::write(conf_inner.join("same.txt"), "inner\n").unwrap();
    let r_outer = targets.resolve(&conf_outer.to_string_lossy()).unwrap();
    let b_outer = guard.bind_local(&r_outer, Change::Tree).unwrap().unwrap();
    let g_outer = guard.guard_target(&r_outer, vec![b_outer], None).unwrap();
    let inner_vfs = vfs_path(&conf_inner);
    let restricted = g_outer
        .backend
        .extensions()
        .unwrap()
        .confined_local_root(&inner_vfs)
        .unwrap()
        .expect("confined_local_root on local subdir must succeed");
    let inner_file = vfs_path(&conf_inner.join("same.txt"));
    let outer_file = vfs_path(&conf_outer.join("same.txt"));
    let mut wi = restricted.open_write(&inner_file).unwrap();
    wi.write_all(b"inner-updated\n").unwrap();
    drop(wi);
    assert_eq!(
        std::fs::read_to_string(conf_inner.join("same.txt")).unwrap(),
        "inner-updated\n"
    );
    assert_eq!(
        std::fs::read_to_string(conf_outer.join("same.txt")).unwrap(),
        "outer\n",
        "writing inside confined_local_root must NEVER touch outer same-named file"
    );
    assert!(
        restricted.open_write(&outer_file).is_err(),
        "restricted backend must refuse paths outside narrowed root"
    );

    // 3. R5-03: Platform-native `copy_file` permissions (Unix intersection, Windows readonly).
    let perm_dir = free.join("perm_copy");
    std::fs::create_dir_all(&perm_dir).unwrap();
    let perm_src = perm_dir.join("src.bin");
    let perm_dst = perm_dir.join("dst.bin");
    std::fs::write(&perm_src, b"payload").unwrap();
    std::fs::write(&perm_dst, b"old").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&perm_src, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::set_permissions(&perm_dst, std::fs::Permissions::from_mode(0o640)).unwrap();
    }
    #[cfg(windows)]
    {
        let mut p = std::fs::metadata(&perm_src).unwrap().permissions();
        p.set_readonly(true);
        std::fs::set_permissions(&perm_src, p).unwrap();
    }
    let r_perm = targets.resolve(&perm_dir.to_string_lossy()).unwrap();
    let b_perm = guard.bind_local(&r_perm, Change::Tree).unwrap().unwrap();
    let g_perm = guard.guard_target(&r_perm, vec![b_perm], None).unwrap();
    g_perm
        .backend
        .copy_file(&vfs_path(&perm_src), &vfs_path(&perm_dst))
        .unwrap();
    assert_eq!(std::fs::read(&perm_dst).unwrap(), b"payload");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&perm_dst).unwrap().permissions().mode() & 0o777,
            0o640,
            "Unix copy_file must intersect source mode with restrictive existing destination"
        );
    }
    #[cfg(windows)]
    {
        assert!(
            std::fs::metadata(&perm_dst)
                .unwrap()
                .permissions()
                .readonly(),
            "Windows copy_file must preserve readonly attribute from source"
        );
        for p in [&perm_src, &perm_dst] {
            let mut perms = std::fs::metadata(p).unwrap().permissions();
            perms.set_readonly(false);
            let _ = std::fs::set_permissions(p, perms);
        }
    }

    // 4. R5-09: TRUE mid-transfer failure after opening reader & writing partial bytes:
    //    original destination stays intact, sibling stage is cleaned up, and pin is released
    //    on the SAME `GuardedBackend` instance (`g_mid`)!
    let mid_root = free.join("mid_root");
    let mid_sub = mid_root.join("sub");
    let mid_sub_old = mid_root.join("sub_old");
    std::fs::create_dir_all(&mid_sub).unwrap();
    let mid_dst = mid_sub.join("keep.txt");
    std::fs::write(&mid_dst, "orig-data\n").unwrap();
    let r_mid = targets.resolve(&mid_root.to_string_lossy()).unwrap();
    let b_mid = guard.bind_local(&r_mid, Change::Tree).unwrap().unwrap();
    let mock_fb: BackendHandle = Arc::new(MidFailBackend {
        inner: LocalBackend::new(&r_mid.path),
    });
    let g_mid = GuardedBackend::wrap(mock_fb, guard.fresh(), vec![b_mid], None).unwrap();
    let outside_src = vfs_path(&free.join("outside_stream.bin"));
    let mid_err = g_mid
        .copy_file(&outside_src, &vfs_path(&mid_dst))
        .unwrap_err();
    assert_eq!(mid_err.kind(), io::ErrorKind::BrokenPipe);
    assert_eq!(
        std::fs::read_to_string(&mid_dst).unwrap(),
        "orig-data\n",
        "mid-transfer copy failure must leave original destination untouched"
    );
    let left_stages: Vec<_> = std::fs::read_dir(&mid_sub)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().contains(".se-copy-"))
        .collect();
    assert!(
        left_stages.is_empty(),
        "failed copy stage must be cleaned up: {left_stages:?}"
    );
    // Pin for `mid_sub` was rolled back on `g_mid`: swapping `mid_sub` allows a fresh write
    // through `g_mid` itself (if the pin had leaked, `g_mid` would reject with swapped-subdir)!
    std::fs::rename(&mid_sub, &mid_sub_old).unwrap();
    std::fs::create_dir_all(&mid_sub).unwrap();
    let mut after_w = g_mid
        .open_write(&vfs_path(&mid_sub.join("ok.txt")))
        .unwrap();
    after_w.write_all(b"ok").unwrap();
    drop(after_w);
    assert_eq!(
        std::fs::read_to_string(mid_sub.join("ok.txt")).unwrap(),
        "ok"
    );
}
