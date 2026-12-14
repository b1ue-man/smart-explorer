//! The backend of the project view (plan `docs/plaene/2026-12-08-project-sync`
//! C2, T2, T5; user 2026-12-08: „Immer alle verbundenen Stände abfragt. aber
//! dann eben auch Gleisdateien nicht doppelbringt … wenn sie gleich sind“).
//!
//! - `/<path>` is the merged view: this device's project folder plus the
//!   folder of every other device of the project; `/@<DEVICE>/<path>` is one
//!   device's folder alone (`@this`, this device's ID or label = this
//!   device). A real top folder whose name starts with `@` is reached as
//!   `/@this/@name` (B-18). `.se-project` is always this device's own.
//! - Reading (`backend_read.rs`): one entry per name, remote-only files
//!   through the read cache, every device query with a time limit.
//! - Writing, removing and renaming act only in this device's own folder
//!   and only after the project's write rules allowed them (C4,
//!   `work::write_check_in`; an allowed write's hint is no error). Another
//!   device's folder is read-only here.
use std::io;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use super::cache::{ReadCache, ReadStream};
use crate::project::core::locator::{climbs, is_project_locator, DEVICE_MARK, THIS_DEVICE};
use crate::project::core::merge::THIS;
use crate::project::core::policy::{Change, WriteDecision};
use crate::project::core::types::{ProjectRecord, PROJECT_DIR};
use crate::vfs::{Backend, BackendHandle, DeleteDisposition, Scheme, VfsMeta, VfsResult};

/// A byte sink of the own folder.
type WriteStream = Box<dyn io::Write + Send>;

/// The write rules a view applies before every change in the own folder
/// (production: `work::write_check_in`).
pub type WriteCheck = fn(&ProjectRecord, &str, Change) -> Result<WriteDecision, String>;

/// How this device reaches another device's project folder.
#[derive(Clone)]
pub enum Reach {
    /// Opened on first use (`connect::resolve_endpoint_for`), usually
    /// `share://direct/<contact>/<export>/<path>`.
    Locator(String),
    /// Already open: the backend and the folder's path in it.
    Open(BackendHandle, String),
    /// Not reachable from this device; the text starts with „nicht
    /// verbunden:“ and names the reason (C1).
    Unconnected(String),
}

/// Another device of the project as the view sees it.
#[derive(Clone)]
pub struct DeviceSource {
    pub device_id: String,
    pub label: String,
    pub reach: Reach,
}

/// One other device of an open view.
pub(super) struct Device {
    pub(super) id: String,
    /// The name in `devices` and after `@` (label, or the ID when the label
    /// is empty, ambiguous, `this` or holds a `/`).
    pub(super) name: String,
    label: String,
    reach: Reach,
    opened: Mutex<Option<(BackendHandle, String)>>,
}

impl Device {
    /// The device's backend and its folder there, opened on first use.
    pub(super) fn open(&self) -> Result<(BackendHandle, String), String> {
        let locator = match &self.reach {
            Reach::Open(backend, root) => return Ok((backend.clone(), root.clone())),
            Reach::Unconnected(reason) => return Err(reason.clone()),
            Reach::Locator(locator) => locator,
        };
        if let Some(opened) = self
            .opened
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
        {
            return Ok(opened);
        }
        if is_project_locator(locator) {
            return Err("nicht verbunden: der Ort ist selbst eine Projektsicht".into());
        }
        let opened =
            crate::connect::resolve_endpoint_for(locator, crate::share::OperationOrigin::User)
                .map_err(|error| format!("nicht verbunden: {error}"))?;
        *self.opened.lock().unwrap_or_else(PoisonError::into_inner) = Some(opened.clone());
        Ok(opened)
    }

    /// The reason without any query, for a device this device cannot reach.
    pub(super) fn unconnected(&self) -> Option<&str> {
        match &self.reach {
            Reach::Unconnected(reason) => Some(reason),
            Reach::Locator(_) | Reach::Open(..) => None,
        }
    }
}

