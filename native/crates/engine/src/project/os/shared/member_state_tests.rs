use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};
use std::sync::Arc;

use super::*;
use crate::project::core::files::MemberFile;
use crate::project::core::work::{open_requests, WorkState};
use crate::project::os::signed_io::test_keys;
use crate::vfs::{LocalBackend, Scheme, VfsMeta, VfsResult};

type ReadStream = Box<dyn std::io::Read + Send>;
type WriteStream = Box<dyn std::io::Write + Send>;

const PROJECT: &str = "0123456789abcdef0123456789abcdef";

struct Member {
    _dir: tempfile::TempDir,
    root: String,
    backend: Arc<LocalBackend>,
    store: ProjectStore,
}

fn member() -> Member {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("folder").to_string_lossy().into_owned();
    std::fs::create_dir_all(&root).unwrap();
    let store = ProjectStore::at(dir.path().join("projects"));
    Member {
        backend: Arc::new(LocalBackend::new(&root)),
        root,
        store,
        _dir: dir,
    }
}

fn place(member: &Member) -> OwnPlace<'_> {
    OwnPlace {
        backend: member.backend.as_ref(),
        root: &member.root,
        project_id: PROJECT,
        hub_id: "dev-hub",
    }
}

/// A backend whose reads wait until the test ends them.
struct BlockingBackend {
    inner: LocalBackend,
    released: Arc<AtomicBool>,
}

