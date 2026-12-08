//! The share host's gate of Project Sync (plan
//! `docs/plaene/2026-12-08-project-sync`, C4 „Schutz im Share-Host“,
//! „Nebenläufigkeit im Share-Host“, „Fassung des eigenen Dienstes“; B6-01,
//! B7-02, B7-03, N7-01).
//!
//! - Another device's write into a work folder of a project whose state on
//!   this device is `Active` or `Submitting` is refused with
//!   `io::ErrorKind::PermissionDenied` and a [`FrozenPair`]; a rename or a
//!   delete of a folder that contains a work folder as well
//!   ([`Change::Tree`]). Reads are never checked here.
//! - Before it reads the state, the gate takes the project's host lock
//!   (`<AD>/projects/<id>.host.lock`) shared; the returned
//!   [`HostWriteHold`] keeps it until the operation ends or its writer
//!   closes. `start` stores `Active` first and then probes the lock
//!   exclusively ([`try_quiet`], [`wait_quiet`]): once it is free, every
//!   write admitted before has ended and every later one sees `Active`
//!   (`host_quiet`).
//! - Folders are compared by their physical identity (volume and file ID),
//!   so letter case and links count the way the file system resolves them.
//! - Without a registered project the gate reads only the folder
//!   `<AD>/projects/`; the project list is kept while the names and change
//!   times of the `.conf` files stay the same. The state is read for every
//!   request, without the store's lock (the store replaces it atomically).
//! - The running service writes `<AD>/projects/host-gate.json` after every
//!   heartbeat ([`announce`]); a service of an older version does not,
//!   which [`stale_gate`] reports.
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::bisync::FrozenPair;
use crate::project::{
    normalize, relative_below, resolve_existing, within, Change, ProjectRecord, ProjectStore,
    WorkState,
};
use crate::share::fs_guard_hold::directory_key;

/// The service's note below `<AD>/projects/` (N7-01).
const GATE_FILE: &str = "host-gate.json";
/// The note still counts as fresh one tick plus this many seconds before
/// the service's heartbeat (N7-01).
const GATE_SLACK_SECS: i64 = 2;
/// Tick of the service while its cadence cannot be read (the default of
/// `daemon/os/shared/state.rs`).
const FALLBACK_TICK_SECS: u64 = 15;
/// How often `wait_quiet` probes the host lock (B7-02 (h)).
const QUIET_POLL: Duration = Duration::from_millis(100);
/// The goal a refusal names while the hub's submit runs (`Submitting`
/// carries no goal).
const SUBMITTING_GOAL: &str = "Abgabe läuft – Ergebnis abwarten";
/// The device name a refusal names when this device's Share identity
/// cannot be read.
const UNKNOWN_DEVICE: &str = "unbekannt";

/// Holder of the shared host locks of every project a checked write
/// touches; the locks are released when it drops. Opaque.
#[derive(Debug)]
pub struct HostWriteHold {
    _locks: Vec<File>,
}

/// The project list as last read, bound to the store's folder and to the
/// names and change times of its `.conf` files (B7-03 Nr. 6).
struct CachedList {
    dir: PathBuf,
    signature: Vec<(String, Option<SystemTime>)>,
    projects: Arc<Vec<ProjectRecord>>,
}

static LIST: Mutex<Option<CachedList>> = Mutex::new(None);

/// Content of `host-gate.json`.
#[derive(Serialize, Deserialize)]
struct GateNote {
    /// Version of the service that wrote the note.
    version: String,
    /// Seconds since the Unix epoch.
    at: i64,
}

/// Share host: another device's write request on the local `path` with
/// the effective path `effective` (links resolved), checked as a rename or
/// delete ([`Change::Tree`]: in a work folder or containing one).
/// `Ok(None)`: no project touched; `Ok(Some(hold))`: allowed, keep the
/// holder until the operation ends or the writer closes; `Err`: refused.
pub fn check_remote_write(
    path: &str,
    effective: Option<&Path>,
) -> io::Result<Option<HostWriteHold>> {
    check_remote_change(path, effective, Change::Tree)
}

