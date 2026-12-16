//! A local, opt-in working directory per MCP agent. The immutable index and
//! base texts live in private app data, never in the sync tree or job spool.
#[cfg(windows)]
pub use super::ghost::{run_ghost_profile, run_ghost_tool};
use super::{ghost, platform, run_lock, store::new_project_id};
use crate::local_access::ConfinedDirectory as Dir;
use crate::project::{is_project_id, ProjectRecord, ProjectStore};
use crate::support_dirs as private;
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

#[path = "agent_tree.rs"]
pub(super) mod tree;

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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    generation: Option<String>,
}

/// One lease survives all calls, including a failed merge. Process exit
/// releases it but does not delete the agent's work.
pub struct View {
    id: String,
    home: PathBuf,
    work: PathBuf,
    index: Index,
    // Drop the mount before releasing the lease.
    ghost: Option<ghost::Runtime>,
    _lease: File,
}

pub(super) fn cancelled(cancel: &AtomicBool) -> io::Result<()> {
    if cancel.load(Ordering::Acquire) {
        return Err(io::Error::other("Agentensicht: abgebrochen"));
    }
    Ok(())
}

/// Canonical metadata directory for agent views (`<AD>/agent-views`), shared
/// with `protect_control.rs` so metadata is never exempted (Tor 2 T2-04).
pub fn views_meta_root() -> PathBuf {
    private::app_data_dir().join("agent-views")
}

/// Canonical work-tree sibling directory (`smart_explorer-views`), shared with
/// `protect_control.rs` so only the session's verified own work tree is exempted.
pub fn views_work_root() -> PathBuf {
    private::app_data_dir().with_file_name("smart_explorer-views")
}

