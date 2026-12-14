//! Project Sync, the share host's lock protocol around `start` and the
//! gate's project list (plan C4 „Nebenläufigkeit im Share-Host“: „Große
//! Übertragung läuft noch“, „Frist und Abfrage“, „Sperrreihenfolge“;
//! „Schutz im Share-Host“: „Kosten ohne Projekt“; Tor-1 conditions B7-02 (g),
//! B7-02 (h) and B7-03 Nr. 6).
use std::sync::atomic::AtomicBool;
use std::sync::mpsc;
use std::thread::JoinHandle;

use super::*;
use crate::bisync::frozen_pair;
use crate::project::os::signed_io::test_keys;
use crate::project::os::store::new_project_id;
use crate::project::{
    start_in, write_check_local_in, Env, Member, ProjectShared, Role, StartReport, StartWaits,
    WriteDecision,
};

/// The note of `start` while the host lock is still held after its wait
/// (`start.rs`, B7-02 (f)).
const TRANSFER_RUNNING: &str = "Eine Übertragung eines anderen Geräts in einen Arbeitsordner läuft noch – Schreiben dort bis zu ihrem Ende gesperrt.";

/// The member project `Demo` of this device in `<dir>/own` (work folder
/// `src`); the hub's folder is `<dir>/hub`, the list `<dir>/projects`.
struct Fixture {
    store: ProjectStore,
    id: String,
    /// `<dir>/own/src/a.txt`, a file in the work folder.
    inside: PathBuf,
}

impl Fixture {
    fn new(dir: &Path) -> Self {
        let id = new_project_id().unwrap();
        let root = dir.join("own");
        let hub = dir.join("hub");
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::create_dir_all(hub.join("src")).unwrap();
        let mut project = record(&id, "Demo", &root, Role::Member, &["src"]);
        project.members = vec![Member {
            device_id: "dev-hub".into(),
            label: "PC".into(),
            location: hub.to_string_lossy().into_owned(),
        }];
        let store = ProjectStore::at(dir.join("projects"));
        store.save(&project).unwrap();
        Self {
            store,
            id,
            inside: root.join("src").join("a.txt"),
        }
    }

    /// This device's write check for the file in the work folder.
    fn local_check(&self) -> WriteDecision {
        write_check_local_in(&self.store, &self.inside, Change::Entry)
            .unwrap()
            .unwrap()
    }

    fn host_quiet_seq(&self) -> Option<i64> {
        self.store.work_file(&self.id).unwrap().host_quiet_seq
    }
}

/// The project `id` named `name` in `root` with `work_folders`; the hub is
/// `dev-hub`.
fn record(id: &str, name: &str, root: &Path, role: Role, work_folders: &[&str]) -> ProjectRecord {
    let mut shared = ProjectShared::new(id.into(), name.into(), "dev-hub".into(), "PC".into());
    shared.work_folders = work_folders
        .iter()
        .map(|folder| folder.to_string())
        .collect();
    ProjectRecord {
        id: id.into(),
        name: name.into(),
        root: root.to_string_lossy().into_owned(),
        role,
        hub_device_id: "dev-hub".into(),
        members: Vec::new(),
        shared: Some(shared),
        protection: Default::default(),
    }
}

/// The member's project context (test keys, device `Laptop`).
fn member_env(store: ProjectStore) -> Env {
    let (_, keys, _) = test_keys();
    Env::new(store, Arc::new(keys), Vec::new(), "Laptop")
}

/// The gate's answer to another device's write on the local `path` (its
/// effective path).
fn remote_write(store: &ProjectStore, path: &Path) -> io::Result<Option<HostWriteHold>> {
    let text = path.to_string_lossy();
    check_remote_change_in(store, &text, Some(path), Change::Entry)
}

/// The gate's answer for `path`, asked on another thread with its own hook
/// (device `Laptop`); fails after 500 ms, when the gate waited for a lock.
fn gate_on_other_thread(store: &ProjectStore, path: &Path) -> io::Result<Option<HostWriteHold>> {
    let (send, receive) = mpsc::channel();
    let (store, path) = (store.clone(), path.to_path_buf());
    std::thread::spawn(move || {
        let _hook = hook_thread(store.clone(), "Laptop");
        let _ = send.send(remote_write(&store, &path));
    });
    receive
        .recv_timeout(Duration::from_millis(500))
        .expect("the gate waited instead of reading the state")
}

/// The holder of an admitted write that touches a project.
fn held(result: io::Result<Option<HostWriteHold>>) -> HostWriteHold {
    match result {
        Ok(Some(hold)) => hold,
        Ok(None) => panic!("kein Projekt berührt"),
        Err(error) => panic!("abgelehnt: {error}"),
    }
}

/// An admitted write outside every project.
fn untouched(result: io::Result<Option<HostWriteHold>>) -> bool {
    matches!(result, Ok(None))
}

/// The gate's refusal of a frozen project; its text.
fn frozen_refusal(result: io::Result<Option<HostWriteHold>>) -> String {
    let error = match result {
        Ok(_) => panic!("Schreiben wurde zugelassen"),
        Err(error) => error,
    };
    assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
    assert!(frozen_pair(&error).is_some(), "{error}");
    error.to_string()
}