/// [`check_remote_write`] for `change`: [`Change::Entry`] (create, write,
/// flush) refuses only inside a work folder, [`Change::Tree`] also for a
/// folder that contains one.
pub fn check_remote_change(
    path: &str,
    effective: Option<&Path>,
    change: Change,
) -> io::Result<Option<HostWriteHold>> {
    match hooked() {
        Some((store, _)) => check_remote_change_in(&store, path, effective, change),
        None => check_remote_change_in(default_store(), path, effective, change),
    }
}

/// [`check_remote_write`] against the projects of `store` (tests).
pub fn check_remote_write_in(
    store: &ProjectStore,
    path: &str,
    effective: Option<&Path>,
) -> io::Result<Option<HostWriteHold>> {
    check_remote_change_in(store, path, effective, Change::Tree)
}

/// [`check_remote_change`] against the projects of `store`.
pub fn check_remote_change_in(
    store: &ProjectStore,
    path: &str,
    effective: Option<&Path>,
    change: Change,
) -> io::Result<Option<HostWriteHold>> {
    let signature = store.signature();
    if signature.is_empty() {
        return Ok(None);
    }
    let projects = project_list(store, signature)?;
    let target = Target::new(path, effective, change);
    let mut locks = Vec::new();
    for project in projects.iter().filter(|project| target.touches(project)) {
        locks.push(admit(store, project)?);
    }
    Ok((!locks.is_empty()).then_some(HostWriteHold { _locks: locks }))
}

/// Writes the note `<AD>/projects/host-gate.json` (version and time in
/// seconds), replaced atomically; called after every heartbeat of the
/// service (N7-01).
pub fn announce() -> io::Result<()> {
    announce_to(&gate_path(), now_secs())
}

/// One exclusive attempt on the project's host lock, without waiting:
/// `true` when it is free, so the share host is quiet (`host_quiet`).
pub fn try_quiet(store: &ProjectStore, project_id: &str) -> Result<bool, String> {
    probe(&open_lock(store, project_id).map_err(lock_error)?)
}

/// [`try_quiet`] every 100 ms until it succeeds or `wait` has passed
/// (`start` waits 60 s, B7-02 (h)).
pub fn wait_quiet(store: &ProjectStore, project_id: &str, wait: Duration) -> Result<bool, String> {
    let lock = open_lock(store, project_id).map_err(lock_error)?;
    let started = Instant::now();
    loop {
        if probe(&lock)? {
            return Ok(true);
        }
        let waited = started.elapsed();
        if waited >= wait {
            return Ok(false);
        }
        std::thread::sleep(QUIET_POLL.min(wait - waited));
    }
}

/// N7-01: `true` when a service runs and `host-gate.json` is older than
/// its heartbeat minus one tick minus 2 s (a running older version without
/// the gate).
pub fn stale_gate() -> Result<bool, String> {
    if !crate::daemon::is_running() {
        return Ok(false);
    }
    let Some(age) = crate::daemon::last_heartbeat_age() else {
        return Ok(false);
    };
    let tick = crate::daemon::cadence_secs().unwrap_or(FALLBACK_TICK_SECS);
    stale_against(&gate_path(), now_secs().saturating_sub(age), tick)
}

/// Takes the project's host lock shared, then reads its state without the
/// store's lock (C4 „Sperrreihenfolge“): the lock for an admitted write,
/// the refusal for a frozen or unreadable state.
fn admit(store: &ProjectStore, project: &ProjectRecord) -> io::Result<File> {
    let lock = open_lock(store, &project.id)
        .and_then(|lock| lock.lock_shared().map(|()| lock))
        .map_err(|error| unreadable(project, &format!("Host-Sperre: {error}")))?;
    let work = store
        .work_file(&project.id)
        .map_err(|reason| unreadable(project, &reason))?;
    if work.state.is_frozen() {
        return Err(frozen(project, &work.state));
    }
    Ok(lock)
}

fn open_lock(store: &ProjectStore, project_id: &str) -> io::Result<File> {
    crate::support_dirs::open_private_lock(&store.host_lock_path(project_id))
}

/// One exclusive attempt on `lock`. A taken lock is released when the
/// caller drops the file, which both callers do at once.
fn probe(lock: &File) -> Result<bool, String> {
    match lock.try_lock() {
        Ok(()) => Ok(true),
        Err(std::fs::TryLockError::WouldBlock) => Ok(false),
        Err(std::fs::TryLockError::Error(error)) => Err(lock_error(error)),
    }
}

