//! Project Sync, the host cases through `GuardedBackend` over a local
//! folder (plan C4 „Schutz im Share-Host“, „Nebenläufigkeit im
//! Share-Host“, „Zuordnung der Host-Ablehnung“; M4): another device's
//! writes into a frozen work folder are refused, reads and writes elsewhere
//! stay as they were, and the refusal reaches the client as `FrozenPair`.
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::export_config::ExportAccess;
use super::fs_error::{into_io, response};
use super::fs_guard_backend::GuardedBackend;
use super::fs_host_policy::TargetPolicy;
use super::wire::{FsErrorKind, FsResponse};
use crate::bisync::frozen_pair;
use crate::project::host_gate::{hook_thread, try_quiet, ThreadHook};
use crate::project::{ProjectRecord, ProjectShared, ProjectStore, Role, WorkFile, WorkState};
use crate::vfs::{Backend, LocalBackend};

const ID: &str = "00112233445566778899aabbccddeeff";

/// The local folder `<temp>/share` shared read-write; the project `Alpha`
/// in `<temp>/share/proj` (folders `src` with `a.txt` = „alt“ and `doc`)
/// with the work folder `src`; its list in `<temp>/ad/projects`. The gate
/// of this thread reads that list and names this device `Laptop`.
struct Share {
    guarded: GuardedBackend,
    store: ProjectStore,
    export: PathBuf,
    _hook: ThreadHook,
    _temp: tempfile::TempDir,
}

impl Share {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path().canonicalize().unwrap();
        let export = base.join("share");
        let root = export.join("proj");
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::create_dir_all(root.join("doc")).unwrap();
        std::fs::write(root.join("src/a.txt"), b"alt").unwrap();
        let store = ProjectStore::at(base.join("ad").join("projects"));
        let mut shared = ProjectShared::new(ID.into(), "Alpha".into(), "hub".into(), "Hub".into());
        shared.work_folders = vec!["src".into()];
        let record = ProjectRecord {
            id: ID.into(),
            name: "Alpha".into(),
            root: text(&root),
            role: Role::Hub,
            hub_device_id: "hub".into(),
            members: Vec::new(),
            shared: Some(shared),
        };
        store.save(&record).unwrap();
        let hook = hook_thread(store.clone(), "Laptop");
        let local = LocalBackend::new(&text(&export));
        let policy =
            TargetPolicy::new(ExportAccess::ReadWrite, false, true).with_root(&text(&export));
        Self {
            guarded: GuardedBackend::new(Arc::new(local), policy, None),
            store,
            export,
            _hook: hook,
            _temp: temp,
        }
    }

    /// The host path of `relative` below the shared folder.
    fn path(&self, relative: &str) -> String {
        text(&self.export.join(relative))
    }

    fn content(&self, relative: &str) -> String {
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

    fn set_state(&self, state: WorkState) {
        let change = |work: &mut WorkFile| {
            work.state = state;
            Ok(())
        };
        self.store.update_work(ID, change).unwrap();
    }
}

fn text(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn active() -> WorkState {
    WorkState::Active {
        seq: 1,
        goal: "Login reparieren".into(),
        reason: "Test".into(),
        since_ms: 0,
    }
}

/// The refusal of the gate: `PermissionDenied` with a `FrozenPair`.
fn frozen<T>(result: io::Result<T>) -> io::Error {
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
