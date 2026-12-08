//! Project Sync, the host cases through `GuardedBackend` over a local
//! folder (plan C4 „Schutz im Share-Host“, „Nebenläufigkeit im
//! Share-Host“, „Zuordnung der Host-Ablehnung“; M4): another device's
//! writes into a frozen work folder are refused, reads and writes elsewhere
//! stay as they were, and the refusal reaches the client as `FrozenPair`.
//! Review findings R1-B-06, R1-B-07, R1-B-09 (B7-02 (d)) and R1-N-01; the
//! ranged uploads of B7-02 (b) are in `server_stage_ranges_tests.rs`, which
//! uses this fixture, and both cases over the wire in
//! `fs_guard_gate_wire_tests.rs` (Tor 2 R12-N-05).
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::export_config::ExportAccess;
use super::fs_error::{into_io, response};
use super::fs_guard_backend::GuardedBackend;
use super::fs_guard_hold::all_held;
use super::fs_host_policy::{gate, TargetPolicy};
use super::fs_path_adapter::create_directory_link;
use super::wire::{FsErrorKind, FsResponse};
use crate::bisync::frozen_pair;
use crate::project::host_gate::{hook_thread, try_quiet, ThreadHook};
use crate::project::{
    Change, ProjectRecord, ProjectShared, ProjectStore, Role, WorkFile, WorkState,
};
use crate::vfs::{
    Backend, BackendExtensions, BatchPut, BatchPutOutcome, LocalBackend, Scheme,
    StagedWriteCapabilities, VfsMeta, VfsResult,
};

const ID: &str = "00112233445566778899aabbccddeeff";
/// The project of R1-N-01 whose work folder is a link.
const LINKED_ID: &str = "ffeeddccbbaa99887766554433221100";

/// The local folder `<temp>/share` shared read-write; the project `Alpha`
/// in `<temp>/share/proj` (folders `src` with `a.txt` = „alt“ and `doc`)
/// with the work folder `src`; its list in `<temp>/ad/projects`. The gate
/// of this thread reads that list and names this device `Laptop`.
pub(in crate::share) struct Share {
    pub(in crate::share) guarded: GuardedBackend,
    pub(in crate::share) store: ProjectStore,
    pub(in crate::share) export: PathBuf,
    _hook: ThreadHook,
    _temp: tempfile::TempDir,
}

impl Share {
    pub(in crate::share) fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path().canonicalize().unwrap();
        let export = base.join("share");
        let root = export.join("proj");
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::create_dir_all(root.join("doc")).unwrap();
        std::fs::write(root.join("src/a.txt"), b"alt").unwrap();
        let store = ProjectStore::at(base.join("ad").join("projects"));
        save(&store, ID, "Alpha", &root, &["src"]);
        let hook = hook_thread(store.clone(), "Laptop");
        let local = LocalBackend::new(&text(&export));
        Self {
            guarded: GuardedBackend::new(Arc::new(local), policy(&export), None),
            store,
            export,
            _hook: hook,
            _temp: temp,
        }
    }

    /// The host path of `relative` below the shared folder.
    pub(in crate::share) fn path(&self, relative: &str) -> String {
        text(&self.export.join(relative))
    }

    pub(in crate::share) fn content(&self, relative: &str) -> String {
        let mut reader = self.guarded.open_read(&self.path(relative)).unwrap();
        let mut content = String::new();
        reader.read_to_string(&mut content).unwrap();
        content
    }

    fn write(&self, relative: &str, bytes: &[u8]) -> io::Result<()> {
        let mut writer = self.guarded.open_write(&self.path(relative))?;
        writer.write_all(bytes)?;
        writer.flush()
    }

    pub(in crate::share) fn set_state(&self, state: WorkState) {
        set(&self.store, ID, state);
    }
}

/// The read-write policy of the local shared folder `export`.
fn policy(export: &Path) -> TargetPolicy {
    TargetPolicy::new(ExportAccess::ReadWrite, false, true).with_root(&text(export))
}