fn homes() -> io::Result<(PathBuf, PathBuf)> {
    let data = views_meta_root();
    // A sibling: se's own data stays inaccessible to masked MCP calls.
    let work = views_work_root();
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
    if !fresh.structural_eq(record) {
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
        self.ghost.as_ref().map_or(&self.work, |g| g.path())
    }
    pub fn is_ghost(&self) -> bool {
        self.ghost.is_some()
    }
    pub fn original_identity(&self) -> &str {
        &self.index.original
    }
    pub fn verify_original(&self) -> io::Result<()> {
        checked(Path::new(&self.project().root), &self.index.original).map(drop)
    }
    /// Re-verifies live work-tree identity, project record, original folder
    /// identity, unmerged state, and account-/ID-bound protection policy
    /// (Tor 2 T2-06).
    pub fn verify_live_authorization(
        &self,
        snapshot: &super::protect::ProtectionSnapshot,
    ) -> io::Result<()> {
        self.verify_work()?;
        check_record(self.project())?;
        self.verify_original()?;
        if self.merged()? {
            return Err(io::Error::other("Sicht bereits übergeben"));
        }
        super::protect::check_view_authorization(
            snapshot,
            &self.project().id,
            Path::new(&self.project().root),
            Path::new(&self.project().root),
            false,
        )
        .map_err(io::Error::other)?;
        Ok(())
    }
    fn identity(&self) -> &str {
        self.ghost
            .as_ref()
            .map_or(&self.index.working, |g| g.identity())
    }

    // The CLI and MCP shell use the desktop-only elevate module.
    #[cfg(not(target_os = "android"))]
    pub fn command(
        &self,
        spec: crate::elevate::ElevatedSpec,
    ) -> io::Result<crate::elevate::ElevatedSpec> {
        let snapshot = super::protect::load_snapshot();
        self.verify_live_authorization(&snapshot)?;
        match &self.ghost {
            Some(g) => g.command(Path::new(&self.project().root), spec),
            None => Ok(spec),
        }
    }

    pub fn prepare_close(&self) -> io::Result<()> {
        if let Some(g) = &self.ghost {
            g.freeze()?.seal();
        }
        Ok(())
    }

    pub fn close(mut self) -> io::Result<()> {
        if let Some(mut g) = self.ghost.take() {
            g.stop()?;
        }
        Ok(())
    }
    pub fn omitted(&self) -> impl Iterator<Item = &str> {
        self.index.base.omitted.iter().map(String::as_str)
    }

    pub fn verify_work(&self) -> io::Result<()> {
        checked(self.path(), self.identity()).map(drop)
    }

    /// Use the exact root authenticated during this Ghost lease. Ordinary
    /// copies still go through the general local filesystem qualification.
    pub fn work_backend(&self) -> io::Result<crate::vfs::BackendHandle> {
        let backend = match &self.ghost {
            Some(runtime) => runtime.backend()?,
            None => {
                let path = self
                    .path()
                    .to_str()
                    .ok_or_else(|| io::Error::other("Arbeitsordner ist kein UTF-8-Pfad"))?;
                std::sync::Arc::new(crate::vfs::ConfinedLocalBackend::open(
                    &path.replace('\\', "/"),
                )?)
            }
        };
        self.verify_work()?;
        Ok(backend)
    }

    pub fn create(record: ProjectRecord, cancel: &AtomicBool) -> io::Result<Self> {
        Self::allocate(record, cancel, false)
    }

    pub fn create_ghost(record: ProjectRecord, cancel: &AtomicBool) -> io::Result<Self> {
        Self::allocate(record, cancel, true)
    }

    fn allocate(record: ProjectRecord, cancel: &AtomicBool, sparse: bool) -> io::Result<Self> {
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
        let result = Self::snapshot(record, &id, &home, &work, cancel, sparse);
        if result.is_err() {
            // Neither folder has been handed to a client. Only remove the
            // private, freshly allocated trees of this failed creation.
            let _ = std::fs::remove_dir_all(&home);
            if sparse {
                let _ = std::fs::remove_dir(&work);
            } else {
                let _ = std::fs::remove_dir_all(&work);
            }
        }
        result
    }

    fn snapshot(
        record: ProjectRecord,
        id: &str,
        home: &Path,
        work: &Path,
        cancel: &AtomicBool,
        sparse: bool,
    ) -> io::Result<Self> {
        let lock = lease(home)?;
        let base = home.join("base");
        private::ensure_private_dir(&base)?;
        let source = Dir::open_root(Path::new(&record.root))?;
        let original = source.identity()?;
        let dest = Dir::open_root(work)?;
        let (base, ghost, generation) = if sparse {
            let (g, key) = ghost::Runtime::mount(&record, home, work, None, cancel)?;
            checked(Path::new(&record.root), &original)?;
            let mut base = tree::Tree::default();
            base.omitted.extend(g.omitted()?);
            (base, Some(g), Some(key))
        } else {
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
            (base, None, None)
        };
        check_record(&record)?;
        let index = Index {
            project: record,
            original,
            working: dest.identity()?,
            base,
            generation,
        };
        let encoded = serde_json::to_vec(&index)?;
        if encoded.len() as u64 > INDEX_LIMIT {
            return Err(io::Error::other("Index der Agentensicht zu groß"));
        }
        cancelled(cancel)?;
        private::write_private_atomic(
            &home.join(if sparse { "ghost.json" } else { "index.json" }),
            &encoded,
        )?;
        Ok(Self {
            id: id.into(),
            home: home.into(),
            work: work.into(),
            index,
            ghost,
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
        let sparse = home.join("ghost.json").try_exists()?;
        let raw = private::read_private_text(
            &home.join(if sparse { "ghost.json" } else { "index.json" }),
            INDEX_LIMIT,
        )?;
        let index: Index = serde_json::from_str(&raw)?;
        if index.project.id != record.id || index.project.root != record.root {
            return Err(io::Error::other("Sicht gehört zu einem anderen Projekt"));
        }
        if sparse != index.generation.is_some() {
            return Err(io::Error::other("Ungültige Sichtgeneration"));
        }
        let ghost = if let Some(key) = &index.generation {
            check_record(&index.project)?;
            checked(Path::new(&record.root), &index.original)?;
            checked(&work.join(id), &index.working)?;
            Some(
                ghost::Runtime::mount(
                    record,
                    &home,
                    &work.join(id),
                    Some(key),
                    &AtomicBool::new(false),
                )?
                .0,
            )
        } else {
            None
        };
        let view = Self {
            ghost,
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
        let mut path = row.path().join("index.json");
        if !path.try_exists()? {
            path = row.path().join("ghost.json");
        }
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

#[path = "agent_dispose.rs"]
mod dispose;
pub use dispose::discard;
