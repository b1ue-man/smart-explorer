//! Read-only ZIP archive exposed as a `vfs::Backend`, so a `.zip` opens and
//! browses inside the explorer like a (remote) folder — reusing the whole
//! remote-browse path (rscan walk, open-file-to-temp, the connection indicator).
//! Plus `extract_all` for the "Entpacken" action. Pure-Rust deflate (flate2 /
//! miniz_oxide), so no C deps for the windows-gnu build.
//!
//! The archive is parsed once on open into a directory map and a central
//! directory every reader clones; file bytes stream out decompressed on
//! demand (entry.rs). Mutations are unsupported (read-only) — extract to edit.

use super::entry::{self, Archive, ArchiveFile};
use super::extract_replace;
use super::names::enclosed_name;
use crate::vfs::{Backend, Scheme, VfsMeta, VfsResult};
use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

fn archive_key(path: &str) -> Option<String> {
    let mut parts = Vec::new();
    for part in path
        .trim_start_matches('/')
        .trim_end_matches('/')
        .split('/')
        .filter(|part| !part.is_empty())
    {
        if part == "." || part == ".." || part.contains('\\') {
            return None;
        }
        parts.push(part);
    }
    Some(parts.join("/"))
}

fn invalid_archive_path() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, "ungueltiger Archivpfad")
}

fn zip_err<E: std::fmt::Display>(e: E) -> io::Error {
    io::Error::other(e.to_string())
}

fn native(path: &str) -> PathBuf {
    PathBuf::from(path.replace('/', std::path::MAIN_SEPARATOR_STR))
}

/// Internal zip entry timestamp → unix milliseconds (0 if unrepresentable).
fn dt_ms(dt: zip::DateTime) -> i64 {
    chrono::NaiveDate::from_ymd_opt(dt.year() as i32, dt.month() as u32, dt.day() as u32)
        .and_then(|d| d.and_hms_opt(dt.hour() as u32, dt.minute() as u32, dt.second() as u32))
        .map(|ndt| ndt.and_utc().timestamp_millis())
        .unwrap_or(0)
}

pub struct ZipBackend {
    /// The parsed central directory; each reader clones it with its own file
    /// handle (the backend itself holds none open).
    archive: Archive,
    /// Forward-slash display root (the archive path).
    display: String,
    /// Zip-internal dir path (no leading/trailing slash; "" = root) → children.
    dirs: HashMap<String, Vec<VfsMeta>>,
    /// Normalized archive key → central-directory index for regular files.
    files: HashMap<String, usize>,
}

fn join(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        name.to_string()
    } else {
        format!("{}/{}", parent, name)
    }
}

fn add_child(
    dirs: &mut HashMap<String, Vec<VfsMeta>>,
    parent: &str,
    name: &str,
    is_dir: bool,
    is_symlink: bool,
    size: u64,
    mtime_ms: i64,
) {
    let v = dirs.entry(parent.to_string()).or_default();
    if let Some(existing) = v.iter_mut().find(|m| m.name == name && m.is_dir == is_dir) {
        if !is_dir {
            existing.is_symlink = is_symlink;
            existing.size = size;
            existing.mtime_ms = mtime_ms;
        }
        return;
    }
    v.push(VfsMeta {
        name: name.to_string(),
        is_dir,
        is_symlink,
        special: false,
        size,
        mtime_ms,
        btime_ms: 0,
        hidden: name.starts_with('.'),
        system: false,
        id: None,
        content_md5: None,
    });
}

/// Register an entry's full internal path, creating any missing ancestor dirs.
fn register(
    dirs: &mut HashMap<String, Vec<VfsMeta>>,
    path: &str,
    is_dir: bool,
    is_symlink: bool,
    size: u64,
    mtime_ms: i64,
) {
    let segs: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    if segs.is_empty() {
        return;
    }
    let mut cur = String::new();
    for seg in &segs[..segs.len() - 1] {
        add_child(dirs, &cur, seg, true, false, 0, 0);
        cur = join(&cur, seg);
        dirs.entry(cur.clone()).or_default();
    }
    let leaf = segs[segs.len() - 1];
    add_child(dirs, &cur, leaf, is_dir, is_symlink, size, mtime_ms);
    if is_dir {
        dirs.entry(join(&cur, leaf)).or_default();
    }
}