/// Registers the project `id` in `root` with `work_folders`.
pub(in crate::share) fn save(
    store: &ProjectStore,
    id: &str,
    name: &str,
    root: &Path,
    work_folders: &[&str],
) {
    let mut shared = ProjectShared::new(id.into(), name.into(), "hub".into(), "Hub".into());
    shared.work_folders = work_folders
        .iter()
        .map(|folder| folder.to_string())
        .collect();
    let record = ProjectRecord {
        id: id.into(),
        name: name.into(),
        root: text(root),
        role: Role::Hub,
        hub_device_id: "hub".into(),
        members: Vec::new(),
        shared: Some(shared),
    };
    store.save(&record).unwrap();
}

pub(in crate::share) fn set(store: &ProjectStore, id: &str, state: WorkState) {
    let change = |work: &mut WorkFile| {
        work.state = state;
        Ok(())
    };
    store.update_work(id, change).unwrap();
}

pub(in crate::share) fn text(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

pub(in crate::share) fn active() -> WorkState {
    WorkState::Active {
        seq: 1,
        goal: "Login reparieren".into(),
        reason: "Test".into(),
        since_ms: 0,
    }
}

/// The refusal of the gate: `PermissionDenied` with a `FrozenPair`.
pub(in crate::share) fn frozen<T>(result: io::Result<T>) -> io::Error {
    let error = match result {
        Ok(_) => panic!("Schreiben wurde zugelassen"),
        Err(error) => error,
    };
    assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
    assert!(error.to_string().starts_with("Eingefroren"), "{error}");
    assert!(frozen_pair(&error).is_some(), "{error}");
    error
}

#[test]
fn project_sync_task_host_guard_refuses_writes_into_a_frozen_work_folder() {
    let share = Share::new();
    share.set_state(active());
    let guarded = &share.guarded;
    let file = share.path("proj/src/a.txt");
    frozen(share.write("proj/src/a.txt", b"neu"));
    assert_eq!(share.content("proj/src/a.txt"), "alt");
    frozen(guarded.open_write_new(&share.path("proj/src/b.txt")));
    frozen(guarded.mkdir_all(&share.path("proj/src/neu")));
    frozen(guarded.remove_file(&file));
    frozen(guarded.rename(&file, &share.path("proj/doc/a.txt")));
    frozen(guarded.copy_file(&file, &share.path("proj/src/c.txt")));
    assert_eq!(share.content("proj/src/a.txt"), "alt");
    // Reading stays free.
    assert_eq!(guarded.list_dir(&share.path("proj/src")).unwrap().len(), 1);
    // Outside the work folders, and creating an existing ancestor: as before.
    share.write("proj/doc/b.txt", b"frei").unwrap();
    assert_eq!(share.content("proj/doc/b.txt"), "frei");
    guarded.mkdir_all(&share.path("proj")).unwrap();
    // A rename or delete of an ancestor of the work folder is refused.
    let root = share.path("proj");
    frozen(guarded.rename(&root, &share.path("verschoben")));
    frozen(guarded.remove_dir(&root));
    frozen(guarded.remove_dir(&share.path("proj/src")));
    assert_eq!(share.content("proj/src/a.txt"), "alt");
    // The refusal travels as its own kind.
    let refusal = frozen(share.write("proj/src/a.txt", b"neu"));
    let FsResponse::Err { kind, .. } = response(&refusal) else {
        panic!("Fehlerantwort erwartet");
    };
    assert_eq!(kind, Some(FsErrorKind::Frozen));

    // Without an order the work folder is written as before.
    share.set_state(WorkState::Idle);
    share.write("proj/src/a.txt", b"neu").unwrap();
    assert_eq!(share.content("proj/src/a.txt"), "neu");
}

#[test]
fn project_sync_task_host_guard_open_writer_keeps_the_host_lock() {
    let share = Share::new();
    let path = share.path("proj/src/a.txt");
    let mut writer = share.guarded.open_write(&path).unwrap();
    writer.write_all(b"vor").unwrap();
    // `start` stores `Active`, then probes the host lock: the writer opened
    // before still holds it.
    share.set_state(active());
    assert!(!try_quiet(&share.store, ID).unwrap());
    writer.write_all(b" start").unwrap();
    writer.flush().unwrap();
    drop(writer);
    assert!(try_quiet(&share.store, ID).unwrap());
    assert_eq!(share.content("proj/src/a.txt"), "vor start");
    // Every new write request sees `Active`.
    frozen(share.guarded.open_write(&path));
    assert_eq!(share.content("proj/src/a.txt"), "vor start");
}

#[test]
fn project_sync_task_host_refusal_reaches_the_client_as_frozen_pair() {
    let share = Share::new();
    share.set_state(active());
    let refusal = frozen(share.write("proj/src/a.txt", b"neu"));
    let FsResponse::Err { kind, msg, .. } = response(&refusal) else {
        panic!("Fehlerantwort erwartet");
    };
    assert_eq!(serde_json::to_string(&kind).unwrap(), "\"frozen\"");
    let received = into_io(kind, msg);
    assert_eq!(received.kind(), io::ErrorKind::PermissionDenied);
    assert!(frozen_pair(&received).is_some());
    assert_eq!(received.to_string(), refusal.to_string());
    assert_eq!(
        received.to_string(),
        "Eingefroren: Projekt Alpha, Gerät Laptop arbeitet (Ziel Login reparieren) – nach `submit` wieder möglich"
    );
    // A peer of an older version reads the new kind as `Unknown`.
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "snake_case")]
    enum LegacyKind {
        PermissionDenied,
        #[serde(other)]
        Unknown,
    }
    let legacy: LegacyKind = serde_json::from_str("\"frozen\"").unwrap();
    assert!(matches!(legacy, LegacyKind::Unknown));
    assert!(!matches!(legacy, LegacyKind::PermissionDenied));
}

