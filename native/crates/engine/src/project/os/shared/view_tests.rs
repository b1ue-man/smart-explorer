//! How a device reaches the other devices of a project, and the view as a
//! place (plan `docs/plaene/2026-12-08-project-sync` M3). Local folders stand
//! in for the devices; the project list lies in a temporary folder.
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use super::super::backend::{DeviceSource, ProjectViewBackend, Reach};
use super::super::cache::ReadCache;
use super::super::share_keys::ContactKey;
use super::super::store::ProjectStore;
use super::test_views::{self, TestViews};
use super::*;
use crate::project::core::types::{Member, ProjectRecord, ProjectShared, Role, SharedMember};
use crate::vfs::{Backend, BackendHandle, LocalBackend};

const PROJECT: &str = "0123456789abcdef0123456789abc301";

fn folder_source(id: &str, label: &str, folder: &Path) -> DeviceSource {
    let root = folder.to_string_lossy().into_owned();
    DeviceSource {
        device_id: id.into(),
        label: label.into(),
        reach: Reach::Open(Arc::new(LocalBackend::new(&root)), root),
    }
}

fn write(path: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
    let file = std::fs::File::options().write(true).open(path).unwrap();
    file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(5_000))
        .unwrap();
}

fn shared_member(id: &str, label: &str, export: &str, path: &str) -> SharedMember {
    SharedMember {
        device_id: id.into(),
        label: label.into(),
        export: export.into(),
        path: path.into(),
    }
}

/// This device as a member: it reaches the hub through its record, the
/// member `z-id` through its contact `c-z`, and has no contact with `y-id`.
fn member_record(root: &Path) -> ProjectRecord {
    let (id, name) = (PROJECT.to_string(), "demo".to_string());
    let mut shared = ProjectShared::new(id, name, "hub-id".into(), "Hub".into());
    shared.members = vec![
        shared_member("own-id", "Ich", "Projekte", "demo"),
        shared_member("y-id", "Laptop Y", "Arbeit", "/p/demo/"),
        shared_member("z-id", "Z", "Z-Export", ""),
    ];
    ProjectRecord {
        id: PROJECT.into(),
        name: "demo".into(),
        root: root.to_string_lossy().into_owned(),
        role: Role::Member,
        hub_device_id: "hub-id".into(),
        members: vec![Member {
            device_id: "hub-id".into(),
            label: "Hub".into(),
            location: "share://direct/c-hub/Projekte/demo".into(),
        }],
        shared: Some(shared),
        protection: Default::default(),
    }
}

fn locator_of(source: &DeviceSource) -> Option<&str> {
    match &source.reach {
        Reach::Locator(locator) => Some(locator),
        Reach::Open(..) | Reach::Unconnected(_) => None,
    }
}

fn reason_of(source: &DeviceSource) -> Option<&str> {
    match &source.reach {
        Reach::Unconnected(reason) => Some(reason),
        Reach::Open(..) | Reach::Locator(_) => None,
    }
}

