//! Task tests of creating, joining, adding, removing, leaving, dissolving
//! and the hub's settings (plan C1, C3, M4). Hub and member are temporary
//! folders with their own project lists and the test keys; locations are
//! local paths. Setups and marks live in the real app data folder: every
//! test uses fresh project IDs and removes them again ([`Sweep`]).
use std::sync::Arc;
use std::time::Duration;

use super::*;
use crate::bisync::freeze_marks;
use crate::project::core::files::{FileKind, MemberFile, MemberStateFile};
use crate::project::core::signed::SignedFile;
use crate::project::core::work::WorkState;
use crate::project::os::share_keys::ContactKey;
use crate::project::os::signed_io::{self, test_keys, StaticKeys};
use crate::project::os::store::ProjectStore;
use crate::vfs::LocalBackend;

/// One device: its project context and its project folder (not created
/// yet).
pub(crate) struct Device {
    pub(crate) env: Env,
    pub(crate) folder: String,
    _dir: tempfile::TempDir,
}

/// Removes the setups and marks of the listed projects from the real app
/// data folder when the test ends, also after a failed assertion.
#[derive(Default)]
pub(crate) struct Sweep(pub(crate) Vec<String>);

impl Drop for Sweep {
    fn drop(&mut self) {
        for id in &self.0 {
            let _ = jobs::remove_all(id);
            let Ok(marks) = freeze_marks::all() else {
                continue;
            };
            for (lock_id, mark) in &marks {
                if mark
                    .info
                    .as_ref()
                    .is_some_and(|info| &info.project_id == id)
                {
                    let _ = freeze_marks::clear(lock_id, &mark.reason);
                }
            }
        }
    }
}

fn device(keys: StaticKeys, contact: ContactKey, label: &str) -> Device {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("projekt").to_string_lossy().into_owned();
    let store = ProjectStore::at(dir.path().join("projects"));
    Device {
        env: Env::new(store, Arc::new(keys), vec![contact], label),
        folder,
        _dir: dir,
    }
}

/// Hub `dev-hub` („PC“, contact `c-x` for the member) and member `dev-x`
/// („Laptop“, contact `c-hub` for the hub), and the stranger's keys.
pub(crate) fn devices() -> (Device, Device, StaticKeys) {
    let (hub, member, stranger) = test_keys();
    let hub_public = hub.public().to_owned();
    let member_public = member.public().to_owned();
    let to_member = ContactKey {
        contact_id: "c-x".into(),
        display_name: "Laptop".into(),
        device_id: "dev-x".into(),
        public_key: member_public,
    };
    let to_hub = ContactKey {
        contact_id: "c-hub".into(),
        display_name: "PC".into(),
        device_id: "dev-hub".into(),
        public_key: hub_public,
    };
    (
        device(hub, to_member, "PC"),
        device(member, to_hub, "Laptop"),
        stranger,
    )
}

/// The hub creates `Demo` (work folder `.`), the member joins, the hub adds
/// it.
pub(crate) fn connected(sweep: &mut Sweep) -> (Device, Device, ProjectRecord) {
    let (hub, member, _) = devices();
    let record = create(&hub.env, "Demo", &hub.folder, vec![".".into()]).unwrap();
    sweep.0.push(record.id.clone());
    join(&member.env, "c-hub", &hub.folder, &member.folder).unwrap();
    add_member(&hub.env, "Demo", "c-x", Some(&member.folder)).unwrap();
    (hub, member, record)
}

fn read(folder: &str, path: &str) -> SignedFile {
    let backend = LocalBackend::new(folder);
    shared_files::read_signed(&backend, path).unwrap().unwrap()
}

fn state_of(hub: &Device, member: &Device, project_id: &str) -> (i64, MemberStateFile) {
    let file = read(
        &member.folder,
        &shared_files::state_path(&member.folder, "dev-x"),
    );
    let state = signed_io::open(
        &*hub.env.keys,
        &file,
        project_id,
        FileKind::MemberState,
        "dev-x",
    )
    .unwrap();
    (file.seq, state)
}

fn seen_seq(hub: &Device, project_id: &str) -> i64 {
    let work = hub.env.store.work_file(project_id).unwrap();
    work.members
        .iter()
        .find(|seen| seen.device_id == "dev-x")
        .map(|seen| seen.seq)
        .unwrap_or(0)
}

