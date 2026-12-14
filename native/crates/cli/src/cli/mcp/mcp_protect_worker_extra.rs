//! Additional `GuardedBackend` contract tests invoked from
//! `mcp_protect_worker_tests.rs` (Tor 2 R5-01..03, R5-09, R6-01, R6-03, R6-05):
//! - Duplicate active stage reservation (`AlreadyExists` from pin map) preserving
//!   `s1` pin immediately without re-registration + separate two-stage pin retention.
//! - `confined_local_root` nested-root isolation (handle + prefix + dropped outer anchors).
//! - Platform-native `copy_file` permissions for BOTH anchored and unanchored local
//!   sources (Unix mode intersection, Windows readonly).
//! - True mid-transfer `copy_file` read failure with verified mock invocation &
//!   partial-byte counters (original intact, stage cleaned, pin released on same instance).
use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use super::super::guarded_backend::GuardedBackend;
use super::super::project_guard::ProjectGuard;
use super::super::targets::Targets;
use crate::project::Change;
use crate::vfs::{
    Backend, BackendExtensions, BackendHandle, LocalBackend, OpenedReadSource, Scheme, VfsMeta,
    VfsResult,
};

struct OnFirstRead<R> {
    inner: R,
    on_read: Option<Box<dyn FnOnce() + Send>>,
}
impl<R: Read> Read for OnFirstRead<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if let Some(f) = self.on_read.take() {
            f();
        }
        self.inner.read(buf)
    }
}
struct PartialFailReader {
    partial_sent: Arc<AtomicBool>,
}
impl Read for PartialFailReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if !self.partial_sent.swap(true, Ordering::SeqCst) {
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
enum MockReadMode {
    FailMid {
        reads_opened: Arc<AtomicUsize>,
        partial_sent: Arc<AtomicBool>,
    },
    Hooked(Mutex<Option<Box<dyn FnOnce() + Send>>>),
}
struct MockLocalBackend {
    inner: LocalBackend,
    mode: MockReadMode,
}
impl Backend for MockLocalBackend {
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
    fn open_read(&self, path: &str) -> VfsResult<Box<dyn Read + Send>> {
        match &self.mode {
            MockReadMode::FailMid {
                reads_opened,
                partial_sent,
            } => {
                reads_opened.fetch_add(1, Ordering::SeqCst);
                Ok(Box::new(PartialFailReader {
                    partial_sent: partial_sent.clone(),
                }))
            }
            MockReadMode::Hooked(_) => self.inner.open_read(path),
        }
    }
    fn open_read_with_perms(&self, path: &str) -> VfsResult<OpenedReadSource> {
        match &self.mode {
            MockReadMode::FailMid { .. } => Ok(OpenedReadSource {
                reader: self.open_read(path)?,
                perms: None,
            }),
            MockReadMode::Hooked(hook) => {
                let opened = self.inner.open_read_with_perms(path)?;
                let on_read = hook.lock().unwrap().take();
                Ok(OpenedReadSource {
                    reader: Box::new(OnFirstRead {
                        inner: opened.reader,
                        on_read,
                    }),
                    perms: opened.perms,
                })
            }
        }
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

    // 1a. R5-01 / R6-05: Duplicate active reservation returns `AlreadyExists` from the
    //     pin table and leaves `s1`'s parent pin intact immediately (NO second stage opened!).
    let dup_a = free.join("dup_a");
    let dup_a_sub = dup_a.join("sub");
    let dup_a_old = dup_a.join("sub_old");
    std::fs::create_dir_all(&dup_a_sub).unwrap();
    let r_a = targets.resolve(&dup_a_sub.to_string_lossy()).unwrap();
    let b_a = guard.bind_local(&r_a, Change::Tree).unwrap().unwrap();
    let g_a = guard.guard_target(&r_a, vec![b_a], None).unwrap();
    let a_s1 = vfs_path(&dup_a_sub.join("s1.se-tmp"));
    let a_d1 = vfs_path(&dup_a_sub.join("d1.txt"));
    let mut wa = g_a.backend.open_write_new(&a_s1).unwrap();
    wa.write_all(b"one").unwrap();
    drop(wa);
    let dup_err = g_a
        .backend
        .open_write_new(&a_s1)
        .err()
        .expect("duplicate active stage reservation must fail");
    assert_eq!(dup_err.kind(), io::ErrorKind::AlreadyExists);
    assert!(
        dup_err.to_string().contains("bereits aktiv reserviert"),
        "duplicate must fail at pin table before file create, got: {dup_err}"
    );
    std::fs::rename(&dup_a_sub, &dup_a_old).unwrap();
    std::fs::create_dir_all(&dup_a_sub).unwrap();
    std::fs::write(dup_a_sub.join("s1.se-tmp"), "decoy").unwrap();
    let s1_swap = g_a
        .backend
        .promote_staged(&a_s1, &a_d1)
        .unwrap_err()
        .to_string();
    assert!(
        s1_swap.contains("Unterordner") && s1_swap.contains("ausgetauscht"),
        "s1 pin must survive duplicate rejection without any re-registration, got: {s1_swap}"
    );
    assert!(!dup_a_sub.join("d1.txt").exists());

    // 1b. R5-01 / R6-05: Two distinct active stages keep parent pinned after the first promotes!
    let dup_b = free.join("dup_b");
    let dup_b_sub = dup_b.join("sub");
    let dup_b_old = dup_b.join("sub_old");
    std::fs::create_dir_all(&dup_b_sub).unwrap();
    let r_b = targets.resolve(&dup_b_sub.to_string_lossy()).unwrap();
    let b_b = guard.bind_local(&r_b, Change::Tree).unwrap().unwrap();
    let g_b = guard.guard_target(&r_b, vec![b_b], None).unwrap();
    let b_s1 = vfs_path(&dup_b_sub.join("s1.se-tmp"));
    let b_s2 = vfs_path(&dup_b_sub.join("s2.se-tmp"));
    let b_d1 = vfs_path(&dup_b_sub.join("d1.txt"));
    let b_d2 = vfs_path(&dup_b_sub.join("d2.txt"));
    let mut wb1 = g_b.backend.open_write_new(&b_s1).unwrap();
    wb1.write_all(b"one").unwrap();
    drop(wb1);
    let mut wb2 = g_b.backend.open_write_new(&b_s2).unwrap();
    wb2.write_all(b"two").unwrap();
    drop(wb2);
    g_b.backend.promote_staged(&b_s1, &b_d1).unwrap();
    std::fs::rename(&dup_b_sub, &dup_b_old).unwrap();
    std::fs::create_dir_all(&dup_b_sub).unwrap();
    std::fs::write(dup_b_sub.join("s2.se-tmp"), "decoy").unwrap();
    let s2_swap = g_b
        .backend
        .promote_staged(&b_s2, &b_d2)
        .unwrap_err()
        .to_string();
    assert!(
        s2_swap.contains("Unterordner") && s2_swap.contains("ausgetauscht"),
        "second active stage must keep parent pinned after first promotes, got: {s2_swap}"
    );
    assert!(!dup_b_sub.join("d2.txt").exists());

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
    let restricted = g_outer
        .backend
        .extensions()
        .unwrap()
        .confined_local_root(&vfs_path(&conf_inner))
        .unwrap()
        .expect("confined_local_root on local subdir must succeed");
    let mut wi = restricted
        .open_write(&vfs_path(&conf_inner.join("same.txt")))
        .unwrap();
    wi.write_all(b"inner-updated\n").unwrap();
    drop(wi);
    assert_eq!(
        std::fs::read_to_string(conf_inner.join("same.txt")).unwrap(),
        "inner-updated\n"
    );
    assert_eq!(
        std::fs::read_to_string(conf_outer.join("same.txt")).unwrap(),
        "outer\n"
    );
    assert!(restricted
        .open_write(&vfs_path(&conf_outer.join("same.txt")))
        .is_err());

    // 3. R5-03 / R6-03: Platform-native `copy_file` permissions for BOTH anchored AND
    //    unanchored local sources (anchor = `perm_root`, outside source lives in `free`)!
    let perm_root = free.join("perm_root");
    let perm_sub = perm_root.join("sub");
    std::fs::create_dir_all(&perm_sub).unwrap();
    let r_perm = targets.resolve(&perm_sub.to_string_lossy()).unwrap();
    let b_perm = guard.bind_local(&r_perm, Change::Tree).unwrap().unwrap();
    let g_perm = guard.guard_target(&r_perm, vec![b_perm], None).unwrap();
    for (src_path, dst_path, label) in [
        (
            perm_sub.join("src_in.bin"),
            perm_sub.join("dst_in.bin"),
            "anchored",
        ),
        (
            free.join("src_outside_anchor.bin"),
            perm_sub.join("dst_out.bin"),
            "unanchored",
        ),
    ] {
        std::fs::write(&src_path, b"payload").unwrap();
        std::fs::write(&dst_path, b"old").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&src_path, std::fs::Permissions::from_mode(0o755)).unwrap();
            std::fs::set_permissions(&dst_path, std::fs::Permissions::from_mode(0o640)).unwrap();
        }
        #[cfg(windows)]
        {
            let mut p = std::fs::metadata(&src_path).unwrap().permissions();
            p.set_readonly(true);
            std::fs::set_permissions(&src_path, p).unwrap();
        }
        g_perm
            .backend
            .copy_file(&vfs_path(&src_path), &vfs_path(&dst_path))
            .unwrap();
        assert_eq!(std::fs::read(&dst_path).unwrap(), b"payload", "{label}");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&dst_path).unwrap().permissions().mode() & 0o777,
                0o640,
                "Unix {label} copy_file must intersect source mode with existing destination"
            );
        }
        #[cfg(windows)]
        {
            assert!(
                std::fs::metadata(&dst_path)
                    .unwrap()
                    .permissions()
                    .readonly(),
                "Windows {label} copy_file must preserve readonly attribute from source"
            );
            for p in [&src_path, &dst_path] {
                let mut perms = std::fs::metadata(p).unwrap().permissions();
                perms.set_readonly(false);
                let _ = std::fs::set_permissions(p, perms);
            }
        }
    }

    // 4. R5-09 / R6-01: TRUE mid-transfer failure with `mid_sub` bound (anchor = `mid_root`)
    //    so `free/outside_stream.bin` is strictly OUTSIDE the anchor and invokes
    //    `MidFailBackend::open_read` (verified by atomic counters)!
    let mid_root = free.join("mid_root");
    let mid_sub = mid_root.join("sub");
    let mid_sub_old = mid_root.join("sub_old");
    std::fs::create_dir_all(&mid_sub).unwrap();
    let mid_dst = mid_sub.join("keep.txt");
    std::fs::write(&mid_dst, "orig-data\n").unwrap();
    let r_mid = targets.resolve(&mid_sub.to_string_lossy()).unwrap();
    let b_mid = guard.bind_local(&r_mid, Change::Tree).unwrap().unwrap();
    let reads_opened = Arc::new(AtomicUsize::new(0));
    let partial_sent = Arc::new(AtomicBool::new(false));
    let mock_fb: BackendHandle = Arc::new(MockLocalBackend {
        inner: LocalBackend::new(&r_mid.path),
        mode: MockReadMode::FailMid {
            reads_opened: reads_opened.clone(),
            partial_sent: partial_sent.clone(),
        },
    });
    let g_mid = GuardedBackend::wrap(mock_fb, guard.fresh(), vec![b_mid], None).unwrap();
    let outside_src = vfs_path(&free.join("outside_stream.bin"));
    let mid_err = g_mid
        .copy_file(&outside_src, &vfs_path(&mid_dst))
        .unwrap_err();
    assert_eq!(mid_err.kind(), io::ErrorKind::BrokenPipe);
    assert_eq!(
        reads_opened.load(Ordering::SeqCst),
        1,
        "MidFailBackend::open_read must actually be invoked"
    );
    assert!(
        partial_sent.load(Ordering::SeqCst),
        "PartialFailReader must have emitted partial bytes before failing"
    );
    assert_eq!(std::fs::read_to_string(&mid_dst).unwrap(), "orig-data\n");
    let left_stages: Vec<_> = std::fs::read_dir(&mid_sub)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().contains(".se-copy-"))
        .collect();
    assert!(left_stages.is_empty(), "leftover stage: {left_stages:?}");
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

    // 5. R7-02: Destination leaf appearing or replaced inside an UNCHANGED parent directory
    //    between post-copy probe and promote must abort (`AlreadyExists` via `no_replace` for
    //    absent target, `Interrupted` on leaf identity mismatch for existing target), leave the
    //    concurrent target intact, clean up `.se-copy-*`, and release the pin!
    let leaf_root = free.join("leaf_race_root");
    let leaf_sub = leaf_root.join("sub");
    let leaf_sub_old = leaf_root.join("sub_old");
    std::fs::create_dir_all(&leaf_sub).unwrap();
    let leaf_src = free.join("leaf_outside_src.txt");
    std::fs::write(&leaf_src, b"new-copy-bytes").unwrap();
    let r_leaf = targets.resolve(&leaf_sub.to_string_lossy()).unwrap();
    let b_leaf = guard.bind_local(&r_leaf, Change::Tree).unwrap().unwrap();
    let g_leaf = GuardedBackend::wrap_arc(
        Arc::new(LocalBackend::new(&r_leaf.path)),
        guard.fresh(),
        vec![b_leaf],
        None,
    )
    .unwrap();
    // 5a. Originally absent destination appears before promote -> `no_replace` rejects!
    let dst_appeared = leaf_sub.join("appeared.txt");
    let appear_err = g_leaf
        .copy_file_with_pre_promote_hook(&vfs_path(&leaf_src), &vfs_path(&dst_appeared), || {
            std::fs::write(&dst_appeared, "concurrent-new").unwrap();
        })
        .unwrap_err();
    assert_eq!(
        appear_err.kind(),
        io::ErrorKind::AlreadyExists,
        "concurrently created destination must fail via no-replace, got: {appear_err}"
    );
    assert_eq!(
        std::fs::read_to_string(&dst_appeared).unwrap(),
        "concurrent-new"
    );
    // 5b. Existing destination replaced with a new inode/file index inside unchanged parent!
    let dst_replaced = leaf_sub.join("existing.txt");
    let dst_kept_old = leaf_sub.join("existing_kept_old.txt");
    std::fs::write(&dst_replaced, "orig-leaf").unwrap();
    let replace_err = g_leaf
        .copy_file_with_pre_promote_hook(&vfs_path(&leaf_src), &vfs_path(&dst_replaced), || {
            std::fs::rename(&dst_replaced, &dst_kept_old).unwrap();
            std::fs::write(&dst_replaced, "concurrent-replaced").unwrap();
        })
        .unwrap_err();
    assert_eq!(replace_err.kind(), io::ErrorKind::Interrupted);
    assert!(
        replace_err.to_string().contains("ersetzt"),
        "replaced leaf must report replacement, got: {replace_err}"
    );
    assert_eq!(
        std::fs::read_to_string(&dst_replaced).unwrap(),
        "concurrent-replaced"
    );
    let leaf_stages: Vec<_> = std::fs::read_dir(&leaf_sub)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().contains(".se-copy-"))
        .collect();
    assert!(leaf_stages.is_empty(), "leftover stage: {leaf_stages:?}");
    std::fs::rename(&leaf_sub, &leaf_sub_old).unwrap();
    std::fs::create_dir_all(&leaf_sub).unwrap();
    // 5c & 5d (R8-01): Destination appearing OR replaced DURING `io::copy` read (between
    // initial pre-copy baseline and post-copy probe) must ALSO abort cleanly!
    let mid_leaf = free.join("leaf_during_read");
    let mid_leaf_sub = mid_leaf.join("sub");
    let mid_leaf_old = mid_leaf.join("sub_old");
    std::fs::create_dir_all(&mid_leaf_sub).unwrap();
    let r_ml = targets.resolve(&mid_leaf_sub.to_string_lossy()).unwrap();
    let b_ml = guard.bind_local(&r_ml, Change::Tree).unwrap().unwrap();
    let hook_fb = Arc::new(MockLocalBackend {
        inner: LocalBackend::new(&r_ml.path),
        mode: MockReadMode::Hooked(Mutex::new(None)),
    });
    let set_hook = |f: Box<dyn FnOnce() + Send>| {
        if let MockReadMode::Hooked(ref m) = hook_fb.mode {
            *m.lock().unwrap() = Some(f);
        }
    };
    let g_ml = GuardedBackend::wrap(hook_fb.clone(), guard.fresh(), vec![b_ml], None).unwrap();
    let during_new = mid_leaf_sub.join("during_new.txt");
    let dn_clone = during_new.clone();
    set_hook(Box::new(move || {
        std::fs::write(&dn_clone, "created-during-read").unwrap();
    }));
    let err_new = g_ml
        .copy_file(&vfs_path(&leaf_src), &vfs_path(&during_new))
        .unwrap_err();
    assert_eq!(err_new.kind(), io::ErrorKind::AlreadyExists, "{err_new}");
    assert_eq!(
        std::fs::read_to_string(&during_new).unwrap(),
        "created-during-read"
    );
    let during_rep = mid_leaf_sub.join("during_rep.txt");
    let during_kept = mid_leaf_sub.join("during_rep_old.txt");
    std::fs::write(&during_rep, "orig-during").unwrap();
    let (dr_c, dk_c) = (during_rep.clone(), during_kept.clone());
    set_hook(Box::new(move || {
        std::fs::rename(&dr_c, &dk_c).unwrap();
        std::fs::write(&dr_c, "replaced-during-read").unwrap();
    }));
    let err_rep = g_ml
        .copy_file(&vfs_path(&leaf_src), &vfs_path(&during_rep))
        .unwrap_err();
    assert_eq!(err_rep.kind(), io::ErrorKind::Interrupted, "{err_rep}");
    assert!(err_rep.to_string().contains("ersetzt"), "{err_rep}");
    assert_eq!(
        std::fs::read_to_string(&during_rep).unwrap(),
        "replaced-during-read"
    );
    assert!(std::fs::read_dir(&mid_leaf_sub)
        .unwrap()
        .filter_map(|e| e.ok())
        .all(|e| !e.file_name().to_string_lossy().contains(".se-copy-")));
    std::fs::rename(&mid_leaf_sub, &mid_leaf_old).unwrap();
    std::fs::create_dir_all(&mid_leaf_sub).unwrap();
    g_ml.open_write(&vfs_path(&mid_leaf_sub.join("ok.txt")))
        .unwrap()
        .write_all(b"pin-clear")
        .unwrap();
    let mut leaf_ok = g_leaf
        .open_write(&vfs_path(&leaf_sub.join("ok.txt")))
        .unwrap();
    leaf_ok.write_all(b"pin-clear").unwrap();
}
