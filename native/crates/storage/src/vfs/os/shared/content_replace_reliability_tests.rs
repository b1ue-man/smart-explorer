//! Reliability tests for `content_replace`:
//! - `R1-1-002` (`K0`): uncertain `promote_staged` failures preserve backups and `undo_id`
//! - `R1-1-005` (`K1`): `ReplaceSelection::Files` deduplicates exact literal relative paths
//! - `R1-1-013` (`K1`): cancellation during stage upload stops before `promote_staged`
//! - `R1-1-015` (`K2`): `confirm_namespace` runs after publication and preserves backups on failure
use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::agent_proto::ContentQuery;
use crate::vfs::{
    content_replace_with, Backend, BackendExtensions, BackendHandle, LocalBackend, ReplaceEvent,
    ReplaceJournal, ReplaceRequest, ReplaceRunState, ReplaceSelection, ReplaceSkip, Scheme,
    VfsMeta, VfsResult,
};

use super::content_replace_write::{namespace_dir, namespace_parent};

#[derive(Clone, Copy, PartialEq, Eq)]
enum PromoteBehavior {
    Normal,
    /// Renames on the underlying store and then returns a simulated lost-reply error.
    LostReplyAfterRename,
    /// Fails before renaming on the underlying store.
    FailBeforeRename,
}

struct ControlledBackend {
    inner: LocalBackend,
    local_flag: bool,
    scheme: Scheme,
    promote_behavior: PromoteBehavior,
    fail_open_stage: bool,
    fail_confirm_namespace: bool,
    cancel_on_write: Option<Arc<AtomicBool>>,
    cancel_after_files: Option<(usize, Arc<AtomicBool>)>,
    promote_calls: AtomicUsize,
    confirm_parents: Mutex<Vec<String>>,
}

impl ControlledBackend {
    fn new(root: &str) -> Self {
        Self {
            inner: LocalBackend::new(root),
            local_flag: false,
            scheme: Scheme::Ftp,
            promote_behavior: PromoteBehavior::Normal,
            fail_open_stage: false,
            fail_confirm_namespace: false,
            cancel_on_write: None,
            cancel_after_files: None,
            promote_calls: AtomicUsize::new(0),
            confirm_parents: Mutex::new(Vec::new()),
        }
    }
}

struct CancelingWriter {
    inner: Box<dyn Write + Send>,
    cancel: Arc<AtomicBool>,
}

impl Write for CancelingWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let written = self.inner.write(buf)?;
        self.cancel.store(true, Ordering::Relaxed);
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

impl Backend for ControlledBackend {
    fn scheme(&self) -> Scheme {
        self.scheme
    }

    fn is_local(&self) -> bool {
        self.local_flag
    }

    fn root_display(&self) -> String {
        self.inner.root_display()
    }

    fn list_dir(&self, path: &str) -> VfsResult<Vec<VfsMeta>> {
        self.inner.list_dir(path)
    }

    fn stat(&self, path: &str) -> VfsResult<VfsMeta> {
        self.inner.stat(path)
    }

    fn try_exists(&self, path: &str) -> VfsResult<bool> {
        self.inner.try_exists(path)
    }

    fn open_read(&self, path: &str) -> VfsResult<Box<dyn Read + Send>> {
        self.inner.open_read(path)
    }

    fn open_write(&self, path: &str) -> VfsResult<Box<dyn Write + Send>> {
        self.inner.open_write(path)
    }

    fn open_write_new(&self, path: &str) -> VfsResult<Box<dyn Write + Send>> {
        self.inner.open_write_new(path)
    }