impl ZipBackend {
    pub fn open(zip_path: &str) -> io::Result<ZipBackend> {
        let file = std::fs::File::open(native(zip_path))?;
        let mut ar =
            zip::ZipArchive::new(ArchiveFile::opened(native(zip_path), file)).map_err(zip_err)?;
        let mut dirs: HashMap<String, Vec<VfsMeta>> = HashMap::new();
        let mut files: HashMap<String, usize> = HashMap::new();
        dirs.entry(String::new()).or_default(); // root always exists
        for i in 0..ar.len() {
            let e = ar.by_index_raw(i).map_err(zip_err)?;
            let Some(enclosed) = enclosed_name(&e) else {
                continue;
            };
            let Some(raw) = archive_key(&enclosed.to_string_lossy().replace('\\', "/")) else {
                continue;
            };
            if raw.is_empty() {
                continue;
            }
            let is_dir = e.is_dir();
            let is_symlink = e.is_symlink();
            let mtime = e.last_modified().map(dt_ms).unwrap_or(0);
            register(&mut dirs, &raw, is_dir, is_symlink, e.size(), mtime);
            if !is_dir && !is_symlink {
                files.insert(raw, i);
            } else if is_symlink {
                files.remove(&raw);
            }
        }
        for v in dirs.values_mut() {
            v.sort_by(|a, b| {
                // Dirs first, then by name — a sensible default for an archive.
                b.is_dir
                    .cmp(&a.is_dir)
                    .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            });
        }
        Ok(ZipBackend {
            // The clone carries no open handle; the parse's own one closes.
            archive: ar.clone(),
            display: zip_path.to_string(),
            dirs,
            files,
        })
    }

    fn key(path: &str) -> VfsResult<String> {
        archive_key(path).ok_or_else(invalid_archive_path)
    }
}

impl crate::vfs::BackendExtensions for ZipBackend {
    fn capacity(&self, root: &str) -> VfsResult<crate::vfs::CapacitySnapshot> {
        let mut snapshot = crate::vfs::CapacitySnapshot::unknown(self.state_identity(), root);
        snapshot.source = crate::vfs::CapacitySource::Archive;
        snapshot.read_only = true;
        Ok(snapshot)
    }
}
impl Backend for ZipBackend {
    fn extensions(&self) -> Option<&dyn crate::vfs::BackendExtensions> {
        Some(self)
    }
    fn scheme(&self) -> Scheme {
        Scheme::Local
    }
    fn root_display(&self) -> String {
        self.display.clone()
    }

    fn list_dir(&self, path: &str) -> VfsResult<Vec<VfsMeta>> {
        match self.dirs.get(&Self::key(path)?) {
            Some(v) => Ok(v.clone()),
            None => Err(io::Error::new(
                io::ErrorKind::NotFound,
                "Ordner nicht im Archiv",
            )),
        }
    }

