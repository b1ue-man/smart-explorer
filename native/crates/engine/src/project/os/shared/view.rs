//! The project view as a place (plan `docs/plaene/2026-12-08-project-sync`
//! C2, D „Engine-Vertrag“):
//!
//! - `open_view` and `view_at` open `project://<PROJECT>/<path>`;
//! - `view_for_local` opens the view for a local path inside a registered
//!   project folder. Only the CLI commands `se ls`, `se stat`, `se cat` and
//!   the MCP tools `list`, `stat`, `read` ask for it (C2 „Transparenz je
//!   Befehl“); every other command stays on the local folder, and without a
//!   registered project nothing changes;
//! - how this device reaches the other devices (C1 „Orte der anderen
//!   Mitglieder“): the devices of its project record by their location (on
//!   a member the hub), every other member through this device's own
//!   accepted direct contact with that device and the member's export and
//!   path from the shared definition
//!   (`share://direct/<contact>/<export>/<path>`); without a contact the
//!   member shows as „nicht verbunden: <Grund>“.
use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};

use super::backend::{DeviceSource, ProjectViewBackend, Reach};
use super::backend_read::{ViewListing, QUERY_LIMIT};
use super::cache::ReadCache;
use super::share_keys::{ContactKey, ShareKeys};
use super::signed_io::ProjectKeys;
use super::store::ProjectStore;
use crate::project::core::locator::{is_project_locator, parse, ProjectLocator, DEVICE_MARK};
use crate::project::core::types::{
    ProjectRecord, SharedMember, DEFAULT_CACHE_MINUTES, PROJECT_DIR,
};
use crate::vfs::{BackendHandle, Scheme};

/// Reason of a member this device has no accepted direct contact with.
pub const NO_CONTACT: &str = "nicht verbunden: kein angenommener Direktkontakt mit diesem Gerät";

/// An opened view: its backend, the path in it and, where the path lies in
/// this device's own folder, that local path (the mask guard checks it).
pub struct ProjectView {
    pub backend: BackendHandle,
    pub path: String,
    pub local_path: Option<String>,
}

/// Backend of the view of the project `project` (name, ID or ID prefix as
/// `ProjectStore::find` takes it) and its root path.
pub fn open_view(project: &str) -> Result<(BackendHandle, String), String> {
    let record = store().find(project)?;
    let view: BackendHandle = build(record);
    Ok((view, "/".to_string()))
}

/// The view for the locator `project://<PROJECT>[/@<DEVICE>]/<path>`.
pub fn view_at(locator: &str) -> Result<ProjectView, String> {
    let parsed = parse(locator)?;
    let record = store().find(&parsed.project)?;
    let view = build(record);
    let path = view_path(&parsed);
    let local_path = view.local_path_of(&path);
    Ok(ProjectView {
        backend: view,
        path,
        local_path,
    })
}

/// The transparent view of the local `path` when it lies in a registered
/// project folder (metadata and single-file reads only: CLI `se ls`,
/// `se stat`, `se cat`; MCP `list`, `stat`, `read`), else `None`. Paths in
/// `.se-project` and below a top folder whose name starts with `@` stay
/// local (the view names devices there, B-18).
pub fn view_for_local(path: &str) -> Option<ProjectView> {
    let (record, relative) = store().containing(Path::new(path))?;
    let first = relative.split('/').next().unwrap_or_default();
    if first.starts_with(DEVICE_MARK) || first == PROJECT_DIR {
        return None;
    }
    let view = build(record);
    Some(ProjectView {
        backend: view,
        path: format!("/{relative}"),
        local_path: Some(path.to_string()),
    })
}

/// The path of `locator` in the view: `/[@<DEVICE>/]<path>`.
pub fn view_path(locator: &ProjectLocator) -> String {
    let mut path = String::from("/");
    if let Some(device) = &locator.device {
        path.push(DEVICE_MARK);
        path.push_str(device);
        if !locator.path.is_empty() {
            path.push('/');
        }
    }
    path.push_str(&locator.path);
    path
}

/// The merged listing of `dir` with `devices`, `differs` and `unreachable`
/// when `backend` is an open project view (also behind a browsing cache);
/// `None` for every other backend. For the JSON of `se ls` and MCP `list`.
pub fn merged_listing(backend: &BackendHandle, dir: &str) -> Option<io::Result<ViewListing>> {
    if backend.scheme() != Scheme::Project {
        return None;
    }
    let address = Arc::as_ptr(backend) as *const ();
    let found = open_views()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .filter_map(Weak::upgrade)
        .find(|view| std::ptr::eq(Arc::as_ptr(view) as *const (), address));
    match found {
        Some(view) => Some(view.list_merged(dir)),
        None => backend
            .uncached_backend()
            .and_then(|inner| merged_listing(&inner, dir)),
    }
}

