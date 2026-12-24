//! Explicit disposal, independent of the continued availability of the
//! original compiler, package installation, Git generation or FUSE device.
use super::{
    checked, ghost, homes, is_project_id, lease, private, run_lock, separate, Dir, Index,
    ProjectRecord, View, INDEX_LIMIT, PROJECT_WAIT,
};
use std::io;
use std::path::Path;
use std::sync::atomic::AtomicBool;

pub fn discard(record: &ProjectRecord, id: &str, cancel: &AtomicBool) -> io::Result<()> {
    if !is_project_id(id) || !is_project_id(&record.id) {
        return Err(io::Error::other("Ungültige Kennung"));
    }
    let (data, work) = homes()?;
    let home = data.join(id);
    separate(record, &work)?;
    let _lock = run_lock::lock_wait(&record.id, PROJECT_WAIT, cancel)?;
    let _lease = lease(&home)?;
    let (index, pending) = disposal_index(&home, record)?;
    let carrier = work.join(id);
    let sparse = index.generation.is_some();
    if !pending || exists(&carrier)? {
        checked(&carrier, &index.working)?;
        if sparse {
            ghost::recover(&home.join("mount.json"), &carrier)?;
        }
    }
    dispose(&home, &carrier, &index, pending)?;
    if sparse {
        collect_bases(&data, record)?;
    }
    finish(&home)
}

fn exists(path: &Path) -> io::Result<bool> {
    match path.symlink_metadata() {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

// A tombstone is only a cleanup request. Never make it resumable as a
// working view, and refuse ambiguous concurrent indexes.
fn disposal_index(home: &Path, record: &ProjectRecord) -> io::Result<(Index, bool)> {
    let pending = exists(&home.join("discarded.json"))?;
    let ghost = exists(&home.join("ghost.json"))?;
    let copy = exists(&home.join("index.json"))?;
    let name = match (pending, ghost, copy) {
        (true, false, false) => "discarded.json",
        (false, true, false) => "ghost.json",
        (false, false, true) => "index.json",
        _ => return Err(io::Error::other("Sichtindex fehlt oder ist mehrdeutig")),
    };
    let raw = private::read_private_text(&home.join(name), INDEX_LIMIT)?;
    let index: Index = serde_json::from_str(&raw)?;
    if index.project.id != record.id || index.project.root != record.root {
        return Err(io::Error::other("Sicht gehört zu einem anderen Projekt"));
    }
    if (!pending && ghost != index.generation.is_some())
        || index.generation.as_deref() == Some("")
        || (index.generation.is_none() && exists(&home.join("delta"))?)
    {
        return Err(io::Error::other("Ungültige Sichtgeneration"));
    }
    Ok((index, pending))
}

fn collect_bases(data: &Path, record: &ProjectRecord) -> io::Result<()> {
    // No other view can be created for this project under the same lock.
    // Unknown or unreadable generations must never result in collection.
    for row in std::fs::read_dir(data)? {
        let row = row?;
        if !is_project_id(&row.file_name().to_string_lossy()) {
            continue;
        }
        let file = row.path().join("ghost.json");
        if !file.try_exists()? {
            continue;
        }
        let other: Index = serde_json::from_str(&private::read_private_text(&file, INDEX_LIMIT)?)?;
        if other.project.id == record.id {
            return Ok(());
        }
    }
    let bases = private::app_data_dir().join("ghost-bases");
    if bases.join(&record.id).try_exists()? {
        let parent = Dir::open_root(&bases)?;
        let name = std::ffi::OsStr::new(&record.id);
        clear(&parent.child(name)?, 0)?;
        parent.remove(name, true)?;
    }
    Ok(())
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
    pub fn discard(mut self) -> io::Result<()> {
        self.verify_work()?;
        self.prepare_close()?;
        let sparse = self.is_ghost();
        if let Some(mut g) = self.ghost.take() {
            g.stop()?;
        }
        let cancel = AtomicBool::new(false);
        let _lock = run_lock::lock_wait(&self.index.project.id, PROJECT_WAIT, &cancel)?;
        dispose(&self.home, &self.work, &self.index, false)?;
        if sparse {
            collect_bases(&super::views_meta_root(), &self.index.project)?;
        }
        finish(&self.home)
    }
}

fn dispose(home: &Path, work: &Path, record: &Index, pending: bool) -> io::Result<()> {
    let sparse = record.generation.is_some();
    if !pending {
        let index = home.join(if sparse { "ghost.json" } else { "index.json" });
        std::fs::rename(index, home.join("discarded.json"))?;
    }
    private::sync_private_dir(home)?;
    if exists(work)? {
        let dir = checked(work, &record.working)?;
        if !sparse {
            clear(&dir, 0)?;
        }
        drop(dir);
        std::fs::remove_dir(work)?;
    }
    if sparse {
        remove_tree(home, "delta")?;
    }
    remove_tree(home, "base")
}

fn remove_tree(home: &Path, name: &str) -> io::Result<()> {
    if exists(&home.join(name))? {
        let parent = Dir::open_root(home)?;
        let name = std::ffi::OsStr::new(name);
        clear(&parent.child(name)?, 0)?;
        parent.remove(name, true)?;
    }
    Ok(())
}

fn finish(home: &Path) -> io::Result<()> {
    private::sync_private_dir(home)?;
    std::fs::remove_file(home.join("discarded.json"))?;
    private::sync_private_dir(home)
}
