//! The projects of this device on disk (plan C1, C4): one
//! `<AD>/projects/<id>.conf` (JSON `ProjectRecord`) and one
//! `<AD>/projects/<id>.work.json` (`WorkFile`) per project, private and
//! replaced atomically. Changes run under a process mutex and a file lock
//! (`projects.lock`), so the MCP server, the hook, the service, the desktop
//! and the CLI of one device see one state. Readers that must not wait on
//! a writer (the share host, C4 „Sperrreihenfolge“) read without the lock;
//! every file is replaced atomically.
//!
//! Loading is tolerant: an entry that cannot be read is reported as broken
//! and never hides the others.
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::project::core::policy;
use crate::project::core::types::{is_project_id, ProjectRecord};
use crate::project::core::work::WorkFile;
use crate::project::os::platform;

/// Folder of the project list below the app data folder.
pub const PROJECTS_DIR: &str = "projects";
const LOCK_FILE: &str = "projects.lock";
const RECORD_SUFFIX: &str = ".conf";
const WORK_SUFFIX: &str = ".work.json";
const HOST_LOCK_SUFFIX: &str = ".host.lock";
/// Read limit of one entry.
const MAX_ENTRY_BYTES: u64 = 4 * 1024 * 1024;

static WRITE_LOCK: Mutex<()> = Mutex::new(());

/// The project list in one folder.
#[derive(Clone, Debug)]
pub struct ProjectStore {
    dir: PathBuf,
}

/// What `load` found: the projects (by name) and the entries that could not
/// be read, as (file name, reason).
#[derive(Debug, Default)]
pub struct ProjectLoad {
    pub projects: Vec<ProjectRecord>,
    pub broken: Vec<(String, String)>,
}

/// Holds the list's write lock.
pub struct StoreGuard {
    _file: std::fs::File,
    _process: MutexGuard<'static, ()>,
}

impl ProjectStore {
    /// `<AD>/projects`.
    pub fn open_default() -> Self {
        Self::at(crate::support_dirs::app_data_dir().join(PROJECTS_DIR))
    }

    pub fn at(dir: PathBuf) -> Self {
        Self { dir }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Names and change times of the `.conf` files (B7-03 Nr. 6: what a
    /// cached project list is bound to); empty without a folder.
    pub fn signature(&self) -> Vec<(String, Option<std::time::SystemTime>)> {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut found: Vec<_> = entries
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                name.ends_with(RECORD_SUFFIX).then(|| {
                    let modified = entry.metadata().and_then(|meta| meta.modified()).ok();
                    (name, modified)
                })
            })
            .collect();
        found.sort();
        found
    }

