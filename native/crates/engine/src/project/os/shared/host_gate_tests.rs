//! Project Sync, the share host gate against a project list in a temporary
//! folder (plan C4 „Schutz im Share-Host“, „Nebenläufigkeit im
//! Share-Host“, „Fassung des eigenen Dienstes“; B7-03, N7-01; review
//! findings R1-B-07, R1-N-02).
use super::*;
use crate::bisync::frozen_pair;
use crate::project::{ProjectShared, Role};

const ID: &str = "0123456789abcdef0123456789abcdef";
const INNER_ID: &str = "fedcba9876543210fedcba9876543210";

/// The project `Alpha` in `<temp>/proj` (folders `src` and `doc`) with the
/// given work folders; its list in `<temp>/ad/projects`; the gate of this
/// thread reads that list and names this device `Laptop`.
struct Fixture {
    store: ProjectStore,
    base: PathBuf,
    root: PathBuf,
    _hook: ThreadHook,
    _temp: tempfile::TempDir,
}

impl Fixture {
    fn new(work_folders: &[&str]) -> Self {
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path().canonicalize().unwrap();
        let root = base.join("proj");
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::create_dir_all(root.join("doc")).unwrap();
        let store = ProjectStore::at(base.join("ad").join("projects"));
        save(&store, ID, "Alpha", &root, work_folders);
        let hook = hook_thread(store.clone(), "Laptop");
        Self {
            store,
            base,
            root,
            _hook: hook,
            _temp: temp,
        }
    }

    fn set_state(&self, state: WorkState) {
        let change = |work: &mut crate::project::WorkFile| {
            work.state = state;
            Ok(())
        };
        self.store.update_work(ID, change).unwrap();
    }

    /// The gate's answer for the local `path` (its effective path).
    fn check(&self, path: &Path, change: Change) -> io::Result<Option<HostWriteHold>> {
        let text = path.to_string_lossy();
        check_remote_change_in(&self.store, &text, Some(path), change)
    }

    /// The gate's answer for `<project folder>/<relative>`.
    fn at(&self, relative: &str, change: Change) -> io::Result<Option<HostWriteHold>> {
        self.check(&self.root.join(relative), change)
    }

    /// The gate's answer for the spelling `text` without an effective path.
    fn spelled(&self, text: &str, change: Change) -> io::Result<Option<HostWriteHold>> {
        check_remote_change_in(&self.store, text, None, change)
    }
}

fn save(store: &ProjectStore, id: &str, name: &str, root: &Path, work_folders: &[&str]) {
    let mut shared = ProjectShared::new(id.into(), name.into(), "hub".into(), "Hub".into());
    shared.work_folders = work_folders.iter().map(|f| f.to_string()).collect();
    let record = ProjectRecord {
        id: id.into(),
        name: name.into(),
        root: root.to_string_lossy().into_owned(),
        role: Role::Hub,
        hub_device_id: "hub".into(),
        members: Vec::new(),
        shared: Some(shared),
        protection: Default::default(),
    };
    store.save(&record).unwrap();
}

fn active(goal: &str) -> WorkState {
    WorkState::Active {
        seq: 1,
        goal: goal.into(),
        reason: "Test".into(),
        since_ms: 0,
    }
}

/// The holder of an allowed write that touches a project.
fn held(result: io::Result<Option<HostWriteHold>>) -> HostWriteHold {
    match result {
        Ok(Some(hold)) => hold,
        Ok(None) => panic!("kein Projekt berührt"),
        Err(error) => panic!("abgelehnt: {error}"),
    }
}

/// An allowed write outside every project.
fn untouched(result: io::Result<Option<HostWriteHold>>) -> bool {
    matches!(result, Ok(None))
}

fn refusal(result: io::Result<Option<HostWriteHold>>) -> io::Error {
    match result {
        Ok(_) => panic!("Schreiben wurde zugelassen"),
        Err(error) => error,
    }
}

#[test]
fn project_sync_task_host_gate_refuses_frozen_work_folders_and_their_ancestors() {
    let fixture = Fixture::new(&["src"]);
    // Idle: the write is let through and holds the project's lock.
    drop(held(fixture.at("src/a.txt", Change::Entry)));
    assert!(untouched(fixture.at("doc/b.txt", Change::Entry)));

    fixture.set_state(active("Login reparieren"));
    let error = refusal(fixture.at("src/a.txt", Change::Entry));
    assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
    assert!(frozen_pair(&error).is_some());
    assert_eq!(
        error.to_string(),
        "Eingefroren: Projekt Alpha, Gerät Laptop arbeitet (Ziel Login reparieren) – nach `submit` wieder möglich"
    );
    // The work folder itself and a new folder below it.
    assert!(fixture.at("src", Change::Entry).is_err());
    assert!(fixture.at("src/neu/x.txt", Change::Entry).is_err());
    // Outside the work folders: unchanged.
    assert!(untouched(fixture.at("doc/b.txt", Change::Entry)));
    // A rename or delete of an ancestor contains the work folder; creating
    // or flushing the ancestor does not touch it.
    for ancestor in [&fixture.root, &fixture.base] {
        let error = refusal(fixture.check(ancestor, Change::Tree));
        assert!(frozen_pair(&error).is_some());
        assert!(untouched(fixture.check(ancestor, Change::Entry)));
    }
    let root = fixture.root.to_string_lossy();
    let whole = check_remote_write_in(&fixture.store, &root, Some(&fixture.root));
    assert!(whole.is_err());

    fixture.set_state(WorkState::Submitting { seq: 1 });
    let error = refusal(fixture.at("src/a.txt", Change::Entry));
    assert!(error.to_string().contains(SUBMITTING_GOAL), "{error}");

    let request_id = "r".to_string();
    fixture.set_state(WorkState::Submitted { seq: 1, request_id });
    drop(held(fixture.at("src/a.txt", Change::Tree)));
    fixture.set_state(WorkState::Idle);
    drop(held(fixture.check(&fixture.root, Change::Tree)));
}

