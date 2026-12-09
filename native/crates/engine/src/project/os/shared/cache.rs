//! The read cache of remote project files (plan C2, T5; user: „dass die
//! Sachen dann nicht dauerhaft gecached werden … nach einiger Zeit wieder
//! verworfen, aber auch nicht fort, falls das sie mehrfach lesen muss. Und
//! auch nicht erst beim nächsten Neustart, sondern nach Nach einer fixen
//! Zeit“).
//!
//! A file that lies only on another device is fetched for the read that
//! needs it and kept in `<AD>/project-cache/<project-id>/` for a fixed time
//! from the fetch (the project's `cache_minutes`). A later read in that time
//! reuses it while the device still reports the same size and time (never
//! for a link: its own size and time do not follow its target). The
//! entry is removed when its time is up: by the read that finds it expired,
//! by a sweeper that runs every minute in every process that read through a
//! project, and by the first project access of a process (leftovers of a
//! process that ended). Entries are private files of the user.
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Once;
use std::time::Duration;

use sha2::{Digest, Sha256};

use crate::vfs::VfsMeta;

/// A byte stream as a backend hands it out (`vfs::Backend::open_read`).
pub type ReadStream = Box<dyn std::io::Read + Send>;

/// Folder of the read caches below the app data folder.
pub const CACHE_DIR: &str = "project-cache";
/// Sweep period of the background sweeper.
const SWEEP_EVERY: Duration = Duration::from_secs(60);
const DATA_SUFFIX: &str = ".data";
const META_SUFFIX: &str = ".meta.json";
const STAGE_SUFFIX: &str = ".stage";

/// What an entry remembers about its source.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct EntryMeta {
    device_id: String,
    path: String,
    size: u64,
    mtime_ms: i64,
    fetched_ms: i64,
    expires_ms: i64,
    /// File name of the valid data file in the same folder.
    #[serde(default)]
    data: String,
}

/// The read cache of one project.
pub struct ReadCache {
    dir: PathBuf,
    ttl_ms: i64,
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or(0)
}

/// `<AD>/project-cache`.
pub fn cache_root() -> PathBuf {
    crate::support_dirs::app_data_dir().join(CACHE_DIR)
}

impl ReadCache {
    /// The cache of `project_id` below `<AD>/project-cache` with the
    /// project's lifetime; starts the process's sweeper once.
    pub fn for_project(project_id: &str, cache_minutes: u32) -> Self {
        start_sweeper();
        Self::at(cache_root().join(project_id), cache_minutes)
    }

    pub fn at(dir: PathBuf, cache_minutes: u32) -> Self {
        Self {
            dir,
            ttl_ms: i64::from(cache_minutes.max(1)) * 60_000,
        }
    }