/// The local shared folder whose batch upload and exclusive folder creation
/// call `during` once the inner operation is done: `start` stores `Active`
/// while the operation still runs (R1-B-06).
struct Switching {
    inner: LocalBackend,
    during: Box<dyn Fn() + Send + Sync>,
}

impl Backend for Switching {
    fn scheme(&self) -> Scheme {
        self.inner.scheme()
    }
    fn root_display(&self) -> String {
        self.inner.root_display()
    }
    fn extensions(&self) -> Option<&dyn BackendExtensions> {
        Some(self)
    }
    fn is_local(&self) -> bool {
        true
    }
    fn list_dir(&self, path: &str) -> VfsResult<Vec<VfsMeta>> {
        self.inner.list_dir(path)
    }
    fn stat(&self, path: &str) -> VfsResult<VfsMeta> {
        self.inner.stat(path)
    }
    fn open_read(&self, path: &str) -> VfsResult<Box<dyn Read + Send>> {
        self.inner.open_read(path)
    }
    fn open_write(&self, path: &str) -> VfsResult<Box<dyn Write + Send>> {
        self.inner.open_write(path)
    }
    fn rename(&self, source: &str, destination: &str) -> VfsResult<()> {
        self.inner.rename(source, destination)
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
    fn put_batch(
        &self,
        entries: &[BatchPut],
        data: &mut dyn Read,
    ) -> VfsResult<Vec<BatchPutOutcome>> {
        let mut outcomes = Vec::new();
        for entry in entries {
            let mut writer = self.inner.open_write(&entry.path)?;
            io::copy(&mut Read::take(&mut *data, entry.size), &mut writer)?;
            writer.flush()?;
            outcomes.push(BatchPutOutcome::Published(entry.path.clone()));
        }
        (self.during)();
        Ok(outcomes)
    }
}

impl BackendExtensions for Switching {
    fn create_dir_exclusive(&self, path: &str) -> VfsResult<()> {
        std::fs::create_dir(path)?;
        (self.during)();
        Ok(())
    }
}

/// R1-B-06: an operation admitted before `start` that ends while the state
/// is already `Active` is reported as done (the checks after it leave out
/// the gate); the next request is refused.
#[test]
fn project_sync_task_host_completed_operation_is_not_reported_frozen() {
    let share = Share::new();
    let store = share.store.clone();
    let during = move || {
        // The operation still holds the host lock: `start` waits for it.
        assert!(!try_quiet(&store, ID).unwrap());
        set(&store, ID, active());
    };
    let switching = Switching {
        inner: LocalBackend::new(&text(&share.export)),
        during: Box::new(during),
    };
    let guarded = GuardedBackend::new(Arc::new(switching), policy(&share.export), None);
    let folder = share.path("proj/src/neu");
    guarded.create_dir_exclusive(&folder).unwrap();
    assert!(Path::new(&folder).is_dir());
    frozen(guarded.create_dir_exclusive(&share.path("proj/src/neu2")));

    share.set_state(WorkState::Idle);
    let entry = |relative: &str, size: u64| BatchPut {
        path: share.path(relative),
        size,
        mtime_ms: None,
    };
    let entries = [entry("proj/src/b.txt", 2), entry("proj/src/c.txt", 1)];
    let outcome = guarded.put_batch(&entries, &mut &b"bbc"[..]).unwrap();
    assert_eq!(outcome.len(), 2);
    assert_eq!(share.content("proj/src/b.txt"), "bb");
    assert_eq!(share.content("proj/src/c.txt"), "c");
    frozen(guarded.put_batch(&entries, &mut &b"bbc"[..]));
    assert_eq!(share.content("proj/src/b.txt"), "bb");
}

/// R1-B-07: the entries of a batch keep one lock per touched project until
/// the batch ends; an entry outside every work folder adds none.
#[test]
fn project_sync_task_host_batch_holds_one_lock_per_project() {
    let share = Share::new();
    let entries = [
        "proj/src/a.txt",
        "proj/src/b.txt",
        "proj/src/neu/c.txt",
        "proj/doc/d.txt",
    ];
    let checks = entries
        .iter()
        .map(|entry| gate(&share.path(entry), Change::Entry));
    let hold = all_held(checks).unwrap().expect("Arbeitsordner berührt");
    assert_eq!(hold.projects(), 1);
    // `start` waits until the batch ends.
    assert!(!try_quiet(&share.store, ID).unwrap());
    drop(hold);
    assert!(try_quiet(&share.store, ID).unwrap());
    let outside = all_held([gate(&share.path("proj/doc/d.txt"), Change::Entry)]).unwrap();
    assert!(outside.is_none());
}

/// R1-B-09 (B7-02 (d)): the capability queries answer the same before and
/// while the project is frozen; the gate refuses only the writes.
#[test]
fn project_sync_task_host_capabilities_unchanged_while_frozen() {
    let share = Share::new();
    let folder = share.path("proj/src");
    let capabilities = || {
        let guarded = &share.guarded;
        (
            guarded.staged_write_capabilities(&folder),
            guarded.probe_staged_write_capabilities(&folder).unwrap(),
            guarded.mount_path_capabilities(&folder).unwrap(),
        )
    };
    let before = capabilities();
    assert_eq!(before.0, StagedWriteCapabilities::complete());
    share.set_state(active());
    frozen(share.write("proj/src/a.txt", b"neu"));
    assert_eq!(capabilities(), before);
}

/// R1-N-01: the spelling prefilter keeps a project whose work folder is a
/// link to a folder outside the project folder: while it is frozen, writes
/// through the link and at its target are refused; writes next to it and
/// into the idle project stay free. Windows without the right to create
/// links checks only the last part and says so on stderr (R12-N-07).
#[test]
fn project_sync_task_host_prefilter_keeps_a_linked_work_folder() {
    let share = Share::new();
    let outside = share.export.join("aussen");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("a.txt"), b"alt").unwrap();
    let beta = share.export.join("beta");
    std::fs::create_dir_all(&beta).unwrap();
    let linked = create_directory_link(&outside, &beta.join("src"));
    save(&share.store, LINKED_ID, "Beta", &beta, &["src"]);
    set(&share.store, LINKED_ID, active());
    share.write("frei.txt", b"frei").unwrap();
    share.write("proj/src/a.txt", b"neu").unwrap();
    // Windows creates directory links only with the right to do so
    // (ERROR_PRIVILEGE_NOT_HELD, 1314). Without it only the writes next to
    // the link above are checked; the test says so instead of passing
    // silently (Tor 2 R12-N-07). Any other failure fails the test.
    if let Err(error) = &linked {
        assert!(
            cfg!(windows) && error.raw_os_error() == Some(1314),
            "Link nicht angelegt: {error}"
        );
        eprintln!(
            "project_sync_task_host_prefilter_keeps_a_linked_work_folder: ohne Link-Recht ({error}) – Schreiben durch den Link und an seinem Ziel nicht geprüft"
        );
        return;
    }
    frozen(share.write("beta/src/a.txt", b"neu"));
    frozen(share.write("aussen/a.txt", b"neu"));
    assert_eq!(share.content("aussen/a.txt"), "alt");
    share.write("frei.txt", b"wieder frei").unwrap();
}