    fn stat(&self, path: &str) -> VfsResult<VfsMeta> {
        let key = Self::key(path)?;
        if key.is_empty() || self.dirs.contains_key(&key) {
            return Ok(VfsMeta {
                name: key.rsplit('/').next().unwrap_or("").to_string(),
                is_dir: true,
                ..Default::default()
            });
        }
        let (parent, name) = key.rsplit_once('/').unwrap_or(("", key.as_str()));
        self.dirs
            .get(parent)
            .and_then(|v| v.iter().find(|m| m.name == name))
            .cloned()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "nicht im Archiv"))
    }

    fn open_read(&self, path: &str) -> VfsResult<Box<dyn Read + Send>> {
        let name = Self::key(path)?;
        let meta = self.stat(path)?;
        if meta.is_dir {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Ordner kann nicht als Datei geoeffnet werden",
            ));
        }
        if meta.is_symlink {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Link im Archiv kann nicht als Datei geoeffnet werden",
            ));
        }
        let index = self
            .files
            .get(&name)
            .copied()
            .or_else(|| self.archive.index_for_name(&name))
            .ok_or_else(|| zip_err(zip::result::ZipError::FileNotFound))?;
        entry::open(&self.archive, index, meta.size)
    }

    // Read-only archive: all mutations are unsupported.
    fn open_write(&self, _path: &str) -> VfsResult<Box<dyn Write + Send>> {
        Err(readonly())
    }
    fn rename(&self, _src: &str, _dst: &str) -> VfsResult<()> {
        Err(readonly())
    }
    fn remove_file(&self, _path: &str) -> VfsResult<()> {
        Err(readonly())
    }
    fn remove_dir(&self, _path: &str) -> VfsResult<()> {
        Err(readonly())
    }
    fn delete_disposition(&self) -> crate::vfs::DeleteDisposition {
        crate::vfs::DeleteDisposition::Unsupported
    }
    fn mkdir_all(&self, _path: &str) -> VfsResult<()> {
        Err(readonly())
    }
    fn parallelism(&self) -> usize {
        1 // single archive file; no benefit to parallel listing
    }

    /// Decompressing is CPU work, one core per entry: more readers at once
    /// than cores add threads and buffers, no throughput.
    fn transfer_ceiling(&self, path: &str) -> Option<usize> {
        let _ = path;
        std::thread::available_parallelism()
            .ok()
            .map(std::num::NonZeroUsize::get)
    }
}

fn readonly() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "ZIP ist schreibgeschützt — zum Bearbeiten entpacken",
    )
}