#[test]
fn project_sync_task_create_publishes_signed_project_file() {
    let mut sweep = Sweep::default();
    let (hub, member, _) = devices();
    let record = create(
        &hub.env,
        "Demo",
        &hub.folder,
        vec!["src".into(), "docs".into()],
    )
    .unwrap();
    sweep.0.push(record.id.clone());
    assert!(record.is_hub());
    assert_eq!(record.hub_device_id, "dev-hub");
    assert_eq!(hub.env.find("Demo").unwrap().id, record.id);

    // The member checks `project.json` with the hub's key.
    let file = read(&hub.folder, &shared_files::shared_path(&hub.folder));
    let shared: ProjectShared = signed_io::open(
        &*member.env.keys,
        &file,
        &record.id,
        FileKind::Project,
        "dev-hub",
    )
    .unwrap();
    assert_eq!(
        shared.work_folders,
        vec!["src".to_string(), "docs".to_string()]
    );
    assert_eq!(shared.hub_label, "PC");
    assert!(!shared.dissolved);

    // A second project in the same folder is refused before anything is
    // written; nested work folders and relative folders are refused.
    assert!(create(&hub.env, "Other", &hub.folder, vec![".".into()]).is_err());
    assert_eq!(
        read(&hub.folder, &shared_files::shared_path(&hub.folder)).project_id,
        record.id
    );
    let nested = format!("{}-zwei", hub.folder);
    let error = create(&hub.env, "Zwei", &nested, vec![".".into(), "src".into()]).unwrap_err();
    assert!(error.contains("liegt in"), "{error}");
    assert!(create(&hub.env, "Drei", "relativ/pfad", Vec::new()).is_err());
}

#[test]
fn project_sync_task_join_writes_member_file_and_fresh_state() {
    let mut sweep = Sweep::default();
    let (hub, member, _) = devices();
    let record = create(&hub.env, "Demo", &hub.folder, vec![".".into()]).unwrap();
    sweep.0.push(record.id.clone());

    let report = join(&member.env, "c-hub", &hub.folder, &member.folder).unwrap();
    assert_eq!(report.record.role, Role::Member);
    assert_eq!(report.record.hub_device_id, "dev-hub");
    assert_eq!(report.record.hub_location(), Some(hub.folder.as_str()));
    assert!(report
        .hints
        .iter()
        .any(|hint| hint.contains("`add_member` mit diesem Gerät")));

    let file = read(&member.folder, &shared_files::member_path(&member.folder));
    let named: MemberFile =
        signed_io::open(&*hub.env.keys, &file, &record.id, FileKind::Member, "dev-x").unwrap();
    assert_eq!(named.label, "Laptop");
    let (state_seq, state) = state_of(&hub, &member, &record.id);
    assert!(state_seq > file.seq);
    assert!(!state.frozen && !state.left && state.requests.is_empty());

    // Joining the same project again is refused.
    assert!(join(&member.env, "c-hub", &hub.folder, &member.folder).is_err());
}

#[test]
fn project_sync_task_add_member_creates_member_and_setups() {
    let mut sweep = Sweep::default();
    let (hub, member, record) = connected(&mut sweep);
    let on_hub = hub.env.find("Demo").unwrap();
    assert_eq!(on_hub.members.len(), 1);
    assert_eq!(on_hub.members[0].device_id, "dev-x");
    assert_eq!(on_hub.members[0].location, member.folder);
    let shared = on_hub.shared.clone().unwrap();
    assert_eq!(shared.members[0].label, "Laptop");
    assert_eq!(shared.members[0].export, "");
    assert_eq!(shared.members[0].path, member.folder);
    let stored = jobs::stored(&record.id).unwrap();
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].id, jobs::managed_id(&record.id, ".", "dev-x"));
    assert!(seen_seq(&hub, &record.id) > 0);

    // The member takes the new definition over once.
    let own = member.env.find("Demo").unwrap();
    assert_eq!(adopt_shared(&member.env, &own).unwrap(), Adopted::Updated);
    let own = member.env.find("Demo").unwrap();
    assert_eq!(own.shared.as_ref().unwrap().members.len(), 1);
    assert_eq!(adopt_shared(&member.env, &own).unwrap(), Adopted::Unchanged);

    // Changes only on the hub.
    let error = set_cache_minutes(&member.env, "Demo", 30).unwrap_err();
    assert!(error.contains("Nur auf dem Hauptgerät PC"), "{error}");
    let error = add_member(&member.env, "Demo", "c-hub", None).unwrap_err();
    assert!(error.contains("Nur auf dem Hauptgerät PC"), "{error}");

    // `remove_member` takes the member, its setups and its state away.
    let removed = remove_member(&hub.env, "Demo", "Laptop").unwrap();
    assert!(removed.members.is_empty());
    assert!(removed.shared.as_ref().unwrap().members.is_empty());
    assert!(jobs::stored(&record.id).unwrap().is_empty());
    assert_eq!(seen_seq(&hub, &record.id), 0);
}