    fn open_write_copy_stage_sized(&self, path: &str, size: u64) -> VfsResult<Box<dyn Write + Send>> {
        if self.fail_open_stage {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "stage creation denied before promote",
            ));
        }
        let writer = self.inner.open_write_copy_stage_sized(path, size)?;
        if let Some(cancel) = &self.cancel_on_write {
            return Ok(Box::new(CancelingWriter {
                inner: writer,
                cancel: cancel.clone(),
            }));
        }
        Ok(writer)
    }

    fn promote_staged(&self, staged: &str, destination: &str) -> VfsResult<()> {
        let call_no = self.promote_calls.fetch_add(1, Ordering::Relaxed) + 1;
        if let Some((trigger_at, cancel)) = &self.cancel_after_files {
            if call_no >= *trigger_at {
                cancel.store(true, Ordering::Relaxed);
            }
        }
        match self.promote_behavior {
            PromoteBehavior::Normal => self.inner.promote_staged(staged, destination),
            PromoteBehavior::LostReplyAfterRename => {
                self.inner.promote_staged(staged, destination)?;
                Err(io::Error::new(
                    io::ErrorKind::ConnectionReset,
                    "FTP RNTO reply lost after server rename",
                ))
            }
            PromoteBehavior::FailBeforeRename => Err(io::Error::new(
                io::ErrorKind::ConnectionReset,
                "connection dropped during RNTO before server execution",
            )),
        }
    }

    fn discard_copy_stage(&self, stage: &str) -> VfsResult<()> {
        self.inner.discard_copy_stage(stage)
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

    fn rename(&self, from: &str, to: &str) -> VfsResult<()> {
        self.inner.rename(from, to)
    }

    fn rename_overwrites(&self) -> bool {
        self.inner.rename_overwrites()
    }

    fn rename_no_replace(&self, from: &str, to: &str) -> VfsResult<()> {
        self.inner.rename_no_replace(from, to)
    }

    fn extensions(&self) -> Option<&dyn BackendExtensions> {
        Some(self)
    }
}

impl BackendExtensions for ControlledBackend {
    fn confirm_namespace(&self, parent: &str) -> VfsResult<bool> {
        self.confirm_parents
            .lock()
            .unwrap()
            .push(parent.to_string());
        if self.fail_confirm_namespace {
            return Err(io::Error::other("simulated directory sync failure"));
        }
        Ok(true)
    }
}

fn make_request(pattern: &str, replacement: &str, selection: ReplaceSelection) -> ReplaceRequest {
    let mut query = ContentQuery::text(pattern);
    query.match_case = true;
    ReplaceRequest {
        query,
        replacement: replacement.to_string(),
        selection,
        dry_run: false,
        targets: Default::default(),
    }
}