fn lock_error(error: io::Error) -> String {
    format!("Host-Sperre des Projekts: {error}")
}

/// The projects of `store`, read again only when `signature` changed.
fn project_list(
    store: &ProjectStore,
    signature: Vec<(String, Option<SystemTime>)>,
) -> io::Result<Arc<Vec<ProjectRecord>>> {
    let mut list = LIST.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(cached) = list
        .as_ref()
        .filter(|cached| cached.dir.as_path() == store.dir() && cached.signature == signature)
    {
        return Ok(cached.projects.clone());
    }
    // Without the list no write can be placed: refused, not let through.
    let load = store.load().map_err(|error| {
        io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("Projektliste nicht lesbar: {error}"),
        )
    })?;
    let projects = Arc::new(load.projects);
    *list = Some(CachedList {
        dir: store.dir().to_path_buf(),
        signature,
        projects: projects.clone(),
    });
    Ok(projects)
}

/// The refusal of a frozen project: „Eingefroren: Projekt …, Gerät …
/// arbeitet (Ziel …) – nach `submit` wieder möglich“.
fn frozen(project: &ProjectRecord, state: &WorkState) -> io::Error {
    let goal = match state {
        WorkState::Submitting { .. } => SUBMITTING_GOAL,
        other => other.goal().unwrap_or_default(),
    };
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        FrozenPair::new(project.name.as_str(), device_name(), goal),
    )
}

/// The refusal of a project whose state cannot be read (B7-03 Nr. 5).
fn unreadable(project: &ProjectRecord, reason: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        format!(
            "Projektzustand nicht lesbar (Projekt {}): {reason}",
            project.name
        ),
    )
}

/// This device's name as its Share identity carries it.
fn device_name() -> String {
    if let Some((_, device)) = hooked() {
        return device;
    }
    crate::share::ShareIdentity::load_or_create(String::new())
        .map(|identity| identity.device_name)
        .unwrap_or_else(|_| UNKNOWN_DEVICE.to_owned())
}

/// `<AD>/projects` (the app data folder is fixed for the life of the
/// process).
fn default_store() -> &'static ProjectStore {
    static STORE: OnceLock<ProjectStore> = OnceLock::new();
    STORE.get_or_init(ProjectStore::open_default)
}

fn gate_path() -> PathBuf {
    default_store().dir().join(GATE_FILE)
}

fn announce_to(path: &Path, at: i64) -> io::Result<()> {
    let note = GateNote {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        at,
    };
    let bytes = serde_json::to_vec(&note).map_err(io::Error::other)?;
    crate::support_dirs::write_private_atomic(path, &bytes)
}

/// N7-01 for a service whose last heartbeat was at `heartbeat` (seconds)
/// with a tick of `tick_secs`: the note at `gate` is missing or older than
/// one tick plus 2 s before that heartbeat.
fn stale_against(gate: &Path, heartbeat: i64, tick_secs: u64) -> Result<bool, String> {
    let text = match std::fs::read_to_string(gate) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(true),
        Err(error) => return Err(note_error(error)),
    };
    let note: GateNote = serde_json::from_str(&text).map_err(note_error)?;
    let slack = i64::try_from(tick_secs)
        .unwrap_or(i64::MAX)
        .saturating_add(GATE_SLACK_SECS);
    Ok(note.at < heartbeat.saturating_sub(slack))
}

fn note_error(error: impl std::fmt::Display) -> String {
    format!("Merkdatei {GATE_FILE}: {error}")
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX)
        })
}

/// The write target as the gate compares it with the work folders
/// (B7-03).
enum Target {
    /// The effective path, compared by the identity of folders.
    Resolved {
        path: PathBuf,
        /// Identities of the existing folders on `path`, itself included.
        folders: Vec<String>,
        /// Identity of `path` when it names an existing folder and the
        /// change is a tree (only then is „contains“ asked).
        own: Option<String>,
    },
    /// Nothing of the path resolves: its spelling, compared without letter
    /// case.
    Given {
        /// The normalized spelling; `None` when it climbs above its root.
        given: Option<String>,
        /// A tree change: „contains“ is asked as well.
        tree: bool,
    },
}