/// Where a view path points.
pub(super) enum Place {
    /// The merged view at this project path (`/`-separated, empty = root).
    Merged(String),
    /// This device's own folder only.
    Own(String),
    /// Another device's folder only (source index, ≥ 1).
    Other(usize, String),
}

/// The project view of one project on this device.
pub struct ProjectViewBackend {
    pub(super) record: ProjectRecord,
    /// This device's project folder.
    pub(super) own: BackendHandle,
    /// The other devices; source index `i` (≥ 1) is `devices[i - 1]`.
    pub(super) devices: Vec<Arc<Device>>,
    pub(super) cache: ReadCache,
    /// Longest wait for one device query.
    pub(super) limit: Duration,
    own_names: Vec<String>,
    check: WriteCheck,
}

impl ProjectViewBackend {
    /// The view of `record` (its own folder is `record.root`) over the other
    /// `devices`; remote files are read through `cache`, every device query
    /// waits at most `limit` (production `backend_read::QUERY_LIMIT`).
    /// `own_id` is this device's Share identity, when known.
    pub fn new(
        record: ProjectRecord,
        own_id: Option<String>,
        devices: Vec<DeviceSource>,
        cache: ReadCache,
        limit: Duration,
    ) -> Self {
        let mut own_names = vec![THIS_DEVICE.to_string()];
        if let Some(own_id) = own_id {
            if let Some(shared) = &record.shared {
                let label = shared.label_of(&own_id);
                if !label.trim().is_empty() {
                    own_names.push(label);
                }
            }
            own_names.push(own_id);
        }
        let names = device_names(&devices);
        let devices = devices
            .into_iter()
            .zip(names)
            .map(|(source, name)| {
                Arc::new(Device {
                    id: source.device_id,
                    name,
                    label: source.label,
                    reach: source.reach,
                    opened: Mutex::new(None),
                })
            })
            .collect();
        Self {
            own: Arc::new(crate::vfs::LocalBackend::new(&record.root)),
            record,
            devices,
            cache,
            limit,
            own_names,
            check: super::work::write_check_in,
        }
    }

    /// The same view with other write rules (tests).
    pub fn with_write_check(mut self, check: WriteCheck) -> Self {
        self.check = check;
        self
    }

    /// The project this view shows.
    pub fn record(&self) -> &ProjectRecord {
        &self.record
    }

    /// The path in this device's own folder for the view path `path`;
    /// `None` for another device's folder or a path that is no view path.
    pub fn local_path_of(&self, path: &str) -> Option<String> {
        match self.place(path).ok()? {
            Place::Merged(rel) | Place::Own(rel) => Some(self.own_path(&rel)),
            Place::Other(..) => None,
        }
    }

    pub(super) fn own_path(&self, rel: &str) -> String {
        join(&self.record.root, rel)
    }

    pub(super) fn device(&self, source: usize) -> &Arc<Device> {
        &self.devices[source - 1]
    }

    /// The name of source `source` in `devices` (`this` for this device).
    pub(super) fn name_of(&self, source: usize) -> String {
        if source == THIS {
            return THIS_DEVICE.to_string();
        }
        self.device(source).name.clone()
    }

    /// The source index of the device `name` (`@<name>`).
    fn source_of(&self, name: &str) -> Option<usize> {
        let same = |known: &str| known.eq_ignore_ascii_case(name);
        if self.own_names.iter().any(|known| same(known)) {
            return Some(THIS);
        }
        self.devices
            .iter()
            .position(|device| {
                same(&device.name)
                    || device.id == name
                    || (!device.label.is_empty() && same(&device.label))
            })
            .map(|index| index + 1)
    }