#[test]
fn project_sync_task_host_gate_nested_projects_whole_folder_and_spelling() {
    let fixture = Fixture::new(&["."]);
    let inner = fixture.root.join("src/inner");
    std::fs::create_dir_all(&inner).unwrap();
    save(&fixture.store, INNER_ID, "Innen", &inner, &["."]);
    // Both projects contain the path: one lock each.
    let mut hold = held(fixture.check(&inner.join("x.txt"), Change::Entry));
    assert_eq!(hold.projects(), 2);
    // R1-B-07: a further entry of the same batch adds no handle.
    hold.absorb(held(fixture.check(&inner.join("y.txt"), Change::Entry)));
    assert_eq!(hold.projects(), 2);
    drop(hold);
    // R1-N-02: a spelling that climbs above its root cannot be placed; it
    // touches every project.
    let above = "../frei.txt";
    assert_eq!(held(fixture.spelled(above, Change::Entry)).projects(), 2);
    // The outer project freezes: also the idle inner project's path.
    fixture.set_state(active("Aufräumen"));
    assert!(fixture.check(&inner.join("x.txt"), Change::Entry).is_err());
    assert!(fixture.spelled(above, Change::Entry).is_err());
    // `.` is the whole project folder, `.se-project` included.
    assert!(fixture.at("doc/b.txt", Change::Entry).is_err());
    assert!(fixture.at(".se-project/x", Change::Entry).is_err());
    // Next to the project folder: unchanged.
    let beside = fixture.base.join("frei.txt");
    assert!(untouched(fixture.check(&beside, Change::Entry)));
    // Without an effective path the spelling counts, without letter case.
    let upper = fixture.root.join("DOC/B.TXT");
    let upper = upper.to_string_lossy().to_uppercase();
    assert!(fixture.spelled(&upper, Change::Entry).is_err());
    let beside = beside.to_string_lossy();
    assert!(untouched(fixture.spelled(&beside, Change::Entry)));
    let parent = fixture.base.to_string_lossy().to_uppercase();
    assert!(untouched(fixture.spelled(&parent, Change::Entry)));
    assert!(fixture.spelled(&parent, Change::Tree).is_err());
}

#[test]
fn project_sync_task_host_gate_unreadable_state_and_empty_list() {
    let fixture = Fixture::new(&["src"]);
    let work = fixture.store.dir().join(format!("{ID}.work.json"));
    std::fs::write(work, b"kein json").unwrap();
    let error = refusal(fixture.at("src/a.txt", Change::Entry));
    assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
    let text = error.to_string();
    assert!(text.starts_with("Projektzustand nicht lesbar"), "{text}");
    assert!(frozen_pair(&error).is_none());
    // Outside every project the state is not read.
    assert!(untouched(fixture.at("doc/b.txt", Change::Entry)));
    // No project registered: nothing is touched.
    let empty = ProjectStore::at(fixture.base.join("leer"));
    let path = fixture.root.join("src/a.txt");
    let text = path.to_string_lossy();
    let answer = check_remote_change_in(&empty, &text, Some(&path), Change::Tree);
    assert!(untouched(answer));
}

#[test]
fn project_sync_task_host_gate_quiet_waits_for_an_open_holder() {
    let fixture = Fixture::new(&["src"]);
    let hold = held(fixture.at("src/a.txt", Change::Entry));
    // `start` stores `Active` first, then probes the lock.
    fixture.set_state(active("Login reparieren"));
    assert!(!try_quiet(&fixture.store, ID).unwrap());
    let quarter = Duration::from_millis(250);
    assert!(!wait_quiet(&fixture.store, ID, quarter).unwrap());
    drop(hold);
    assert!(try_quiet(&fixture.store, ID).unwrap());
    assert!(wait_quiet(&fixture.store, ID, Duration::from_secs(1)).unwrap());
    // Every later write sees `Active`.
    assert!(fixture.at("src/a.txt", Change::Entry).is_err());
}

#[test]
fn project_sync_task_host_gate_note_older_than_heartbeat_is_stale() {
    let temp = tempfile::tempdir().unwrap();
    let gate = temp.path().join(GATE_FILE);
    let now = now_secs();
    // A running service without a note: an older version.
    assert!(stale_against(&gate, now, 15).unwrap());
    announce_to(&gate, now - 60).unwrap();
    assert!(stale_against(&gate, now, 15).unwrap());
    // Within one tick plus 2 s: fresh.
    announce_to(&gate, now - 17).unwrap();
    assert!(!stale_against(&gate, now, 15).unwrap());
    announce_to(&gate, now - 18).unwrap();
    assert!(stale_against(&gate, now, 15).unwrap());
    announce_to(&gate, now).unwrap();
    assert!(!stale_against(&gate, now, 15).unwrap());
    let text = std::fs::read_to_string(&gate).unwrap();
    let note: GateNote = serde_json::from_str(&text).unwrap();
    assert_eq!(note.version, env!("CARGO_PKG_VERSION"));
    std::fs::write(&gate, b"kaputt").unwrap();
    assert!(stale_against(&gate, now, 15).is_err());
}
