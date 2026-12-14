//! Test fixture shared by the Project Sync tests of this module: a hub and a member on one machine, each with its
//! own project store and keys, the hub's managed setups applied (`jobs::apply`).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use super::env::Env;
use super::jobs;
use super::signed_io::test_keys;
use super::start::StartWaits;
use super::store::{new_project_id, ProjectStore};
use crate::project::core::types::{Member, ProjectRecord, ProjectShared, Role, SharedMember};

pub(crate) struct Pair {
    pub hub: Env,
    pub member: Env,
    pub hub_record: ProjectRecord,
    pub member_record: ProjectRecord,
    pub hub_root: PathBuf,
    pub member_root: PathBuf,
}

pub(crate) fn waits() -> StartWaits {
    StartWaits {
        host: Duration::from_millis(200),
        pairs: Duration::from_millis(300),
        answer: Duration::from_millis(200),
    }
}

pub(crate) fn pair(dir: &Path) -> Pair {
    pair_with(dir, &["src"])
}

/// A hub and a member with the work folders `folders`.
pub(crate) fn pair_with(dir: &Path, folders: &[&str]) -> Pair {
    let (hub_keys, member_keys, _) = test_keys();
    let hub_root = dir.join("hub");
    let member_root = dir.join("member");
    for root in [&hub_root, &member_root] {
        for folder in folders {
            std::fs::create_dir_all(root.join(folder)).unwrap();
        }
    }
    let id = new_project_id().unwrap();
    let mut shared = ProjectShared::new(id.clone(), "Demo".into(), "dev-hub".into(), "PC".into());
    shared.work_folders = folders.iter().map(|folder| folder.to_string()).collect();
    shared.members = vec![SharedMember {
        device_id: "dev-x".into(),
        label: "Laptop".into(),
        export: String::new(),
        path: member_root.to_string_lossy().into_owned(),
    }];
    let record = |role: Role, root: &Path, other: Member| ProjectRecord {
        id: id.clone(),
        name: "Demo".into(),
        root: root.to_string_lossy().into_owned(),
        role,
        hub_device_id: "dev-hub".into(),
        members: vec![other],
        shared: Some(shared.clone()),
        protection: Default::default(),
    };
    let hub_record = record(
        Role::Hub,
        &hub_root,
        Member {
            device_id: "dev-x".into(),
            label: "Laptop".into(),
            location: member_root.to_string_lossy().into_owned(),
        },
    );
    let member_record = record(
        Role::Member,
        &member_root,
        Member {
            device_id: "dev-hub".into(),
            label: "PC".into(),
            location: hub_root.to_string_lossy().into_owned(),
        },
    );
    let hub = Env::new(
        ProjectStore::at(dir.join("hub-projects")),
        Arc::new(hub_keys),
        Vec::new(),
        "PC",
    );
    let member = Env::new(
        ProjectStore::at(dir.join("member-projects")),
        Arc::new(member_keys),
        Vec::new(),
        "Laptop",
    );
    hub.store.save(&hub_record).unwrap();
    member.store.save(&member_record).unwrap();
    jobs::apply(&hub_record).unwrap();
    Pair {
        hub,
        member,
        hub_record,
        member_record,
        hub_root,
        member_root,
    }
}

pub(crate) fn cleanup(pair: &Pair) {
    let work = pair
        .hub
        .store
        .work_file(&pair.hub_record.id)
        .unwrap_or_default();
    let _ = super::freeze::clear_hub_marks(&work);
    let setups = jobs::wanted(&pair.hub_record, &[]).unwrap_or_default();
    let _ = super::freeze::align_member_marks(&setups, &work.lock_ids, "dev-x", None);
    let _ = jobs::remove_all(&pair.hub_record.id);
}