    fn key(device_id: &str, path: &str) -> String {
        let digest = Sha256::digest(format!("{device_id}\0{path}").as_bytes());
        digest
            .iter()
            .take(20)
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    /// The file `path` of `device_id` whose listing says `remote`: the
    /// cached copy while it is fresh and matches, otherwise fetched with
    /// `fetch` and kept until its time is up. Every fetch writes a new data
    /// file (`<key>.<random>.data`) and then names it in the description,
    /// so an open data file is never replaced (B-17); the old one goes when
    /// no reader holds it any more (now or at a later sweep). A fetch that
    /// brings another byte count than `remote.size` keeps nothing and is an
    /// error (R1-B-04), except for a link: `stat` names the link's own size,
    /// the read brings its target's content (R12-B-01).
    pub fn read(
        &self,
        device_id: &str,
        path: &str,
        remote: &VfsMeta,
        fetch: impl FnOnce() -> io::Result<ReadStream>,
    ) -> io::Result<ReadStream> {
        let key = Self::key(device_id, path);
        let meta = self.dir.join(format!("{key}{META_SUFFIX}"));
        let now = now_ms();
        let previous = read_meta(&meta);
        if let Some(entry) = &previous {
            if !remote.is_symlink
                && entry.expires_ms > now
                && entry.size == remote.size
                && entry.mtime_ms == remote.mtime_ms
            {
                if let Some(data) = data_path(&self.dir, &key, &entry.data) {
                    if let Ok(file) = crate::support_dirs::open_private_file(&data) {
                        return Ok(Box::new(file));
                    }
                }
            }
        }
        crate::support_dirs::ensure_private_dir(&self.dir)?;
        let nonce = random_hex()?;
        let stage = self.dir.join(format!("{key}.{nonce}{STAGE_SUFFIX}"));
        let data_name = format!("{key}.{nonce}{DATA_SUFFIX}");
        let data = self.dir.join(&data_name);
        let result = (|| {
            let mut source = fetch()?;
            let mut file = crate::support_dirs::create_private_file(&stage)?;
            let copied = io::copy(&mut source, &mut file)?;
            if copied != remote.size && !remote.is_symlink {
                return Err(length_error(path, copied, remote.size));
            }
            file.flush()?;
            drop(file);
            std::fs::rename(&stage, &data)?;
            let entry = EntryMeta {
                device_id: device_id.to_string(),
                path: path.to_string(),
                size: copied,
                mtime_ms: remote.mtime_ms,
                fetched_ms: now,
                expires_ms: now + self.ttl_ms,
                data: data_name.clone(),
            };
            let bytes = serde_json::to_vec(&entry).map_err(io::Error::other)?;
            crate::support_dirs::write_private_atomic(&meta, &bytes)?;
            crate::support_dirs::open_private_file(&data)
        })();
        match result {
            Ok(file) => {
                // The data file the description named before; a reader that
                // still holds it keeps it until a later sweep (Windows).
                if let Some(old) =
                    previous.and_then(|entry| data_path(&self.dir, &key, &entry.data))
                {
                    if old != data {
                        let _ = std::fs::remove_file(old);
                    }
                }
                Ok(Box::new(file))
            }
            Err(error) => {
                let _ = std::fs::remove_file(&stage);
                let _ = std::fs::remove_file(&data);
                Err(error)
            }
        }
    }

    /// Removes the entries whose time is up; returns how many.
    pub fn sweep(&self) -> usize {
        sweep_dir(&self.dir, now_ms())
    }
}

/// The data file `name` of entry `key` (`None` for a name that is not
/// one of this entry's data files).
fn data_path(dir: &Path, key: &str, name: &str) -> Option<PathBuf> {
    let valid = name.starts_with(&format!("{key}."))
        && name.ends_with(DATA_SUFFIX)
        && !name.contains(['/', '\\'])
        && !name.contains("..");
    valid.then(|| dir.join(name))
}

/// A fetch of `path` that brought `copied` bytes where the listing said
/// `size`: the stream ended early, or the file changed after the listing.
fn length_error(path: &str, copied: u64, size: u64) -> io::Error {
    let kind = if copied < size {
        io::ErrorKind::UnexpectedEof
    } else {
        io::ErrorKind::InvalidData
    };
    io::Error::new(
        kind,
        format!("{path}: {copied} von {size} Byte übertragen – die Übertragung brach ab oder die Datei hat sich geändert; erneut lesen."),
    )
}

fn random_hex() -> io::Result<String> {
    let mut nonce = [0u8; 8];
    getrandom::getrandom(&mut nonce).map_err(|error| io::Error::other(error.to_string()))?;
    Ok(nonce.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn read_meta(path: &Path) -> Option<EntryMeta> {
    let text = crate::support_dirs::read_private_text(path, 64 * 1024).ok()?;
    serde_json::from_str(&text).ok()
}

/// Removes expired entries, data files no description names and stages of
/// one project's cache folder. An unnamed data file goes only once it is
/// older than one sweep period (R1-B-03): it is an older fetch's file (one
/// still open stays until a later sweep), or the new file of a fetch that
/// has renamed its stage and is about to describe it. Stages go after the
/// same period. Ages count from the file's change time to `now`.
fn sweep_dir(dir: &Path, now: i64) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut removed = 0;
    let mut named = std::collections::HashSet::new();
    let mut data_files = Vec::new();
    let mut stages = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.ends_with(META_SUFFIX) {
            match read_meta(&entry.path()) {
                Some(meta) if meta.expires_ms > now => {
                    named.insert(meta.data);
                }
                _ => {
                    let _ = std::fs::remove_file(entry.path());
                    removed += 1;
                }
            }
        } else if name.ends_with(DATA_SUFFIX) {
            data_files.push((name, entry));
        } else if name.ends_with(STAGE_SUFFIX) {
            stages.push(entry);
        }
    }
    for (name, entry) in data_files {
        if !named.contains(&name) && older_than_a_sweep(&entry, now) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    for entry in stages {
        if older_than_a_sweep(&entry, now) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    removed
}

/// Whether `entry` last changed more than one sweep period before `now`; a
/// file without a readable change time counts as young.
fn older_than_a_sweep(entry: &std::fs::DirEntry, now: i64) -> bool {
    let Some(changed) = entry
        .metadata()
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
    else {
        return false;
    };
    let changed_ms = i64::try_from(changed.as_millis()).unwrap_or(i64::MAX);
    let period_ms = i64::try_from(SWEEP_EVERY.as_millis()).unwrap_or(i64::MAX);
    now.saturating_sub(changed_ms) > period_ms
}

/// Sweeps every project cache below `root` once.
pub fn sweep_all(root: &Path) -> usize {
    let Ok(projects) = std::fs::read_dir(root) else {
        return 0;
    };
    let now = now_ms();
    projects
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .map(|entry| sweep_dir(&entry.path(), now))
        .sum()
}

/// Starts the process's sweeper once: a sweep now, then every minute.
fn start_sweeper() {
    static STARTED: Once = Once::new();
    if cfg!(any(test, feature = "test-support")) {
        return;
    }
    STARTED.call_once(|| {
        let _ = std::thread::Builder::new()
            .name("se-project-cache".into())
            .spawn(|| loop {
                sweep_all(&cache_root());
                std::thread::sleep(SWEEP_EVERY);
            });
    });
}

/// Reads a whole stream (tests).
#[cfg(test)]
fn read_all(mut stream: ReadStream) -> io::Result<Vec<u8>> {
    use std::io::Read;
    let mut bytes = Vec::new();
    stream.read_to_end(&mut bytes)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_cache_reuses_fresh_entries_and_drops_expired_ones() {
        let dir = tempfile::tempdir().unwrap();
        let cache = ReadCache::at(dir.path().join("p"), 1);
        let remote = VfsMeta {
            name: "a".into(),
            size: 5,
            mtime_ms: 10,
            ..VfsMeta::default()
        };
        let fetches = std::cell::Cell::new(0);
        let fetch = || {
            fetches.set(fetches.get() + 1);
            Ok(Box::new(io::Cursor::new(b"hello".to_vec())) as ReadStream)
        };
        assert_eq!(
            read_all(cache.read("dev", "src/a", &remote, fetch).unwrap()).unwrap(),
            b"hello"
        );
        assert_eq!(
            read_all(cache.read("dev", "src/a", &remote, fetch).unwrap()).unwrap(),
            b"hello"
        );
        assert_eq!(fetches.get(), 1, "a fresh entry is reused");
        // A changed source is fetched again while the old copy is open; the
        // old copy stays readable.
        let mut old = cache.read("dev", "src/a", &remote, fetch).unwrap();
        let changed = VfsMeta {
            mtime_ms: 11,
            ..remote.clone()
        };
        let fetch_new = || {
            fetches.set(fetches.get() + 1);
            Ok(Box::new(io::Cursor::new(b"world".to_vec())) as ReadStream)
        };
        assert_eq!(
            read_all(cache.read("dev", "src/a", &changed, fetch_new).unwrap()).unwrap(),
            b"world"
        );
        assert_eq!(fetches.get(), 2);
        let mut text = Vec::new();
        old.read_to_end(&mut text).unwrap();
        assert_eq!(text, b"hello");
        drop(old);
        // Nothing is expired yet; at a time after the lifetime all is gone.
        assert_eq!(cache.sweep(), 0);
        assert_eq!(sweep_dir(&dir.path().join("p"), now_ms() + 61_000), 1);
        assert_eq!(std::fs::read_dir(dir.path().join("p")).unwrap().count(), 0);
    }

    #[test]
    fn project_cache_serves_two_parallel_readers_of_one_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("p");
        let remote = VfsMeta {
            name: "a".into(),
            size: 3,
            mtime_ms: 1,
            ..VfsMeta::default()
        };
        let readers: Vec<_> = (0..2)
            .map(|_| {
                let (path, remote) = (path.clone(), remote.clone());
                std::thread::spawn(move || {
                    let cache = ReadCache::at(path, 5);
                    let fetch = || Ok(Box::new(io::Cursor::new(b"abc".to_vec())) as ReadStream);
                    read_all(cache.read("dev", "x", &remote, fetch).unwrap()).unwrap()
                })
            })
            .collect();
        for reader in readers {
            assert_eq!(reader.join().unwrap(), b"abc");
        }
        // At most one data file stays named; a sweep one period later
        // removes the other (a young one may still be described, R1-B-03).
        sweep_dir(&path, now_ms() + 61_000);
        let data = std::fs::read_dir(&path)
            .unwrap()
            .filter(|entry| {
                entry
                    .as_ref()
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .ends_with(".data")
            })
            .count();
        assert_eq!(data, 1);
    }

    #[test]
    fn project_sync_task_cache_sweep_spares_a_data_file_about_to_be_described() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("p");
        // A fetch has renamed its stage; its description is not written yet.
        let key = ReadCache::key("dev", "src/a");
        let data = path.join(format!("{key}.0011223344556677{DATA_SUFFIX}"));
        let mut file = crate::support_dirs::create_private_file(&data).unwrap();
        file.write_all(b"hello").unwrap();
        drop(file);
        assert_eq!(sweep_dir(&path, now_ms()), 0);
        assert!(data.is_file(), "a young unnamed data file stays");
        // The fetch describes it; the entry serves the next read.
        let entry = EntryMeta {
            device_id: "dev".into(),
            path: "src/a".into(),
            size: 5,
            mtime_ms: 10,
            fetched_ms: now_ms(),
            expires_ms: now_ms() + 60_000,
            data: format!("{key}.0011223344556677{DATA_SUFFIX}"),
        };
        let meta = path.join(format!("{key}{META_SUFFIX}"));
        let bytes = serde_json::to_vec(&entry).unwrap();
        crate::support_dirs::write_private_atomic(&meta, &bytes).unwrap();
        let remote = VfsMeta {
            name: "a".into(),
            size: 5,
            mtime_ms: 10,
            ..VfsMeta::default()
        };
        let no_fetch = || -> io::Result<ReadStream> { Err(io::Error::other("no fetch expected")) };
        let cached = ReadCache::at(path.clone(), 1).read("dev", "src/a", &remote, no_fetch);
        assert_eq!(read_all(cached.unwrap()).unwrap(), b"hello");
        // An unnamed data file older than one sweep period goes.
        std::fs::remove_file(&meta).unwrap();
        sweep_dir(&path, now_ms() + 61_000);
        assert!(!data.exists());
    }

    #[test]
    fn project_sync_task_cache_refuses_a_fetch_of_another_length() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("p");
        let cache = ReadCache::at(path.clone(), 15);
        let remote = VfsMeta {
            name: "a".into(),
            size: 5,
            mtime_ms: 10,
            ..VfsMeta::default()
        };
        let short = || Ok(Box::new(io::Cursor::new(b"hel".to_vec())) as ReadStream);
        let error = cache.read("dev", "src/a", &remote, short).err().unwrap();
        assert_eq!(error.kind(), io::ErrorKind::UnexpectedEof);
        assert!(error.to_string().contains("3 von 5 Byte"), "{error}");
        let long = || Ok(Box::new(io::Cursor::new(b"hello!".to_vec())) as ReadStream);
        let error = cache.read("dev", "src/a", &remote, long).err().unwrap();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        // Nothing is kept: no description, data file or stage.
        assert_eq!(std::fs::read_dir(&path).unwrap().count(), 0);
        // A complete fetch is kept and serves the next read.
        let fetches = std::cell::Cell::new(0);
        let full = || {
            fetches.set(fetches.get() + 1);
            Ok(Box::new(io::Cursor::new(b"hello".to_vec())) as ReadStream)
        };
        assert_eq!(
            read_all(cache.read("dev", "src/a", &remote, full).unwrap()).unwrap(),
            b"hello"
        );
        assert_eq!(
            read_all(cache.read("dev", "src/a", &remote, full).unwrap()).unwrap(),
            b"hello"
        );
        assert_eq!(fetches.get(), 1);
        // R12-B-01: a link is listed with its own size (19 = its target's
        // path); its content is read whole and fetched again every time.
        let link = VfsMeta {
            size: 19,
            is_symlink: true,
            ..remote.clone()
        };
        let target = || {
            fetches.set(fetches.get() + 1);
            Ok(Box::new(io::Cursor::new(vec![7u8; 2000])) as ReadStream)
        };
        for _ in 0..2 {
            let read = cache.read("dev", "src/l", &link, target).unwrap();
            assert_eq!(read_all(read).unwrap(), vec![7u8; 2000]);
        }
        assert_eq!(fetches.get(), 3);
    }
}