#[test]
fn project_sync_task_view_shows_a_member_without_contact_as_unconnected() {
    let dir = tempfile::tempdir().unwrap();
    let (own, hub) = (dir.path().join("own"), dir.path().join("hub"));
    write(&own.join("mine.txt"), b"mine");
    write(&hub.join("from_hub.txt"), b"hub");
    let record = member_record(&own);
    let contacts = [ContactKey {
        contact_id: "c-z".into(),
        display_name: "Z".into(),
        device_id: "z-id".into(),
        public_key: "key".into(),
    }];
    let sources = device_sources(&record, Some("own-id"), &contacts, None);
    let ids: Vec<&str> = sources
        .iter()
        .map(|source| source.device_id.as_str())
        .collect();
    assert_eq!(ids, ["hub-id", "y-id", "z-id"], "this device is no source");
    assert_eq!(
        locator_of(&sources[0]),
        Some("share://direct/c-hub/Projekte/demo")
    );
    assert_eq!(reason_of(&sources[1]), Some(NO_CONTACT));
    assert_eq!(locator_of(&sources[2]), Some("share://direct/c-z/Z-Export"));
    // Without readable Share keys every other member names the reason.
    let unread = device_sources(&record, Some("own-id"), &[], Some("Identität fehlt"));
    assert_eq!(
        reason_of(&unread[2]),
        Some("nicht verbunden: Identität fehlt")
    );
    // In the view: the hub (a local folder here) is listed, Y is named as
    // not connected; Z is left out so no Share connection is opened.
    let mut sources = sources;
    sources.truncate(2);
    sources[0] = folder_source("hub-id", "Hub", &hub);
    let cache = ReadCache::at(dir.path().join("cache"), 15);
    let view = ProjectViewBackend::new(
        record,
        Some("own-id".into()),
        sources,
        cache,
        Duration::from_secs(3),
    );
    let listing = view.list_merged("/").unwrap();
    assert!(listing.entry("from_hub.txt").is_some());
    assert!(listing.entry("mine.txt").is_some());
    assert_eq!(listing.unreachable.len(), 1);
    assert_eq!(listing.unreachable[0].device, "Laptop Y");
    assert!(listing.unreachable[0].reason.starts_with("nicht verbunden"));
    // `@Ich` and `@own-id` name this device.
    assert!(view.stat("/@Ich/mine.txt").is_ok());
    assert!(view.stat("/@own-id/mine.txt").is_ok());
}

#[test]
fn project_sync_task_view_opens_only_inside_registered_project_folders() {
    let dir = tempfile::tempdir().unwrap();
    let (own, laptop) = (dir.path().join("own"), dir.path().join("laptop"));
    write(&own.join("src").join("main.rs"), b"fn main() {}");
    write(&laptop.join("src").join("remote.rs"), b"// remote");
    let outside = dir.path().join("elsewhere");
    std::fs::create_dir_all(&outside).unwrap();
    let store = ProjectStore::at(dir.path().join("projects"));
    let mut record = member_record(&own);
    record.role = Role::Hub;
    record.members.clear();
    store.save(&record).unwrap();
    let views = TestViews {
        store,
        devices: vec![folder_source("laptop-id", "Laptop", &laptop)],
        cache_dir: dir.path().join("cache"),
        limit: Duration::from_secs(3),
        check: None,
    };
    test_views::with(views, || {
        let src = own.join("src").to_string_lossy().into_owned();
        let view = view_for_local(&src).unwrap();
        assert_eq!(view.path, "/src");
        assert_eq!(view.local_path.as_deref(), Some(src.as_str()));
        let names: Vec<String> = view
            .backend
            .list_dir(&view.path)
            .unwrap()
            .into_iter()
            .map(|meta| meta.name)
            .collect();
        assert_eq!(names, ["main.rs", "remote.rs"]);
        // Outside every project and in `.se-project` the path stays local.
        assert!(view_for_local(&outside.to_string_lossy()).is_none());
        let data = own.join(".se-project").join("state");
        assert!(view_for_local(&data.to_string_lossy()).is_none());
        // `project://` by name in any letter case; `@<device>` has no local path.
        let at = view_at("project://DEMO/src/main.rs").unwrap();
        let local = at.local_path.unwrap();
        assert_eq!(Path::new(&local), own.join("src").join("main.rs"));
        let other = view_at("project://demo/@Laptop/src").unwrap();
        assert_eq!(other.path, "/@Laptop/src");
        assert!(other.local_path.is_none());
        assert!(view_at("project://unknown/x").is_err());
        let (backend, root) = open_view("demo").unwrap();
        assert_eq!(root, "/");
        let listing = merged_listing(&backend, "/src").unwrap().unwrap();
        assert_eq!(listing.entry("remote.rs").unwrap().devices, ["Laptop"]);
        let plain: BackendHandle = Arc::new(LocalBackend::new("/"));
        assert!(merged_listing(&plain, "/").is_none());
    });
}
