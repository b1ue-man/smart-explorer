//! A local, opt-in working directory per MCP agent. The immutable index and
//! base texts live in private app data, never in the sync tree or job spool.
use super::{platform, run_lock, store::new_project_id};
use crate::local_access::ConfinedDirectory as Dir;
use crate::project::{is_project_id, ProjectRecord, ProjectStore};
use crate::support_dirs as private;
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

#[path = "agent_tree.rs"]
mod tree;

const INDEX_LIMIT: u64 = 128 * 1024 * 1024;
// Concurrent agents may be starting or handing off together. Serialize
// snapshots and handoffs, not the intervening work in their private trees.
const PROJECT_WAIT: std::time::Duration = std::time::Duration::from_secs(30);

#[derive(Serialize, Deserialize)]
struct Index {
    project: ProjectRecord,
    original: String,
    working: String,
    base: tree::Tree,
}

/// One lease survives all calls, including a failed merge. Process exit
/// releases it but does not delete the agent's work.
pub struct View {
    id: String,
    home: PathBuf,
    work: PathBuf,
    index: Index,
    _lease: File,
}

fn cancelled(cancel: &AtomicBool) -> io::Result<()> {
    if cancel.load(Ordering::Acquire) {
        return Err(io::Error::other("Agentensicht: abgebrochen"));
    }
    Ok(())
}

fn homes() -> io::Result<(PathBuf, PathBuf)> {
    let app = private::app_data_dir();
    let data = app.join("agent-views");
    // A sibling: se's own data stays inaccessible to masked MCP calls.
    let work = app.with_file_name("smart_explorer-views");
    private::ensure_private_dir(&data)?;
    private::ensure_private_dir(&work)?;
    Ok((data, work))
}

fn separate(record: &ProjectRecord, work: &Path) -> io::Result<()> {
    let root = Path::new(&record.root);
    if !root.is_absolute()
        || record.root.contains("://")
        || record.root.starts_with("//")
        || record.root.starts_with("\\\\")
    {
        return Err(io::Error::other("Nur lokale Projektordner sind möglich"));
    }
    let root = root.canonicalize()?;
    for other in [
        work.canonicalize()?,
        private::app_data_dir().canonicalize()?,
    ] {
        if root.starts_with(&other) || other.starts_with(&root) {
            return Err(io::Error::other(
                "Projekt und Ablage der Agentensichten überlappen sich",
            ));
        }
    }
    Ok(())
}

fn lease(home: &Path) -> io::Result<File> {
    let lock = private::open_private_lock(&home.join("lease"))?;
    lock.try_lock()
        .map_err(|e| io::Error::other(format!("Sicht belegt: {e}")))?;
    Ok(lock)
}

fn check_record(record: &ProjectRecord) -> io::Result<()> {
    let fresh = ProjectStore::open_default()
        .read_record(&record.id)
        .map_err(io::Error::other)?;
    if fresh != *record {
        return Err(io::Error::other("Projektdefinition inzwischen geändert"));
    }
    Ok(())
}

fn checked(path: &Path, identity: &str) -> io::Result<Dir> {
    let dir = Dir::open_root(path)?;
    if dir.identity()? != identity {
        return Err(io::Error::other(format!(
            "Ordner ausgetauscht: {}",
            path.display()
        )));
    }
    Ok(dir)
}

impl View {
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn project(&self) -> &ProjectRecord {
        &self.index.project
    }
    pub fn path(&self) -> &Path {
        &self.work
    }
    pub fn omitted(&self) -> impl Iterator<Item = &str> {
        self.index.base.omitted.iter().map(String::as_str)
    }

    pub fn verify_work(&self) -> io::Result<()> {
        checked(&self.work, &self.index.working).map(drop)
    }

    pub fn create(record: ProjectRecord, cancel: &AtomicBool) -> io::Result<Self> {
        let _lock = run_lock::lock_wait(&record.id, PROJECT_WAIT, cancel)?;
        check_record(&record)?;
        let (data, work) = homes()?;
        separate(&record, &work)?;
        let id = new_project_id().map_err(io::Error::other)?;
        let home = data.join(&id);
        let work = work.join(&id);
        std::fs::create_dir(&home)?;
        private::ensure_private_dir(&home)?;
        if let Err(error) = std::fs::create_dir(&work) {
            let _ = std::fs::remove_dir(&home);
            return Err(error);
        }
        private::ensure_private_dir(&work)?;
        let result = Self::snapshot(record, &id, &home, &work, cancel);
        if result.is_err() {
            // Neither folder has been handed to a client. Only remove the
            // private, freshly allocated trees of this failed creation.
            let _ = std::fs::remove_dir_all(&home);
            let _ = std::fs::remove_dir_all(&work);
        }
        result
    }