impl Target {
    fn new(path: &str, effective: Option<&Path>, change: Change) -> Self {
        let tree = change == Change::Tree;
        match effective {
            Some(effective) => Self::Resolved {
                path: effective.to_path_buf(),
                folders: effective.ancestors().filter_map(directory_key).collect(),
                own: tree.then(|| directory_key(effective)).flatten(),
            },
            None => Self::Given {
                given: normalize(path),
                tree,
            },
        }
    }

    /// Whether the write lies in a work folder of `project` or, for a tree,
    /// contains one (`.` is the whole project folder).
    fn touches(&self, project: &ProjectRecord) -> bool {
        let root = Path::new(&project.root);
        project
            .work_folders()
            .iter()
            .filter_map(|folder| normalize(folder))
            .any(|folder| {
                let folder = if folder.is_empty() {
                    root.to_path_buf()
                } else {
                    root.join(folder)
                };
                self.within(&folder) || self.contains(&folder)
            })
    }

    /// The write lies in `folder`: an ancestor of the effective path, the
    /// path itself included, is that folder.
    fn within(&self, folder: &Path) -> bool {
        match self {
            Self::Resolved { path, folders, .. } => match directory_key(folder) {
                Some(key) => folders.contains(&key),
                // A work folder that does not exist (yet) is compared by its
                // spelling with its existing part resolved.
                None => relative_below(&resolve_existing(folder), path).is_some(),
            },
            Self::Given { given, .. } => {
                spelled_within(given.as_deref(), spelling(folder).as_deref())
            }
        }
    }

    /// A tree change on the write's path contains `folder`: the path names
    /// one of the folder's ancestors, the folder itself included.
    fn contains(&self, folder: &Path) -> bool {
        match self {
            Self::Resolved { own: Some(own), .. } => folder
                .ancestors()
                .any(|ancestor| directory_key(ancestor).as_ref() == Some(own)),
            Self::Resolved { own: None, .. } => false,
            Self::Given { given, tree: true } => {
                spelled_within(spelling(folder).as_deref(), given.as_deref())
            }
            Self::Given { tree: false, .. } => false,
        }
    }
}

/// A local path in its comparable spelling (`/`, no empty parts).
fn spelling(path: &Path) -> Option<String> {
    normalize(&path.to_string_lossy())
}

/// `path` lies in `folder` by spelling, without letter case (Unicode
/// lowercase); `false` without a comparable spelling.
fn spelled_within(path: Option<&str>, folder: Option<&str>) -> bool {
    match (path, folder) {
        (Some(path), Some(folder)) => within(path, folder, true),
        _ => false,
    }
}

#[cfg(any(test, feature = "test-support"))]
thread_local! {
    /// The store and device name the gate uses on this thread (tests).
    static HOOK: std::cell::RefCell<Option<(ProjectStore, String)>> =
        const { std::cell::RefCell::new(None) };
}

/// Tests: the gate on this thread reads the projects of `store` and names
/// this device `device` until the returned guard drops (per thread, like
/// `bisync::pair_lock_hooks`).
#[cfg(any(test, feature = "test-support"))]
pub fn hook_thread(store: ProjectStore, device: &str) -> ThreadHook {
    let previous = HOOK.with(|hook| hook.replace(Some((store, device.to_owned()))));
    ThreadHook { previous }
}

/// Ends a [`hook_thread`] and restores the hook before it.
#[cfg(any(test, feature = "test-support"))]
pub struct ThreadHook {
    previous: Option<(ProjectStore, String)>,
}

#[cfg(any(test, feature = "test-support"))]
impl Drop for ThreadHook {
    fn drop(&mut self) {
        let previous = self.previous.take();
        HOOK.with(|hook| *hook.borrow_mut() = previous);
    }
}

#[cfg(any(test, feature = "test-support"))]
fn hooked() -> Option<(ProjectStore, String)> {
    HOOK.with(|hook| hook.borrow().clone())
}

#[cfg(not(any(test, feature = "test-support")))]
fn hooked() -> Option<(ProjectStore, String)> {
    None
}

#[cfg(test)]
#[path = "host_gate_tests.rs"]
mod tests;