    pub(super) fn place(&self, path: &str) -> io::Result<Place> {
        let trimmed = path.trim_start_matches('/');
        let (first, rest) = trimmed.split_once('/').unwrap_or((trimmed, ""));
        if let Some(device) = first.strip_prefix(DEVICE_MARK) {
            let source = self.source_of(device).ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    format!(
                        "Projekt `{}` hat kein Gerät `{device}` (@this, ein Gerätename oder eine Geräte-ID)",
                        self.record.name
                    ),
                )
            })?;
            let rel = clean(rest)?;
            return Ok(if source == THIS {
                Place::Own(rel)
            } else {
                Place::Other(source, rel)
            });
        }
        let rel = clean(trimmed)?;
        if rel.split('/').next() == Some(PROJECT_DIR) {
            return Ok(Place::Own(rel));
        }
        Ok(Place::Merged(rel))
    }

    /// The path in the own folder that a change of `path` may touch, after
    /// the project's write rules allowed it.
    fn writable(&self, path: &str, change: Change) -> io::Result<String> {
        let rel = match self.place(path)? {
            Place::Merged(rel) | Place::Own(rel) => rel,
            Place::Other(source, _) => {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    format!(
                        "Die Fassung von Gerät `{}` ist über die Projektsicht nur lesbar; geändert wird nur im eigenen Ordner.",
                        self.name_of(source)
                    ),
                ))
            }
        };
        let own_target = self.own_path(&rel);
        // Second defense barrier for direct `project://` writes (plan R2-C),
        // strictly separate from classic WorkState rules in `work.rs`.
        let snapshot = super::protect::load_snapshot();
        if snapshot.is_enforcing() {
            let reach = match change {
                Change::Entry => crate::project::core::protect::AccessReach::Entry,
                Change::Tree => crate::project::core::protect::AccessReach::Tree,
            };
            super::protect::check_direct_access(
                &snapshot,
                std::path::Path::new(&own_target),
                reach,
                crate::project::core::types::ProjectProtection::GhostOnly,
                crate::project::core::protect::AccessKind::Write,
            )
            .map_err(|reason| io::Error::new(io::ErrorKind::PermissionDenied, reason))?;
        }
        let project = &self.record.name;
        let decision = (self.check)(&self.record, &rel, change)
            .map_err(|error| io::Error::other(format!("Projekt `{project}`: {error}")))?;
        if !decision.allowed {
            let text = decision.hint.unwrap_or_else(|| {
                format!("Projekt `{}`: Schreiben hier abgelehnt.", self.record.name)
            });
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, text));
        }
        Ok(own_target)
    }
}

/// The names of the devices: the label where it is usable after `@`, else
/// the device ID.
fn device_names(sources: &[DeviceSource]) -> Vec<String> {
    sources
        .iter()
        .map(|source| {
            let label = source.label.trim();
            let shared = sources
                .iter()
                .filter(|other| other.label.trim().eq_ignore_ascii_case(label))
                .count()
                > 1;
            let unusable = label.is_empty()
                || label.eq_ignore_ascii_case(THIS_DEVICE)
                || label.contains('/')
                || shared;
            if unusable {
                source.device_id.clone()
            } else {
                label.to_string()
            }
        })
        .collect()
}

/// A project path without empty and `.` parts; `..` is refused, also
/// between `\` (`locator::climbs`, R1-B-05). The parts stay split at `/`
/// only, so a `\` in a Linux file name stays literal.
fn clean(rel: &str) -> io::Result<String> {
    if climbs(rel) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "a project:// path never climbs above the project folder (`..`)",
        ));
    }
    let parts: Vec<&str> = rel
        .split('/')
        .filter(|part| !matches!(*part, "" | "."))
        .collect();
    Ok(parts.join("/"))
}

/// `base` joined with the `/`-separated `rel` (empty = `base`).
pub(super) fn join(base: &str, rel: &str) -> String {
    if rel.is_empty() {
        return base.to_string();
    }
    let base = base.trim_end_matches(['/', '\\']);
    format!("{base}/{rel}")
}

impl Backend for ProjectViewBackend {
    fn scheme(&self) -> Scheme {
        Scheme::Project
    }

    fn root_display(&self) -> String {
        format!(
            "{}://{}",
            crate::project::core::locator::PROJECT_SCHEME,
            self.record.name
        )
    }

    fn state_identity(&self) -> String {
        format!("project:{}", self.record.id)
    }