    pub fn load(&self) -> io::Result<ProjectLoad> {
        let mut load = ProjectLoad::default();
        let entries = match std::fs::read_dir(&self.dir) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(load),
            Err(error) => return Err(error),
        };
        for entry in entries {
            let entry = entry?;
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            let Some(id) = name.strip_suffix(RECORD_SUFFIX) else {
                continue;
            };
            if !is_project_id(id) {
                continue;
            }
            match self.read_record(id) {
                Ok(record) => load.projects.push(record),
                Err(error) => load.broken.push((name.to_string(), error)),
            }
        }
        load.projects
            .sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        Ok(load)
    }

    /// The project named `name` (without letter case) or with this ID or an
    /// ID prefix of at least 4 digits that is unique.
    pub fn find(&self, name: &str) -> Result<ProjectRecord, String> {
        let load = self.load().map_err(read_error)?;
        if let Some(record) = load.projects.iter().find(|p| p.id == name) {
            return Ok(record.clone());
        }
        let lower = name.to_lowercase();
        let by_name: Vec<&ProjectRecord> = load
            .projects
            .iter()
            .filter(|p| p.name.to_lowercase() == lower)
            .collect();
        if let [record] = by_name.as_slice() {
            return Ok((*record).clone());
        }
        if by_name.len() > 1 {
            return Err(format!(
                "Mehr als ein Projekt heißt `{name}` – die ID angeben."
            ));
        }
        let by_prefix: Vec<&ProjectRecord> = load
            .projects
            .iter()
            .filter(|p| lower.len() >= 4 && p.id.starts_with(&lower))
            .collect();
        match by_prefix.as_slice() {
            [record] => Ok((*record).clone()),
            // An unreadable entry may be the project asked for (R13-N-03).
            [] => Err(load.broken.iter().fold(
                format!(
                    "Kein Projekt `{name}` auf diesem Gerät – `project list` zeigt die Projekte."
                ),
                |text, (file, reason)| format!("{text} {}", unreadable_entry(file, reason)),
            )),
            _ => Err(format!(
                "Der ID-Anfang `{name}` passt zu mehr als einem Projekt."
            )),
        }
    }

    /// Every project whose folder contains the local `path`, with the path
    /// relative to that folder (`/`; empty for the folder itself), the
    /// innermost first (nested projects, B7-03 Nr. 4).
    pub fn containing_all(&self, path: &Path) -> Vec<(ProjectRecord, String)> {
        let Ok(load) = self.load() else {
            return Vec::new();
        };
        let path = resolve_existing(path);
        let mut found: Vec<(ProjectRecord, String)> = load
            .projects
            .into_iter()
            .filter_map(|record| {
                let root = resolve_existing(Path::new(&record.root));
                let relative = relative_below(&root, &path)?;
                Some((record, relative))
            })
            .collect();
        found.sort_by_key(|(record, _)| std::cmp::Reverse(record.root.len()));
        found
    }

    /// The innermost project whose folder contains the local `path`.
    pub fn containing(&self, path: &Path) -> Option<(ProjectRecord, String)> {
        self.containing_all(path).into_iter().next()
    }

    pub fn read_record(&self, id: &str) -> Result<ProjectRecord, String> {
        let text = crate::support_dirs::read_private_text(&self.record_path(id), MAX_ENTRY_BYTES)
            .map_err(read_error)?;
        let record: ProjectRecord =
            serde_json::from_str(&text).map_err(|error| format!("Projekteintrag: {error}"))?;
        if record.id != id {
            return Err("Projekteintrag: die ID weicht vom Dateinamen ab".into());
        }
        Ok(record)
    }

    /// Writes `record`; refuses a second project with the same name or the
    /// same folder.
    pub fn save(&self, record: &ProjectRecord) -> Result<(), String> {
        let _guard = self.lock()?;
        self.save_locked(record)
    }

    /// [`save`] while the caller holds [`lock`].
    pub fn save_locked(&self, record: &ProjectRecord) -> Result<(), String> {
        if !is_project_id(&record.id) {
            return Err("Eine Projekt-ID hat 32 Hex-Kleinbuchstaben.".into());
        }
        let load = self.load().map_err(read_error)?;
        for other in load.projects.iter().filter(|p| p.id != record.id) {
            if other.name.to_lowercase() == record.name.to_lowercase() {
                return Err(format!("Ein Projekt `{}` gibt es schon.", other.name));
            }
            if same_folder(&other.root, &record.root) {
                return Err(format!(
                    "Der Ordner {} gehört schon zu Projekt `{}`.",
                    record.root, other.name
                ));
            }
        }
        let bytes = serde_json::to_vec_pretty(record).map_err(|error| error.to_string())?;
        crate::support_dirs::write_private_atomic(&self.record_path(&record.id), &bytes)
            .map_err(|error| format!("Projektliste: {error}"))
    }

    /// Removes the project's entry, work file and host lock on this device
    /// (the project folder and its files stay).
    pub fn remove(&self, id: &str) -> Result<(), String> {
        let _guard = self.lock()?;
        for path in [
            self.record_path(id),
            self.work_path(id),
            self.host_lock_path(id),
        ] {
            match std::fs::remove_file(&path) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(format!("Projektliste: {error}")),
            }
        }
        Ok(())
    }

    /// The project's work file on this device (default without a file).
    pub fn work_file(&self, id: &str) -> Result<WorkFile, String> {
        match crate::support_dirs::read_private_text(&self.work_path(id), MAX_ENTRY_BYTES) {
            Ok(text) => serde_json::from_str(&text)
                .map_err(|error| format!("Arbeitszustand des Projekts: {error}")),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(WorkFile::default()),
            Err(error) => Err(read_error(error)),
        }
    }

    /// Writes the work file while the caller holds [`lock`].
    pub fn set_work_file_locked(&self, id: &str, work: &WorkFile) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(work).map_err(|error| error.to_string())?;
        crate::support_dirs::write_private_atomic(&self.work_path(id), &bytes)
            .map_err(|error| format!("Arbeitszustand des Projekts: {error}"))
    }

    /// Reads, changes and writes the work file under the lock; `change`
    /// runs only local steps (C4 „Reihenfolge“). The file is written only
    /// when `change` succeeds.
    pub fn update_work<T>(
        &self,
        id: &str,
        change: impl FnOnce(&mut WorkFile) -> Result<T, String>,
    ) -> Result<T, String> {
        let _guard = self.lock()?;
        self.update_work_locked(id, change)
    }

    /// [`update_work`] while the caller holds [`lock`].
    pub fn update_work_locked<T>(
        &self,
        id: &str,
        change: impl FnOnce(&mut WorkFile) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut work = self.work_file(id)?;
        let result = change(&mut work)?;
        self.set_work_file_locked(id, &work)?;
        Ok(result)
    }

    /// The list's write lock (process mutex plus file lock).
    pub fn lock(&self) -> Result<StoreGuard, String> {
        self.lock_within(None)
    }

    /// The write lock, waiting at most `wait` (hook and `project_guard`
    /// wait 5 s, C4); `Err` „Projektzustand gerade belegt“ after it.
    pub fn lock_within(&self, wait: Option<Duration>) -> Result<StoreGuard, String> {
        let deadline = wait.map(|wait| Instant::now() + wait);
        let process = loop {
            match WRITE_LOCK.try_lock() {
                Ok(guard) => break guard,
                Err(std::sync::TryLockError::Poisoned(poisoned)) => break poisoned.into_inner(),
                Err(std::sync::TryLockError::WouldBlock) => {
                    if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
                        return Err(busy());
                    }
                    if deadline.is_none() {
                        break WRITE_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
        };
        crate::support_dirs::ensure_private_dir(&self.dir)
            .map_err(|error| format!("Sperre der Projektliste: {error}"))?;
        let file = crate::support_dirs::open_private_lock(&self.dir.join(LOCK_FILE))
            .map_err(|error| format!("Sperre der Projektliste: {error}"))?;
        match deadline {
            None => file
                .lock()
                .map_err(|error| format!("Sperre der Projektliste: {error}"))?,
            Some(deadline) => loop {
                match file.try_lock() {
                    Ok(()) => break,
                    Err(std::fs::TryLockError::WouldBlock) if Instant::now() < deadline => {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                    Err(std::fs::TryLockError::WouldBlock) => return Err(busy()),
                    Err(std::fs::TryLockError::Error(error)) => {
                        return Err(format!("Sperre der Projektliste: {error}"));
                    }
                }
            },
        }
        Ok(StoreGuard {
            _file: file,
            _process: process,
        })
    }

    /// Whether the entry file of project `id` is there, readable or not.
    pub fn has_record_file(&self, id: &str) -> bool {
        self.record_path(id).exists()
    }

    /// The file name of project `id`'s entry, as messages name it.
    pub fn record_file_name(id: &str) -> String {
        format!("{id}{RECORD_SUFFIX}")
    }

    fn record_path(&self, id: &str) -> PathBuf {
        self.dir.join(Self::record_file_name(id))
    }

    fn work_path(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}{WORK_SUFFIX}"))
    }

    /// The share host's lock of a project (C4 „Nebenläufigkeit im
    /// Share-Host“).
    pub fn host_lock_path(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}{HOST_LOCK_SUFFIX}"))
    }
}