#[test]
fn project_sync_task_add_member_refuses_other_device_or_key() {
    let mut sweep = Sweep::default();
    let (hub, member, stranger) = devices();
    let record = create(&hub.env, "Demo", &hub.folder, vec![".".into()]).unwrap();
    sweep.0.push(record.id.clone());
    std::fs::create_dir_all(&member.folder).unwrap();
    let backend = LocalBackend::new(&member.folder);
    let path = shared_files::member_path(&member.folder);
    let named = MemberFile {
        label: "Laptop".into(),
        se_version: String::new(),
    };

    // Signed with another key in the name of `dev-x`.
    shared_files::publish(
        &backend,
        &path,
        &stranger,
        &record.id,
        FileKind::Member,
        "dev-hub",
        10,
        10,
        &named,
    )
    .unwrap();
    let error = add_member(&hub.env, "Demo", "c-x", Some(&member.folder)).unwrap_err();
    assert!(error.contains("Signatur"), "{error}");

    // Another device than the contact's.
    let other = StaticKeys::new("dev-y", iroh::SecretKey::from_bytes(&[9; 32]), Vec::new());
    shared_files::publish(
        &backend,
        &path,
        &other,
        &record.id,
        FileKind::Member,
        "dev-hub",
        11,
        11,
        &named,
    )
    .unwrap();
    let error = add_member(&hub.env, "Demo", "c-x", Some(&member.folder)).unwrap_err();
    assert!(error.contains("dev-y"), "{error}");

    assert!(hub.env.find("Demo").unwrap().members.is_empty());
    assert!(jobs::stored(&record.id).unwrap().is_empty());
}

#[test]
fn project_sync_task_unknown_contact_is_refused_as_room_device() {
    let mut sweep = Sweep::default();
    let (hub, member, _) = devices();
    let record = create(&hub.env, "Demo", &hub.folder, vec![".".into()]).unwrap();
    sweep.0.push(record.id.clone());

    let error = add_member(&hub.env, "Demo", "raum-geraet", Some(&member.folder)).unwrap_err();
    assert!(error.contains("nur Direktkontakte"), "{error}");
    let error = join(&member.env, "raum-geraet", &hub.folder, &member.folder).unwrap_err();
    assert!(error.contains("nur Direktkontakte"), "{error}");
    // A room location is no direct contact either.
    let error = join(
        &member.env,
        "c-hub",
        "share://room/r1/projekt",
        &member.folder,
    )
    .unwrap_err();
    assert!(error.contains("nur Direktkontakte"), "{error}");
    // A direct location through another contact is refused.
    let error = join(
        &member.env,
        "c-hub",
        "share://direct/c-other/projekt",
        &member.folder,
    )
    .unwrap_err();
    assert!(error.contains("c-other"), "{error}");

    assert!(member.env.store.load().unwrap().projects.is_empty());
    assert!(hub.env.find("Demo").unwrap().members.is_empty());
}

#[test]
fn project_sync_task_leave_and_rejoin_issue_greater_sequence_numbers() {
    let mut sweep = Sweep::default();
    let (hub, member, record) = connected(&mut sweep);
    let first = seen_seq(&hub, &record.id);
    let (joined_seq, _) = state_of(&hub, &member, &record.id);

    let report = leave(&member.env, "Demo").unwrap();
    assert!(!report.dissolved);
    assert!(report
        .hints
        .iter()
        .any(|hint| hint.contains("Freigaben entfernt der Nutzer selbst")));
    assert!(member.env.find("Demo").is_err());
    let (left_seq, left) = state_of(&hub, &member, &record.id);
    assert!(left.left);
    assert!(left_seq > joined_seq);

    // A fresh join replaces `left: true` with a greater sequence number;
    // the new `member.json` raises what the hub processed.
    std::thread::sleep(Duration::from_millis(20));
    join(&member.env, "c-hub", &hub.folder, &member.folder).unwrap();
    let (fresh_seq, fresh) = state_of(&hub, &member, &record.id);
    assert!(!fresh.left);
    assert!(fresh_seq > left_seq);
    add_member(&hub.env, "Demo", "c-x", Some(&member.folder)).unwrap();
    assert!(seen_seq(&hub, &record.id) > first);
    assert_eq!(jobs::stored(&record.id).unwrap().len(), 1);
}