    fn list_dir(&self, path: &str) -> VfsResult<Vec<VfsMeta>> {
        let listing = self.list_merged(path)?;
        Ok(listing
            .entries
            .into_iter()
            .map(|entry| entry.meta)
            .collect())
    }

    fn stat(&self, path: &str) -> VfsResult<VfsMeta> {
        self.stat_view(path)
    }

    fn open_read(&self, path: &str) -> VfsResult<ReadStream> {
        self.read_view(path)
    }

    fn open_write(&self, path: &str) -> VfsResult<WriteStream> {
        self.own.open_write(&self.writable(path, Change::Entry)?)
    }

    fn open_write_new(&self, path: &str) -> VfsResult<WriteStream> {
        self.own
            .open_write_new(&self.writable(path, Change::Entry)?)
    }

    fn open_write_copy_stage(&self, path: &str) -> VfsResult<WriteStream> {
        self.own
            .open_write_copy_stage(&self.writable(path, Change::Entry)?)
    }

    fn open_write_copy_stage_sized(&self, path: &str, size: u64) -> VfsResult<WriteStream> {
        self.own
            .open_write_copy_stage_sized(&self.writable(path, Change::Entry)?, size)
    }

    fn open_write_copy_stage_unsynced(&self, path: &str, size: u64) -> VfsResult<WriteStream> {
        self.own
            .open_write_copy_stage_unsynced(&self.writable(path, Change::Entry)?, size)
    }

    fn promote_copy_stage(&self, staged: &str, destination: &str) -> VfsResult<()> {
        self.own.promote_copy_stage(
            &self.writable(staged, Change::Entry)?,
            &self.writable(destination, Change::Entry)?,
        )
    }

    fn promote_staged(&self, staged: &str, destination: &str) -> VfsResult<()> {
        self.own.promote_staged(
            &self.writable(staged, Change::Entry)?,
            &self.writable(destination, Change::Entry)?,
        )
    }

    fn promote_staged_no_replace(&self, staged: &str, destination: &str) -> VfsResult<()> {
        self.own.promote_staged_no_replace(
            &self.writable(staged, Change::Entry)?,
            &self.writable(destination, Change::Entry)?,
        )
    }

    fn discard_copy_stage(&self, stage: &str) -> VfsResult<()> {
        self.own
            .discard_copy_stage(&self.writable(stage, Change::Entry)?)
    }

    fn rename(&self, src: &str, dst: &str) -> VfsResult<()> {
        self.own.rename(
            &self.writable(src, Change::Tree)?,
            &self.writable(dst, Change::Tree)?,
        )
    }

    fn rename_no_replace(&self, src: &str, dst: &str) -> VfsResult<()> {
        self.own.rename_no_replace(
            &self.writable(src, Change::Tree)?,
            &self.writable(dst, Change::Tree)?,
        )
    }

    fn remove_file(&self, path: &str) -> VfsResult<()> {
        self.own.remove_file(&self.writable(path, Change::Entry)?)
    }

    fn remove_dir(&self, path: &str) -> VfsResult<()> {
        self.own.remove_dir(&self.writable(path, Change::Tree)?)
    }

    fn mkdir_all(&self, path: &str) -> VfsResult<()> {
        self.own.mkdir_all(&self.writable(path, Change::Entry)?)
    }

    fn create_dir(&self, path: &str) -> VfsResult<()> {
        self.own.create_dir(&self.writable(path, Change::Entry)?)
    }

    fn create_dir_new(&self, path: &str) -> VfsResult<()> {
        self.own
            .create_dir_new(&self.writable(path, Change::Entry)?)
    }

    fn delete_disposition(&self) -> DeleteDisposition {
        self.own.delete_disposition()
    }

    fn rename_overwrites(&self) -> bool {
        self.own.rename_overwrites()
    }

    /// Other devices answer over Share; a few walks at once.
    fn parallelism(&self) -> usize {
        4
    }
}

#[cfg(test)]
#[path = "backend_tests.rs"]
mod tests;