    fn snapshot(
        record: ProjectRecord,
        id: &str,
        home: &Path,
        work: &Path,
        cancel: &AtomicBool,
    ) -> io::Result<Self> {
        let lock = lease(home)?;
        let base = home.join("base");
        private::ensure_private_dir(&base)?;
        let source = Dir::open_root(Path::new(&record.root))?;
        let original = source.identity()?;
        let dest = Dir::open_root(work)?;
        let base = tree::scan(
            &record,
            &source,
            Some((&dest, &Dir::open_root(&base)?)),
            cancel,
        )?;
        // A writer outside Smart Explorer need not take our lock. Refuse a
        // racing snapshot instead of treating a torn read as the base.
        let again = checked(Path::new(&record.root), &original)?;
        if tree::scan(&record, &again, None, cancel)? != base {
            return Err(io::Error::other(
                "Projekt während der Aufnahme geändert; erneut öffnen",
            ));
        }
        check_record(&record)?;
        let index = Index {
            project: record,
            original,
            working: dest.identity()?,
            base,
        };
        let encoded = serde_json::to_vec(&index)?;
        if encoded.len() as u64 > INDEX_LIMIT {
            return Err(io::Error::other("Index der Agentensicht zu groß"));
        }
        cancelled(cancel)?;
        private::write_private_atomic(&home.join("index.json"), &encoded)?;
        Ok(Self {
            id: id.into(),
            home: home.into(),
            work: work.into(),
            index,
            _lease: lock,
        })
    }

    pub fn resume(record: &ProjectRecord, id: &str) -> io::Result<Self> {
        if !is_project_id(id) {
            return Err(io::Error::other("Ungültige Sicht-ID"));
        }
        let (data, work) = homes()?;
        separate(record, &work)?;
        let home = data.join(id);
        if !home.is_dir() {
            return Err(io::Error::other("Sicht nicht gefunden"));
        }
        let lock = lease(&home)?;
        let raw = private::read_private_text(&home.join("index.json"), INDEX_LIMIT)?;
        let index: Index = serde_json::from_str(&raw)?;
        if index.project.id != record.id || index.project.root != record.root {
            return Err(io::Error::other("Sicht gehört zu einem anderen Projekt"));
        }
        let view = Self {
            id: id.into(),
            home,
            work: work.join(id),
            index,
            _lease: lock,
        };
        view.verify_work()?;
        Ok(view)
    }
}

#[path = "agent_apply.rs"]
mod apply;
#[path = "agent_plan.rs"]
mod plan;
pub use plan::{Decision, Report, Take};

/// Only report handles that the same OS account can resume for this project.
pub fn list(record: &ProjectRecord) -> io::Result<Vec<String>> {
    let (data, _) = homes()?;
    let mut ids = Vec::new();
    for row in std::fs::read_dir(data)? {
        let row = row?;
        let id = row.file_name().to_string_lossy().into_owned();
        if !is_project_id(&id) || !row.file_type()?.is_dir() {
            continue;
        }
        let path = row.path().join("index.json");
        if !path.try_exists()? {
            continue;
        }
        let index: Index = serde_json::from_str(&private::read_private_text(&path, INDEX_LIMIT)?)?;
        if index.project.id == record.id && index.project.root == record.root {
            ids.push(id);
        }
    }
    ids.sort();
    Ok(ids)
}

// No recursive path-based deletion of a tree the shell has modified.
// Never descend through links, special files or a different mount.
fn clear(dir: &Dir, depth: usize) -> io::Result<()> {
    if depth > 128 {
        return Err(io::Error::other("Arbeitsbaum zu tief"));
    }
    for item in dir.list()? {
        let name = item?.name;
        let entry = dir.entry(&name)?;
        let class = crate::local_access::classify_open_file(&entry)?;
        let folder = entry.metadata()?.is_dir() && !class.link_like && !class.special;
        drop(entry);
        if folder {
            clear(&dir.child(&name)?, depth + 1)?;
        }
        dir.remove(&name, folder)?;
    }
    Ok(())
}

impl View {
    /// Explicit disposal only. Keep backups, reverse mappings and receipts.
    /// Invalidate the index BEFORE touching a working file: even an
    /// interrupted cleanup must never turn missing files into deletions.
    pub fn discard(self) -> io::Result<()> {
        self.verify_work()?;
        let index = self.home.join("index.json");
        std::fs::rename(index, self.home.join("discarded.json"))?;
        private::sync_private_dir(&self.home)?;
        clear(&checked(&self.work, &self.index.working)?, 0)?;
        std::fs::remove_dir(&self.work)?;
        let base = self.home.join("base");
        clear(
            &Dir::open_root(&self.home)?.child(std::ffi::OsStr::new("base"))?,
            0,
        )?;
        std::fs::remove_dir(base)?;
        std::fs::remove_file(self.home.join("discarded.json"))
    }
}