/// Polls the stored work state (without the store lock, like the gate)
/// until `start` saved its order, at most 1 s; the order's sequence number.
fn stored_order(fixture: &Fixture, starting: &JoinHandle<Result<StartReport, String>>) -> i64 {
    let deadline = Instant::now() + Duration::from_secs(1);
    loop {
        let stored = fixture.store.work_file(&fixture.id).ok();
        if let Some(seq) = stored.and_then(|work| work.state.order_seq()) {
            return seq;
        }
        assert!(!starting.is_finished(), "`start` ended without an order");
        assert!(
            Instant::now() < deadline,
            "`start` saved no order within 1 s"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// B7-02 (g) (plan „Sperrreihenfolge“; suite case „B7-02:
/// Sperrreihenfolge“): while a write of another device holds the host lock
/// and `start` waits for it, the store lock is free and the gate reads the
/// stored `Active` without it; `start` sees the release within its wait.
#[test]
fn project_sync_task_start_waits_for_the_host_lock_without_the_store_lock() {
    let dir = tempfile::tempdir().unwrap();
    let fixture = Fixture::new(dir.path());
    // A write of another device admitted before `start` keeps the host lock.
    let hold = held(remote_write(&fixture.store, &fixture.inside));
    let waits = StartWaits {
        host: Duration::from_millis(1500),
        pairs: Duration::from_millis(300),
        answer: Duration::from_millis(100),
    };
    let store = fixture.store.clone();
    let starting = std::thread::spawn(move || {
        let env = member_env(store);
        let cancel = AtomicBool::new(false);
        start_in(&env, "Demo", "Parser", "Fehler", waits, &cancel)
    });
    let seq = stored_order(&fixture, &starting);
    // `start` saved `Active` and waits for the host lock: the store lock is
    // free meanwhile.
    let guard = fixture
        .store
        .lock_within(Some(Duration::from_millis(500)))
        .expect("`start` keeps the store lock while it waits for the host lock");
    assert!(
        !starting.is_finished(),
        "`start` ended while the host lock was held"
    );
    // The gate reads the state while this thread holds the store lock: the
    // next write of another device sees `Active`.
    let text = frozen_refusal(gate_on_other_thread(&fixture.store, &fixture.inside));
    assert_eq!(
        text,
        "Eingefroren: Projekt Demo, Gerät Laptop arbeitet (Ziel Parser) – nach `submit` wieder möglich"
    );
    drop(guard);
    // The writer closes within `start`'s wait: its next probe finds the lock
    // free and notes `host_quiet`.
    drop(hold);
    let report = starting.join().unwrap().unwrap();
    assert!(report.host_quiet, "{:?}", report.notes);
    assert!(
        !report.notes.iter().any(|note| note == TRANSFER_RUNNING),
        "{:?}",
        report.notes
    );
    assert_eq!(fixture.host_quiet_seq(), Some(seq));
}

/// B7-02 (h) (plan „Große Übertragung läuft noch“, „Frist und Abfrage“;
/// suite case „B7-02: Frist“): a write of another device holds the host lock
/// past `start`'s host wait: `start` reports the running transfer without
/// `host_quiet` and writing stays refused; once the writer closed, the next
/// `write_check` notes `host_quiet` and allows.
#[test]
fn project_sync_task_start_reports_a_transfer_that_outlasts_its_host_wait() {
    // The plan's deadline (60 s) and poll interval (100 ms); the test
    // shortens the deadline through `StartWaits`.
    assert_eq!(StartWaits::default().host, Duration::from_secs(60));
    assert_eq!(QUIET_POLL, Duration::from_millis(100));
    let dir = tempfile::tempdir().unwrap();
    let fixture = Fixture::new(dir.path());
    let _hook = hook_thread(fixture.store.clone(), "Laptop");
    let env = member_env(fixture.store.clone());
    let hold = held(remote_write(&fixture.store, &fixture.inside));
    let waits = StartWaits {
        host: Duration::from_millis(300),
        pairs: Duration::from_millis(300),
        answer: Duration::from_millis(100),
    };
    let cancel = AtomicBool::new(false);
    let begun = Instant::now();
    let report = start_in(&env, "Demo", "Parser", "Fehler", waits, &cancel).unwrap();
    assert!(begun.elapsed() >= waits.host);
    assert!(report.state.is_active() && !report.joined);
    assert!(!report.host_quiet);
    assert!(
        report.notes.iter().any(|note| note == TRANSFER_RUNNING),
        "{:?}",
        report.notes
    );
    let seq = report.state.order_seq().unwrap();
    assert_eq!(fixture.host_quiet_seq(), None);
    // Writing stays refused: on this device until the transfer ended, and
    // for every new write of another device.
    let refused = fixture.local_check();
    assert!(!refused.allowed, "{refused:?}");
    assert!(
        refused
            .hint
            .as_deref()
            .is_some_and(|hint| hint.contains("Übertragung")),
        "{refused:?}"
    );
    assert_eq!(fixture.host_quiet_seq(), None);
    frozen_refusal(remote_write(&fixture.store, &fixture.inside));
    // The writer closes: the next write check finds the lock free.
    drop(hold);
    let allowed = fixture.local_check();
    assert!(allowed.allowed && allowed.hint.is_none(), "{allowed:?}");
    assert_eq!(fixture.host_quiet_seq(), Some(seq));
}

fn set_active(store: &ProjectStore, id: &str) {
    store
        .update_work(id, |work| {
            work.state = WorkState::Active {
                seq: 1,
                goal: "Parser".into(),
                reason: "Test".into(),
                since_ms: 0,
            };
            Ok(())
        })
        .unwrap();
}

fn conf_path(store: &ProjectStore, id: &str) -> PathBuf {
    store.dir().join(format!("{id}.conf"))
}

/// The change time of `<id>.conf` in a store signature.
fn changed_at(signature: &[(String, Option<SystemTime>)], id: &str) -> SystemTime {
    let name = format!("{id}.conf");
    signature
        .iter()
        .find(|(entry, _)| *entry == name)
        .and_then(|(_, time)| *time)
        .expect("change time of the `.conf` file")
}

fn set_change_time(path: &Path, time: SystemTime) {
    let file = std::fs::OpenOptions::new().write(true).open(path).unwrap();
    file.set_modified(time).unwrap();
}

/// B7-03 Nr. 6 (plan „Kosten ohne Projekt“; suite case „B7-03:
/// Zwischenspeicher“): the gate keeps its project list while the names and
/// change times of the `.conf` files stay the same; a new `.conf` (even
/// with the same change time) and a changed change time are read at the
/// next check; a removed `.conf` drops its project.
#[test]
#[ignore = "alone in its process: the host gate keeps one project list per process, which parallel gate checks replace; Suite project-sync-task"]
fn project_sync_task_host_gate_keeps_its_project_list_until_a_conf_file_changes() {
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path().canonicalize().unwrap();
    let store = ProjectStore::at(base.join("ad").join("projects"));
    let _hook = hook_thread(store.clone(), "Laptop");
    let (alpha, beta) = (base.join("proj"), base.join("beta"));
    for folder in [alpha.join("src"), alpha.join("doc"), beta.join("src")] {
        std::fs::create_dir_all(folder).unwrap();
    }
    let alpha_src = alpha.join("src").join("a.txt");
    let alpha_doc = alpha.join("doc").join("b.txt");
    let beta_src = beta.join("src").join("x.txt");
    let (alpha_id, beta_id) = (new_project_id().unwrap(), new_project_id().unwrap());
    let mut alpha_record = record(&alpha_id, "Alpha", &alpha, Role::Hub, &["src"]);
    store.save(&alpha_record).unwrap();
    set_active(&store, &alpha_id);
    // The first check reads the list.
    frozen_refusal(remote_write(&store, &alpha_src));
    assert!(untouched(remote_write(&store, &alpha_doc)));

    // Kept: Alpha's `.conf` names `doc` now, under the same name and change
    // time; the gate still answers from the list it read.
    let signature = store.signature();
    let modified = changed_at(&signature, &alpha_id);
    let alpha_conf = conf_path(&store, &alpha_id);
    alpha_record.shared.as_mut().unwrap().work_folders = vec!["doc".into()];
    store.save(&alpha_record).unwrap();
    set_change_time(&alpha_conf, modified);
    assert_eq!(store.signature(), signature);
    let stored = store.read_record(&alpha_id).unwrap();
    assert_eq!(stored.work_folders().to_vec(), vec!["doc".to_string()]);
    frozen_refusal(remote_write(&store, &alpha_src));
    assert!(untouched(remote_write(&store, &alpha_doc)));

    // A new project within the same change time: its name changes the key,
    // the next check knows it ...
    store
        .save(&record(&beta_id, "Beta", &beta, Role::Hub, &["src"]))
        .unwrap();
    set_change_time(&conf_path(&store, &beta_id), modified);
    set_active(&store, &beta_id);
    let text = frozen_refusal(remote_write(&store, &beta_src));
    assert!(text.contains("Projekt Beta"), "{text}");
    // ... and the list read again carries Alpha's `doc`.
    frozen_refusal(remote_write(&store, &alpha_doc));
    assert!(untouched(remote_write(&store, &alpha_src)));

    // A changed change time alone: read again (Alpha's `src` back).
    alpha_record.shared.as_mut().unwrap().work_folders = vec!["src".into()];
    store.save(&alpha_record).unwrap();
    set_change_time(&alpha_conf, modified + Duration::from_secs(2));
    frozen_refusal(remote_write(&store, &alpha_src));
    assert!(untouched(remote_write(&store, &alpha_doc)));

    // A removed project drops out of the list.
    store.remove(&beta_id).unwrap();
    assert!(untouched(remote_write(&store, &beta_src)));
    frozen_refusal(remote_write(&store, &alpha_src));
}