/// A new project ID: 32 random lowercase hex digits.
pub fn new_project_id() -> Result<String, String> {
    let mut bytes = [0u8; 16];
    getrandom::getrandom(&mut bytes).map_err(|error| format!("Zufallszahl: {error}"))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// The note on an unreadable project entry `file` (A-44, Tor 2 R12-N-03,
/// R13-N-03): its project folder is unknown, so no work folder of it is
/// guarded; `status`, `project cleanup`, a run of one of its setups and a
/// project name not found name it.
pub fn unreadable_entry(file: &str, reason: &str) -> String {
    format!(
        "Projekteintrag {file} unlesbar: {reason} – seine Arbeitsordner sind ungeschützt (Schreibanfragen anderer Geräte werden dort nicht geprüft), seine Setups gelten als verwaist, seine Marken bleiben. Soll das Projekt bleiben, den Eintrag vor `project cleanup` reparieren, sonst entfernen."
    )
}

fn busy() -> String {
    "Projektzustand gerade belegt – erneut versuchen.".into()
}

fn read_error(error: io::Error) -> String {
    format!("Projektliste: {error}")
}

/// One name as the platform compares it (B7-03 Nr. 2: all of Unicode).
fn fold(name: &str) -> String {
    if platform::fold_case() {
        name.to_lowercase()
    } else {
        name.to_owned()
    }
}

/// Folder spellings compared the way the platform compares them; trailing
/// separators ignored.
fn same_folder(left: &str, right: &str) -> bool {
    let trim = |text: &str| fold(&text.trim_end_matches(['/', '\\']).replace('\\', "/"));
    trim(left) == trim(right)
}

/// `path` with its longest existing ancestor resolved (links, `..`) and the
/// missing rest appended; the path itself when nothing resolves.
pub fn resolve_existing(path: &Path) -> PathBuf {
    let mut missing: Vec<std::ffi::OsString> = Vec::new();
    let mut current = path.to_path_buf();
    loop {
        if let Ok(resolved) = std::fs::canonicalize(&current) {
            let mut resolved = resolved;
            for part in missing.iter().rev() {
                resolved.push(part);
            }
            return resolved;
        }
        match (
            current.file_name().map(|name| name.to_os_string()),
            current.parent(),
        ) {
            (Some(name), Some(parent)) => {
                missing.push(name);
                current = parent.to_path_buf();
            }
            _ => return path.to_path_buf(),
        }
    }
}

/// `path` relative to `root` when it lies in it (component-wise, compared
/// the way the platform compares names).
pub fn relative_below(root: &Path, path: &Path) -> Option<String> {
    let parts = |path: &Path| -> Vec<String> {
        path.components()
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .collect()
    };
    let (root_parts, path_parts) = (parts(root), parts(path));
    if root_parts.is_empty() || path_parts.len() < root_parts.len() {
        return None;
    }
    if !root_parts
        .iter()
        .zip(&path_parts)
        .all(|(a, b)| fold(a) == fold(b))
    {
        return None;
    }
    policy::normalize(&path_parts[root_parts.len()..].join("/"))
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