#[test]
fn project_sync_task_dissolve_removes_setups_and_members_drop_their_part() {
    let mut sweep = Sweep::default();
    let (hub, member, record) = connected(&mut sweep);
    let stored = jobs::stored(&record.id).unwrap();
    assert_eq!(stored.len(), 1);
    // A hub mark under the pair goes with the project.
    let lock_id = jobs::lock_id(&stored[0]).unwrap();
    let on_hub = hub.env.find("Demo").unwrap();
    freeze_marks::set(
        &lock_id,
        HUB_REASON,
        &freeze::info(&on_hub, "PC", "Ziel", 1),
    )
    .unwrap();

    let report = leave(&hub.env, "Demo").unwrap();
    assert!(report.dissolved);
    assert_eq!(report.removed_setups, 1);
    assert!(jobs::stored(&record.id).unwrap().is_empty());
    assert!(freeze_marks::reasons(&lock_id).unwrap().is_empty());
    assert!(hub.env.find("Demo").is_err());
    let file = read(&hub.folder, &shared_files::shared_path(&hub.folder));
    let shared: ProjectShared = signed_io::open(
        &*member.env.keys,
        &file,
        &record.id,
        FileKind::Project,
        "dev-hub",
    )
    .unwrap();
    assert!(shared.dissolved);

    // The member reads it and removes its part; its folder stays.
    let own = member.env.find("Demo").unwrap();
    assert_eq!(adopt_shared(&member.env, &own).unwrap(), Adopted::Dissolved);
    assert!(member.env.find("Demo").is_err());
    assert!(std::path::Path::new(&member.folder).is_dir());
    assert!(std::path::Path::new(&shared_files::member_path(&member.folder)).is_file());
}

#[test]
fn project_sync_task_work_folders_refused_during_active_order() {
    let mut sweep = Sweep::default();
    let (hub, _member, _) = devices();
    let record = create(&hub.env, "Demo", &hub.folder, vec![".".into()]).unwrap();
    sweep.0.push(record.id.clone());
    hub.env
        .store
        .update_work(&record.id, |work| {
            work.state = WorkState::Active {
                seq: 1,
                goal: "Ziel".into(),
                reason: "Grund".into(),
                since_ms: 1,
            };
            Ok(())
        })
        .unwrap();

    let error = set_work_folders(&hub.env, "Demo", vec!["src".into()]).unwrap_err();
    assert!(error.contains("erst `project submit`"), "{error}");
    let error = set_rules(&hub.env, "Demo", vec!["*.log".into()]).unwrap_err();
    assert!(error.contains("erst `project submit`"), "{error}");
    let error = add_member(&hub.env, "Demo", "c-x", Some("/nicht/da")).unwrap_err();
    assert!(error.contains("erst `project submit`"), "{error}");
    // The cache lifetime may change; the work folders stay.
    let changed = set_cache_minutes(&hub.env, "Demo", 30).unwrap();
    assert_eq!(changed.shared.as_ref().unwrap().cache_minutes, 30);
    assert_eq!(changed.work_folders().to_vec(), vec![".".to_string()]);

    hub.env
        .store
        .update_work(&record.id, |work| {
            work.state = WorkState::Idle;
            Ok(())
        })
        .unwrap();
    let changed = set_work_folders(&hub.env, "Demo", vec!["src".into(), "docs".into()]).unwrap();
    assert_eq!(
        changed.work_folders().to_vec(),
        vec!["src".to_string(), "docs".to_string()]
    );
    let error = set_work_folders(&hub.env, "Demo", vec![".".into(), "src".into()]).unwrap_err();
    assert!(error.contains("liegt in"), "{error}");
    let changed = set_rules(&hub.env, "Demo", vec!["*.log".into()]).unwrap();
    assert_eq!(
        changed.shared.as_ref().unwrap().rules,
        vec!["*.log".to_string()]
    );
}
