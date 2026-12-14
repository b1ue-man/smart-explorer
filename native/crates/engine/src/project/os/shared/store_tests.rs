use super::*;
#[cfg(unix)]
use crate::project::core::policy::{decide, WriteFacts};
use crate::project::core::policy::{path_facts, Change};
use crate::project::core::types::{Member, Role};
use crate::project::core::work::WorkState;

fn record(id: &str, name: &str, root: &Path) -> ProjectRecord {
    ProjectRecord {
        id: id.into(),
        name: name.into(),
        root: root.to_string_lossy().into_owned(),
        role: Role::Hub,
        hub_device_id: "dev-hub".into(),
        members: vec![Member {
            device_id: "dev-b".into(),
            label: "Laptop".into(),
            location: "share://direct/c1/proj".into(),
        }],
        shared: None,
        protection: Default::default(),
    }
}

#[test]
fn project_store_keeps_records_and_work_files_and_finds_folders() {
    let dir = tempfile::tempdir().unwrap();
    let store = ProjectStore::at(dir.path().join("projects"));
    let folder = dir.path().join("work").join("demo");
    std::fs::create_dir_all(&folder).unwrap();
    let id = "0123456789abcdef0123456789abcdef";
    store.save(&record(id, "Demo", &folder)).unwrap();
    // A second project with the same name or folder is refused.
    let other = "fedcba9876543210fedcba9876543210";
    assert!(store
        .save(&record(other, "demo", &dir.path().join("x")))
        .is_err());
    assert!(store.save(&record(other, "Other", &folder)).is_err());

    assert_eq!(store.find("DEMO").unwrap().id, id);
    assert_eq!(store.find("0123").unwrap().name, "Demo");
    assert!(store.find("missing").is_err());
    assert_eq!(store.signature().len(), 1);

    let (found, relative) = store.containing(&folder.join("src").join("a.rs")).unwrap();
    assert_eq!(found.id, id);
    assert_eq!(relative, "src/a.rs");
    assert_eq!(store.containing(&folder).unwrap().1, "");
    assert!(store
        .containing(&dir.path().join("work").join("demo2"))
        .is_none());

    assert_eq!(store.work_file(id).unwrap(), WorkFile::default());
    let seq = store
        .update_work(id, |work| {
            work.state = WorkState::Active {
                seq: work.next_seq(7),
                goal: "goal".into(),
                reason: "reason".into(),
                since_ms: 7,
            };
            Ok(work.last_seq)
        })
        .unwrap();
    assert_eq!(seq, 7);
    assert!(store.work_file(id).unwrap().state.is_active());
    // A failing change writes nothing.
    assert!(store
        .update_work(id, |work| {
            work.state = WorkState::Idle;
            Err::<(), _>("nein".into())
        })
        .is_err());
    assert!(store.work_file(id).unwrap().state.is_active());

    store.remove(id).unwrap();
    assert!(store.load().unwrap().projects.is_empty());
    assert_eq!(store.work_file(id).unwrap(), WorkFile::default());
}

#[test]
fn project_sequence_numbers_grow_after_the_device_part_is_lost() {
    let dir = tempfile::tempdir().unwrap();
    let store = ProjectStore::at(dir.path().join("projects"));
    let id = "0123456789abcdef0123456789abcdef";
    let issued = store
        .update_work(id, |work| Ok((work.next_seq(1_000), work.next_seq(1_000))))
        .unwrap();
    assert_eq!(issued, (1_000, 1_001), "max(now, last + 1)");
    std::fs::remove_dir_all(store.dir()).unwrap();
    // A later clock gives a greater number without the lost file.
    let again = store
        .update_work(id, |work| Ok(work.next_seq(2_000)))
        .unwrap();
    assert!(again > issued.1);
}

#[test]
fn project_store_lock_reports_busy_after_its_wait() {
    let dir = tempfile::tempdir().unwrap();
    let store = ProjectStore::at(dir.path().join("projects"));
    let _held = store.lock().unwrap();
    let other = store.clone();
    let waited = std::thread::spawn(move || {
        other
            .lock_within(Some(Duration::from_millis(100)))
            .map(|_| ())
    })
    .join()
    .unwrap();
    assert_eq!(
        waited.unwrap_err(),
        "Projektzustand gerade belegt – erneut versuchen."
    );
}

#[cfg(unix)]
#[test]
fn project_write_through_a_link_out_of_the_work_folder_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let store = ProjectStore::at(dir.path().join("projects"));
    let folder = dir.path().join("demo");
    std::fs::create_dir_all(folder.join("src")).unwrap();
    std::fs::create_dir_all(folder.join("docs")).unwrap();
    std::os::unix::fs::symlink(folder.join("docs"), folder.join("src").join("out")).unwrap();
    let id = "0123456789abcdef0123456789abcdef";
    store.save(&record(id, "Demo", &folder)).unwrap();

    let (_, relative) = store
        .containing(&folder.join("src").join("out").join("x.md"))
        .unwrap();
    assert_eq!(relative, "docs/x.md", "compared where the link leads");
    let facts = path_facts(&relative, &["src".to_string()], Change::Entry, false);
    let state = WorkState::Active {
        seq: 1,
        goal: "g".into(),
        reason: "r".into(),
        since_ms: 1,
    };
    let write = WriteFacts {
        is_hub: true,
        host_quiet: true,
        ..WriteFacts::default()
    };
    assert!(!decide("Demo", &facts, &state, &write).allowed);
}

#[test]
fn project_paths_compare_without_letter_case_under_the_windows_rule() {
    let facts = path_facts("SRC\\main.rs", &["src".to_string()], Change::Entry, true);
    assert_eq!(facts.work_folder.as_deref(), Some("src"));
    let facts = path_facts("SRC\\main.rs", &["src".to_string()], Change::Entry, false);
    assert_eq!(facts.work_folder, None, "Linux rule keeps letter case");
}