/// `R1-1-002` (`K0`): When `promote_staged` fails with an uncertain outcome
/// (lost reply after server rename, or connection drop before server rename),
/// `writer.abandon` is NEVER called — the backup and `undo_id` stay preserved,
/// whereas pre-promote failures clean up the empty run.
#[test]
fn replace_task_uncertain_promote_errors_preserve_backup_and_recover_via_undo() {
    let dir = tempfile::tempdir().unwrap();
    let root_path = dir.path().join("remote");
    std::fs::create_dir_all(&root_path).unwrap();
    let root = root_path.to_string_lossy().replace('\\', "/");

    // 1. Pre-promote failure: backup is abandoned, no orphan run remains.
    std::fs::write(root_path.join("a.txt"), "Hallo Welt\n").unwrap();
    let journal = ReplaceJournal::open_at(dir.path().join("journal"), [3u8; 32]);
    let mut pre_fail = ControlledBackend::new(&root);
    pre_fail.fail_open_stage = true;
    let summary = content_replace_with(
        &journal,
        &pre_fail,
        &root,
        &make_request("Welt", "Erde", ReplaceSelection::All),
        &root,
        &|_| true,
        &AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!((summary.files_changed, summary.undo_id), (0, None));
    assert!(journal.history().unwrap().is_empty());

    // 2. Lost reply AFTER server rename: file on server has "Hallo Erde\n",
    // backup and `undo_id` are preserved, and `undo` restores "Hallo Welt\n"!
    let mut lost_reply = ControlledBackend::new(&root);
    lost_reply.promote_behavior = PromoteBehavior::LostReplyAfterRename;
    let events = Mutex::new(Vec::new());
    let summary = content_replace_with(
        &journal,
        &lost_reply,
        &root,
        &make_request("Welt", "Erde", ReplaceSelection::All),
        &root,
        &|event| {
            events.lock().unwrap().push(event);
            true
        },
        &AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(
        std::fs::read_to_string(root_path.join("a.txt")).unwrap(),
        "Hallo Erde\n"
    );
    let id = summary
        .undo_id
        .expect("uncertain promote failure must retain undo_id");
    assert_eq!(summary.files_changed, 0);
    assert_eq!(summary.skipped, 1);
    let recorded_events = events.into_inner().unwrap();
    assert!(recorded_events.iter().any(|event| matches!(
        event,
        ReplaceEvent::Skipped {
            rel,
            reason: ReplaceSkip::WriteFailed(msg),
        } if rel == "a.txt" && !reason_claims_unchanged(msg)
    )));

    let ok_backend: BackendHandle = Arc::new(ControlledBackend::new(&root));
    let undone = journal.undo(&id, &|_| Ok(ok_backend.clone())).unwrap();
    assert_eq!(undone.restored, ["a.txt"]);
    assert!(undone.skipped.is_empty(), "{:?}", undone.skipped);
    assert_eq!(
        std::fs::read_to_string(root_path.join("a.txt")).unwrap(),
        "Hallo Welt\n"
    );
    assert_eq!(journal.history().unwrap()[0].state, ReplaceRunState::Undone);

    // 3. Uncertain failure where server did NOT execute rename: backup stays,
    // `undo` sees original SHA-256 on pending entry and leaves file untouched.
    let mut unapplied = ControlledBackend::new(&root);
    unapplied.promote_behavior = PromoteBehavior::FailBeforeRename;
    let summary2 = content_replace_with(
        &journal,
        &unapplied,
        &root,
        &make_request("Welt", "Erde", ReplaceSelection::All),
        &root,
        &|_| true,
        &AtomicBool::new(false),
    )
    .unwrap();
    let id2 = summary2
        .undo_id
        .expect("uncertain promote failure must retain undo_id");
    let undone2 = journal.undo(&id2, &|_| Ok(ok_backend.clone())).unwrap();
    assert!(undone2.restored.is_empty());
    assert!(undone2.skipped.is_empty());
    assert_eq!(
        std::fs::read_to_string(root_path.join("a.txt")).unwrap(),
        "Hallo Welt\n"
    );
}

fn reason_claims_unchanged(cause: &str) -> bool {
    ReplaceSkip::WriteFailed(cause.to_string())
        .message()
        .contains("Datei unverändert")
}

/// `R1-1-005` (`K1`), `R1-1-013` (`K1`) and `R1-1-015` (`K2`):
/// - Duplicate entries in `ReplaceSelection::Files` execute once and undo in one step;
/// - Cancel during slow stage writing stops before `promote_staged`;
/// - `confirm_namespace` is invoked after `promote_staged` and retains backups on failure.
#[test]
fn replace_task_deduplicates_files_honors_stage_cancel_and_confirms_namespace() {
    let dir = tempfile::tempdir().unwrap();
    let root_path = dir.path().join("work");
    std::fs::create_dir_all(root_path.join("sub")).unwrap();
    let root = root_path.to_string_lossy().replace('\\', "/");
    let journal = ReplaceJournal::open_at(dir.path().join("journal"), [4u8; 32]);

    // 1. R1-1-005: Duplicate `ReplaceSelection::Files` entries on a serial non-local backend.
    std::fs::write(root_path.join("dup.txt"), "x\n").unwrap();
    let serial = ControlledBackend::new(&root);
    let selection = ReplaceSelection::Files(vec![
        "dup.txt".into(),
        "dup.txt".into(),
        "dup.txt".into(),
    ]);
    let summary = content_replace_with(
        &journal,
        &serial,
        &root,
        &make_request("x", "xx", selection),
        &root,
        &|_| true,
        &AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(
        (
            summary.files_searched,
            summary.files_changed,
            summary.replacements
        ),
        (1, 1, 1)
    );
    assert_eq!(
        std::fs::read_to_string(root_path.join("dup.txt")).unwrap(),
        "xx\n"
    );
    // R1-1-015: confirm_namespace was called for `root`!
    assert_eq!(*serial.confirm_parents.lock().unwrap(), vec![root.clone()]);
    let dup_id = summary.undo_id.unwrap();
    let undo_backend = Arc::new(ControlledBackend::new(&root));
    let undone = journal
        .undo(&dup_id, &|_| Ok(undo_backend.clone() as BackendHandle))
        .unwrap();
    assert_eq!(undone.restored, ["dup.txt"]);
    assert_eq!(
        std::fs::read_to_string(root_path.join("dup.txt")).unwrap(),
        "x\n"
    );
    assert_eq!(
        *undo_backend.confirm_parents.lock().unwrap(),
        vec![root.clone()]
    );

    // 2. R1-1-013: Cancel triggered mid-upload during `publish` prevents `promote_staged`.
    let large_original = format!("Welt {}", "z".repeat(600 * 1024));
    std::fs::write(root_path.join("sub").join("slow.txt"), &large_original).unwrap();
    let cancel = Arc::new(AtomicBool::new(false));
    let mut canceling = ControlledBackend::new(&root);
    canceling.cancel_on_write = Some(cancel.clone());
    let summary = content_replace_with(
        &journal,
        &canceling,
        &root,
        &make_request(
            "Welt",
            "Erde",
            ReplaceSelection::Files(vec!["sub/slow.txt".into()]),
        ),
        &root,
        &|_| true,
        &cancel,
    )
    .unwrap();
    assert!(summary.canceled);
    assert_eq!(canceling.promote_calls.load(Ordering::Relaxed), 0);
    assert_eq!((summary.files_changed, summary.undo_id), (0, None));
    assert_eq!(
        std::fs::read_to_string(root_path.join("sub").join("slow.txt")).unwrap(),
        large_original
    );
    // Stage file was cleaned up.
    assert_eq!(
        std::fs::read_dir(root_path.join("sub")).unwrap().count(),
        1
    );

    // 3. R1-1-015: Post-promote `confirm_namespace` failure preserves backup for `undo`.
    std::fs::write(root_path.join("sub").join("confirm.txt"), "Welt\n").unwrap();
    let mut unconfirmed = ControlledBackend::new(&root);
    unconfirmed.fail_confirm_namespace = true;
    let summary = content_replace_with(
        &journal,
        &unconfirmed,
        &root,
        &make_request(
            "Welt",
            "Erde",
            ReplaceSelection::Files(vec!["sub/confirm.txt".into()]),
        ),
        &root,
        &|_| true,
        &AtomicBool::new(false),
    )
    .unwrap();
    let confirm_id = summary
        .undo_id
        .expect("post-promote namespace error must retain backup");
    assert_eq!(
        std::fs::read_to_string(root_path.join("sub").join("confirm.txt")).unwrap(),
        "Erde\n"
    );
    let ok_handle: BackendHandle = Arc::new(ControlledBackend::new(&root));
    let restored = journal.undo(&confirm_id, &|_| Ok(ok_handle.clone())).unwrap();
    assert_eq!(restored.restored, ["sub/confirm.txt"]);
    assert_eq!(
        std::fs::read_to_string(root_path.join("sub").join("confirm.txt")).unwrap(),
        "Welt\n"
    );

    // 4. `namespace_parent` and `namespace_dir` preserve Unix and Windows roots.
    let local_be = LocalBackend::new(Path::new(&root).to_str().unwrap());
    assert_eq!(namespace_parent(&local_be, "/a.txt"), "/");
    assert_eq!(namespace_parent(&local_be, "/dir/a.txt"), "/dir");
    assert_eq!(namespace_parent(&local_be, "C:/a.txt"), "C:/");
    assert_eq!(namespace_parent(&local_be, "C:/dir/a.txt"), "C:/dir");
    assert_eq!(namespace_parent(&local_be, "//?/C:/a.txt"), "//?/C:/");
    assert_eq!(
        namespace_parent(&local_be, "//?/Volume{abcd}/a.txt"),
        "//?/Volume{abcd}/"
    );
    assert_eq!(
        namespace_parent(&local_be, "//server/share/a.txt"),
        "//server/share"
    );
    assert_eq!(namespace_parent(&local_be, "a.txt"), ".");
    assert_eq!(namespace_parent(&serial, "a.txt"), "");
    assert_eq!(namespace_dir(&local_be, "C:"), "C:/");
    assert_eq!(namespace_dir(&local_be, ""), ".");
}
