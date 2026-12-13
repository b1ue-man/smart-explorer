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
    let path = home.join("ghost.json");
    if !path.try_exists()? {
        return View::resume(record, id)?.discard();
    }
    separate(record, &work)?;
    let _lock = run_lock::lock_wait(&record.id, PROJECT_WAIT, cancel)?;
    let _lease = lease(&home)?;
    let index: Index = serde_json::from_str(&private::read_private_text(&path, INDEX_LIMIT)?)?;
    if index.generation.is_none()
        || index.project.id != record.id
        || index.project.root != record.root
    {
        return Err(io::Error::other("Sicht gehört zu einem anderen Projekt"));
    }
    let carrier = work.join(id);
    checked(&carrier, &index.working)?;
    ghost::recover(&home.join("mount.json"), &carrier)?;
    dispose(&home, &carrier, &index, true)?;
    // No other view can be created for this project under the same lock.
    // Unknown or unreadable generations must never result in collection.
    for row in std::fs::read_dir(&data)? {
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
        dispose(&self.home, &self.work, &self.index, sparse)
    }
}

fn dispose(home: &Path, work: &Path, record: &Index, sparse: bool) -> io::Result<()> {
    let index = home.join(if sparse { "ghost.json" } else { "index.json" });
    std::fs::rename(index, home.join("discarded.json"))?;
    private::sync_private_dir(home)?;
    if sparse {
        checked(work, &record.working)?;
        clear(
            &Dir::open_root(home)?.child(std::ffi::OsStr::new("delta"))?,
            0,
        )?;
        std::fs::remove_dir(home.join("delta"))?;
    } else {
        clear(&checked(work, &record.working)?, 0)?;
    }
    std::fs::remove_dir(work)?;
    let base = home.join("base");
    clear(
        &Dir::open_root(home)?.child(std::ffi::OsStr::new("base"))?,
        0,
    )?;
    std::fs::remove_dir(base)?;
    std::fs::remove_file(home.join("discarded.json"))
}