impl crate::vfs::Backend for BlockingBackend {
    fn scheme(&self) -> Scheme {
        self.inner.scheme()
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
    fn open_read(&self, path: &str) -> VfsResult<ReadStream> {
        while !self.released.load(AtomicOrdering::SeqCst) {
            std::thread::sleep(Duration::from_millis(10));
        }
        self.inner.open_read(path)
    }
    fn open_write(&self, path: &str) -> VfsResult<WriteStream> {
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

#[test]
fn project_member_state_read_tells_valid_missing_and_unreadable_apart() {
    let x = member();
    let (hub, keys, _) = test_keys();
    let mut work = WorkFile::default();
    let backend: BackendHandle = x.backend.clone();

    let missing = read_fresh(
        backend.clone(),
        &x.root,
        &hub,
        PROJECT,
        "dev-x",
        &work,
        READ_LIMIT,
    );
    assert_eq!(missing, Fresh::Missing { ever_valid: false });

    publish_own(&x.store, &place(&x), &keys, 100, false, |work| {
        work.state = WorkState::Active {
            seq: 100,
            goal: "Ziel".into(),
            reason: "Grund".into(),
            since_ms: 100,
        };
        Ok(())
    })
    .unwrap();
    let valid = read_fresh(
        backend.clone(),
        &x.root,
        &hub,
        PROJECT,
        "dev-x",
        &work,
        READ_LIMIT,
    );
    let Fresh::Valid {
        seq,
        state,
        new: true,
    } = &valid
    else {
        panic!("{valid:?}");
    };
    assert!(state.frozen);
    assert_eq!(state.goal, "Ziel");
    let seen = record_seen(&mut work, "dev-x", &valid, "state/dev-x.json");
    assert!(seen.frozen && seen.ever_valid);
    assert_eq!(seen.seq, *seq);

    // The same file again: valid, not new, nothing reported.
    let again = read_fresh(
        backend.clone(),
        &x.root,
        &hub,
        PROJECT,
        "dev-x",
        &work,
        READ_LIMIT,
    );
    assert!(matches!(again, Fresh::Valid { new: false, .. }));
    record_seen(&mut work, "dev-x", &again, "state/dev-x.json");
    assert!(work.refused.is_empty());

    // Deleted by someone else: missing, but a valid one was read before.
    std::fs::remove_file(state_file(&x)).unwrap();
    let gone = read_fresh(
        backend.clone(),
        &x.root,
        &hub,
        PROJECT,
        "dev-x",
        &work,
        READ_LIMIT,
    );
    assert_eq!(gone, Fresh::Missing { ever_valid: true });
    let seen = record_seen(&mut work, "dev-x", &gone, "state/dev-x.json");
    assert!(seen.frozen, "the last valid state stays in force");

    // A garbled file: unreadable, reported, last valid state stays.
    std::fs::write(state_file(&x), b"{").unwrap();
    let garbled = read_fresh(backend, &x.root, &hub, PROJECT, "dev-x", &work, READ_LIMIT);
    assert!(matches!(garbled, Fresh::Unreadable(_)));
    let seen = record_seen(&mut work, "dev-x", &garbled, "state/dev-x.json");
    assert!(seen.frozen);
    assert_eq!(work.refused.len(), 1);

    // A read that does not answer in time.
    let released = Arc::new(AtomicBool::new(false));
    let blocking: BackendHandle = Arc::new(BlockingBackend {
        inner: LocalBackend::new(&x.root),
        released: released.clone(),
    });
    let started = std::time::Instant::now();
    let late = read_fresh(
        blocking,
        &x.root,
        &hub,
        PROJECT,
        "dev-x",
        &work,
        Duration::from_millis(200),
    );
    released.store(true, AtomicOrdering::SeqCst);
    assert!(matches!(late, Fresh::Unreadable(reason) if reason.contains("keine Antwort")));
    assert!(started.elapsed() < Duration::from_secs(2));
}

fn state_file(x: &Member) -> std::path::PathBuf {
    std::path::Path::new(&x.root).join(".se-project/state/dev-x.json")
}

#[test]
fn project_smaller_sequence_number_under_the_lock_keeps_the_last_state() {
    let mut work = WorkFile::default();
    let frozen = MemberStateFile {
        frozen: true,
        order_seq: 50,
        ..MemberStateFile::default()
    };
    let newer = Fresh::Valid {
        seq: 50,
        state: frozen,
        new: true,
    };
    record_seen(&mut work, "dev-x", &newer, "p");
    // The other reader (tick or run thread) records the same file again:
    // unchanged, no refusal (Tor 2 R2-N-04).
    record_seen(&mut work, "dev-x", &newer, "p");
    // A read that started earlier ends later with an older file: valid
    // when read, outdated by the other reader meanwhile – the last state
    // stays and nothing is refused.
    let older = Fresh::Valid {
        seq: 40,
        state: MemberStateFile::default(),
        new: true,
    };
    let seen = record_seen(&mut work, "dev-x", &older, "p");
    assert!(seen.frozen);
    assert_eq!(seen.seq, 50);
    assert!(work.refused.is_empty(), "{:?}", work.refused);
    // A file already smaller than the processed one when read (replayed or
    // rolled back) is still refused.
    let x = member();
    let (hub, keys, _) = test_keys();
    publish_own(&x.store, &place(&x), &keys, 30, false, |_| Ok(())).unwrap();
    let backend: BackendHandle = x.backend.clone();
    let replayed = read_fresh(backend, &x.root, &hub, PROJECT, "dev-x", &work, READ_LIMIT);
    assert!(
        matches!(&replayed, Fresh::Unreadable(reason) if reason.contains("kleiner")),
        "{replayed:?}"
    );
    let seen = record_seen(&mut work, "dev-x", &replayed, "p");
    assert_eq!(seen.seq, 50);
    assert!(work.refused[0].contains("kleiner"), "{:?}", work.refused);
}

#[test]
fn project_requests_stay_until_acknowledged_and_run_once() {
    let x = member();
    let (hub, keys, _) = test_keys();
    let first = add_request(&x.store, &place(&x), &keys, 10, RequestKind::Submit).unwrap();
    let second = add_request(
        &x.store,
        &place(&x),
        &keys,
        11,
        RequestKind::Resolve {
            path: "src/a.rs".into(),
            keep: crate::project::core::work::Keep::This,
        },
    )
    .unwrap();
    assert_ne!(first, second);

    // The hub reads once after both: both are open, in order.
    let hub_work = WorkFile::default();
    let backend: BackendHandle = x.backend.clone();
    let Fresh::Valid { state, .. } = read_fresh(
        backend, &x.root, &hub, PROJECT, "dev-x", &hub_work, READ_LIMIT,
    ) else {
        panic!("no valid state");
    };
    let ids: Vec<&str> = state.requests.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, [first.as_str(), second.as_str()]);
    // After executing the first, only the second is open; after both, none.
    assert_eq!(open_requests(&state.requests, &first).len(), 1);
    assert!(open_requests(&state.requests, &second).is_empty());
    assert_eq!(open_requests(&state.requests, "").len(), 2);

    // The member drops acknowledged requests when it next writes.
    publish_own(&x.store, &place(&x), &keys, 12, false, |work| {
        assert!(crate::project::core::work::acknowledge(
            &mut work.requests,
            &first
        ));
        Ok(())
    })
    .unwrap();
    assert_eq!(x.store.work_file(PROJECT).unwrap().requests.len(), 1);
}

#[test]
fn project_join_replaces_a_left_state_and_add_member_adopts_its_number() {
    let x = member();
    let (hub, keys, _) = test_keys();
    // An earlier `leave` left `left: true` behind.
    publish_own(&x.store, &place(&x), &keys, 5, true, |_| Ok(())).unwrap();
    let member_file = MemberFile {
        label: "Laptop".into(),
        se_version: "0.5.221".into(),
    };
    let member_seq = write_join_files(&x.store, &place(&x), &keys, 5, &member_file).unwrap();

    // The hub checks member.json, adopts its number, then reads the state.
    let mut hub_work = WorkFile::default();
    hub_work.member_seen_mut("dev-x").ever_valid = true;
    hub_work.member_seen_mut("dev-x").left = true;
    let read: Checked<MemberFile> = shared_files::read_checked(
        x.backend.as_ref(),
        &shared_files::member_path(&x.root),
        &hub,
        PROJECT,
        FileKind::Member,
        "dev-x",
        &hub_work,
    );
    assert_eq!(
        read,
        Checked::New {
            seq: member_seq,
            value: member_file
        }
    );
    adopt_member(&mut hub_work, "dev-x", member_seq);
    assert!(!hub_work.member_seen_mut("dev-x").ever_valid);

    let backend: BackendHandle = x.backend.clone();
    let fresh = read_fresh(
        backend, &x.root, &hub, PROJECT, "dev-x", &hub_work, READ_LIMIT,
    );
    let Fresh::Valid {
        seq,
        state,
        new: true,
    } = &fresh
    else {
        panic!("{fresh:?}");
    };
    assert!(*seq > member_seq, "state after member.json");
    assert!(!state.left && !state.frozen && state.requests.is_empty());
    let seen = record_seen(&mut hub_work, "dev-x", &fresh, "p");
    assert!(!seen.left);
}

#[test]
fn project_member_state_fails_closed_on_a_broken_work_file() {
    let x = member();
    let (_, keys, _) = test_keys();
    std::fs::create_dir_all(x.store.dir()).unwrap();
    std::fs::write(x.store.dir().join(format!("{PROJECT}.work.json")), b"{").unwrap();
    let error = publish_own(&x.store, &place(&x), &keys, 5, false, |_| Ok(())).unwrap_err();
    assert!(error.contains("Arbeitszustand"), "{error}");
    assert!(!state_file(&x).exists(), "nothing published");
}