/// Extract the whole archive into `dest` (created if missing). Uses
/// `enclosed_name` so a malicious archive can't escape `dest` (zip-slip safe);
/// link entries are not extracted and no entry is written through a link that
/// already exists below `dest` (see `extract_replace.rs`); an existing regular
/// file is replaced. Skipped entries are reported on stderr.
/// Returns the number of files written.
pub fn extract_all(zip_path: &str, dest: &Path) -> io::Result<usize> {
    let report = extract_replace::extract_replacing(&native(zip_path), dest)?;
    for (name, reason) in &report.skipped {
        eprintln!("Entpacken: {name} übersprungen: {reason}");
    }
    Ok(report.files)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_zip(path: &Path) {
        let f = std::fs::File::create(path).unwrap();
        let mut w = zip::ZipWriter::new(f);
        let opt = zip::write::SimpleFileOptions::default();
        w.start_file("a.txt", opt).unwrap();
        w.write_all(b"hello").unwrap();
        w.add_directory("sub", opt).unwrap();
        w.start_file("sub/b.bin", opt).unwrap();
        w.write_all(&[0u8; 250]).unwrap();
        w.finish().unwrap();
    }

    fn make_traversal_zip(path: &Path) {
        let f = std::fs::File::create(path).unwrap();
        let mut w = zip::ZipWriter::new(f);
        let opt = zip::write::SimpleFileOptions::default();
        w.start_file("../evil.txt", opt).unwrap();
        w.write_all(b"nope").unwrap();
        w.start_file("/abs.txt", opt).unwrap();
        w.write_all(b"abs").unwrap();
        w.start_file("C:\\drive.txt", opt).unwrap();
        w.write_all(b"drive").unwrap();
        w.start_file("safe.txt", opt).unwrap();
        w.write_all(b"ok").unwrap();
        w.finish().unwrap();
    }

    #[test]
    fn browse_and_extract() {
        let base = std::env::temp_dir().join(format!("se_zip_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let zip_path = base.join("arc.zip");
        make_zip(&zip_path);
        let zp = zip_path.to_string_lossy().replace('\\', "/");

        let be = ZipBackend::open(&zp).unwrap();
        // Root listing: a.txt + sub/
        let mut root = be.list_dir("/").unwrap();
        root.sort_by(|a, b| a.name.cmp(&b.name));
        assert_eq!(root.len(), 2);
        assert_eq!(root.iter().find(|m| m.name == "a.txt").unwrap().size, 5);
        assert!(root.iter().find(|m| m.name == "sub").unwrap().is_dir);
        // Nested listing + read.
        let sub = be.list_dir("/sub").unwrap();
        assert_eq!(sub.iter().find(|m| m.name == "b.bin").unwrap().size, 250);
        let mut buf = Vec::new();
        be.open_read("/a.txt")
            .unwrap()
            .read_to_end(&mut buf)
            .unwrap();
        assert_eq!(buf, b"hello");
        // Read-only.
        assert!(be.open_write("/x").is_err());

        // Extract.
        let out = base.join("out");
        let n = extract_all(&zp, &out).unwrap();
        assert_eq!(n, 2);
        assert_eq!(std::fs::read(out.join("a.txt")).unwrap(), b"hello");
        assert_eq!(std::fs::read(out.join("sub/b.bin")).unwrap().len(), 250);

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn unsafe_paths_are_not_browsable_or_extracted() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let base =
            std::env::temp_dir().join(format!("se_zip_traversal_{}_{}", std::process::id(), nanos));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let zip_path = base.join("arc.zip");
        make_traversal_zip(&zip_path);
        let zp = zip_path.to_string_lossy().replace('\\', "/");

        let be = ZipBackend::open(&zp).unwrap();
        let root = be.list_dir("/").unwrap();
        assert!(root.iter().any(|m| m.name == "safe.txt"));
        assert!(!root.iter().any(|m| m.name == ".."));
        assert!(!root
            .iter()
            .any(|m| m.name == "abs.txt" || m.name == "drive.txt"));
        assert!(be.open_read("/../evil.txt").is_err());

        let out = base.join("out");
        let n = extract_all(&zp, &out).unwrap();
        assert_eq!(n, 1);
        assert_eq!(std::fs::read(out.join("safe.txt")).unwrap(), b"ok");
        assert!(!base.join("evil.txt").exists());
        assert!(!out.join("abs.txt").exists() && !out.join("drive.txt").exists());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn zipfs_normalizes_noncanonical_entry_names_and_marks_symlinks() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let base = std::env::temp_dir().join(format!(
            "se_zip_noncanonical_{}_{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&base).unwrap();
        let zip_path = base.join("mixed.zip");
        {
            let mut w = zip::ZipWriter::new(std::fs::File::create(&zip_path).unwrap());
            let opt = zip::write::SimpleFileOptions::default();
            w.start_file("sub\\win.txt", opt).unwrap();
            w.write_all(b"backslash").unwrap();
            w.start_file("./dotrel.txt", opt).unwrap();
            w.write_all(b"dotrel").unwrap();
            w.start_file("nested//double.txt", opt).unwrap();
            w.write_all(b"double").unwrap();
            w.add_symlink("sub/escape_link", "/etc/passwd", opt)
                .unwrap();
            w.finish().unwrap();
        }
        let zp = zip_path.to_string_lossy().replace('\\', "/");
        let be = ZipBackend::open(&zp).unwrap();

        for (vfs_path, expected) in [
            ("/sub/win.txt", &b"backslash"[..]),
            ("/dotrel.txt", &b"dotrel"[..]),
            ("/nested/double.txt", &b"double"[..]),
        ] {
            let mut data = Vec::new();
            be.open_read(vfs_path)
                .unwrap()
                .read_to_end(&mut data)
                .unwrap();
            assert_eq!(data, expected, "{vfs_path}");
        }

        let link_meta = be.stat("/sub/escape_link").unwrap();
        assert!(link_meta.is_symlink);
        let sub_list = be.list_dir("/sub").unwrap();
        assert!(sub_list
            .iter()
            .any(|m| m.name == "escape_link" && m.is_symlink));
        assert!(be.open_read("/sub/escape_link").is_err());

        drop(be);
        let _ = std::fs::remove_dir_all(&base);
    }
}