/// The other devices of `record` as this device reaches them (C1). `own_id`
/// is this device's Share identity; `contacts` its accepted direct
/// contacts; `keys_error` why they could not be read.
pub fn device_sources(
    record: &ProjectRecord,
    own_id: Option<&str>,
    contacts: &[ContactKey],
    keys_error: Option<&str>,
) -> Vec<DeviceSource> {
    let is_own = |id: &str| own_id == Some(id) || (record.is_hub() && id == record.hub_device_id);
    let mut sources: Vec<DeviceSource> = Vec::new();
    for member in &record.members {
        if is_own(&member.device_id) || known(&sources, &member.device_id) {
            continue;
        }
        let reach = if is_project_locator(&member.location) {
            Reach::Unconnected("nicht verbunden: der Ort ist selbst eine Projektsicht".into())
        } else {
            Reach::Locator(member.location.clone())
        };
        sources.push(DeviceSource {
            device_id: member.device_id.clone(),
            label: member.label.clone(),
            reach,
        });
    }
    let Some(shared) = &record.shared else {
        return sources;
    };
    if !is_own(&shared.hub_device_id) && !known(&sources, &shared.hub_device_id) {
        sources.push(DeviceSource {
            device_id: shared.hub_device_id.clone(),
            label: shared.hub_label.clone(),
            reach: Reach::Unconnected(
                "nicht verbunden: dieses Gerät kennt keinen Ort des Hauptgeräts".into(),
            ),
        });
    }
    for member in &shared.members {
        if is_own(&member.device_id) || known(&sources, &member.device_id) {
            continue;
        }
        let reach = match keys_error {
            Some(error) => Reach::Unconnected(format!("nicht verbunden: {error}")),
            None => match contacts
                .iter()
                .find(|contact| contact.device_id == member.device_id)
            {
                Some(contact) => Reach::Locator(member_location(contact, member)),
                None => Reach::Unconnected(NO_CONTACT.into()),
            },
        };
        sources.push(DeviceSource {
            device_id: member.device_id.clone(),
            label: member.label.clone(),
            reach,
        });
    }
    sources
}

fn known(sources: &[DeviceSource], device_id: &str) -> bool {
    sources.iter().any(|known| known.device_id == device_id)
}

/// `share://direct/<contact>/<export>/<path>`: the folder of `member` over
/// this device's direct contact with it.
pub fn member_location(contact: &ContactKey, member: &SharedMember) -> String {
    let mut location = format!(
        "share://direct/{}/{}",
        contact.contact_id,
        member.export.trim_matches('/')
    );
    let path = member.path.trim_matches('/');
    if !path.is_empty() {
        location.push('/');
        location.push_str(path);
    }
    location
}

fn cache_minutes(record: &ProjectRecord) -> u32 {
    record
        .shared
        .as_ref()
        .map(|shared| shared.cache_minutes)
        .unwrap_or(DEFAULT_CACHE_MINUTES)
}

fn store() -> ProjectStore {
    #[cfg(any(test, feature = "test-support"))]
    if let Some(views) = test_views::current() {
        return views.store.clone();
    }
    ProjectStore::open_default()
}

fn build(record: ProjectRecord) -> Arc<ProjectViewBackend> {
    #[cfg(any(test, feature = "test-support"))]
    if let Some(views) = test_views::current() {
        let cache = ReadCache::at(views.cache_dir.join(&record.id), cache_minutes(&record));
        let mut view =
            ProjectViewBackend::new(record, None, views.devices.clone(), cache, views.limit);
        if let Some(check) = views.check {
            view = view.with_write_check(check);
        }
        return register(view);
    }
    let (own_id, devices) = match ShareKeys::load() {
        Ok(keys) => {
            let own_id = keys.own_id().to_string();
            let devices = device_sources(&record, Some(&own_id), keys.contacts(), None);
            (Some(own_id), devices)
        }
        Err(error) => (
            None,
            device_sources(&record, None, &[], Some(error.as_str())),
        ),
    };
    let cache = ReadCache::for_project(&record.id, cache_minutes(&record));
    register(ProjectViewBackend::new(
        record,
        own_id,
        devices,
        cache,
        QUERY_LIMIT,
    ))
}

/// The views open in this process (for `merged_listing`).
fn open_views() -> &'static Mutex<Vec<Weak<ProjectViewBackend>>> {
    static VIEWS: OnceLock<Mutex<Vec<Weak<ProjectViewBackend>>>> = OnceLock::new();
    VIEWS.get_or_init(Default::default)
}

fn register(view: ProjectViewBackend) -> Arc<ProjectViewBackend> {
    let view = Arc::new(view);
    let mut views = open_views().lock().unwrap_or_else(PoisonError::into_inner);
    views.retain(|known| known.strong_count() > 0);
    views.push(Arc::downgrade(&view));
    view
}

/// Views of tests: a project list in a temporary folder and devices opened
/// directly (local folders), instead of `<AD>/projects` and Share.
#[cfg(any(test, feature = "test-support"))]
pub mod test_views {
    use std::cell::RefCell;
    use std::path::PathBuf;
    use std::rc::Rc;
    use std::time::Duration;

    use super::super::backend::{DeviceSource, WriteCheck};
    use super::super::store::ProjectStore;

    /// What every view opened on this thread uses while [`with`] runs.
    pub struct TestViews {
        pub store: ProjectStore,
        pub devices: Vec<DeviceSource>,
        /// Folder of the read caches (one subfolder per project).
        pub cache_dir: PathBuf,
        pub limit: Duration,
        /// Write rules instead of `work::write_check_in`.
        pub check: Option<WriteCheck>,
    }

    thread_local! {
        static CURRENT: RefCell<Option<Rc<TestViews>>> = const { RefCell::new(None) };
    }

    pub(in crate::project) fn current() -> Option<Rc<TestViews>> {
        CURRENT.with(|current| current.borrow().clone())
    }

    struct Restore(Option<Rc<TestViews>>);

    impl Drop for Restore {
        fn drop(&mut self) {
            let previous = self.0.take();
            CURRENT.with(|current| *current.borrow_mut() = previous);
        }
    }

    /// Runs `run` with `views` for every view opened on this thread.
    pub fn with<R>(views: TestViews, run: impl FnOnce() -> R) -> R {
        let previous = CURRENT.with(|current| current.replace(Some(Rc::new(views))));
        let _restore = Restore(previous);
        run()
    }
}

#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;
