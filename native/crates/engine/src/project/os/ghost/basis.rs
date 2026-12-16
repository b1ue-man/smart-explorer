//! A generation is a pinned Git commit plus shared objects for real working
//! bytes that differ. A late source read never opens the current working tree.
#[path = "catalog.rs"]
mod catalog;
#[path = "exclusions.rs"]
mod exclusions;
#[path = "git.rs"]
mod git;
#[path = "live.rs"]
mod live;
#[path = "packages.rs"]
mod packages;

#[cfg(windows)]
use super::host::errors as libc;
use super::{stage, Arc, Attr, Class, Kind, Policy};
use crate::local_access::ConfinedDirectory as Dir;
use catalog::{Catalog, Entry, Fingerprint, Tree};
pub(super) use exclusions::Exclusions;
use exclusions::Snapshot;
use git::{Hint, Names, Repo};
pub(super) use live::HostEntry;
pub(super) use packages::{allowed_by, Step};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

type R<T> = io::Result<T>;
const MAX_DEPTH: usize = 128;
const MAX_FILE: u64 = 256 * 1024 * 1024;
const MAX_UNTRACKED: u64 = 64 * 1024 * 1024;
const MAX_SOURCES: usize = 250_000;
const CACHE_BYTES: usize = 8 * 1024 * 1024;
const CACHE_FILES: usize = 32;
// The synchronous read/resume API has no caller-owned cancellation token.
static NO_CANCEL: AtomicBool = AtomicBool::new(false);

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn stale() -> io::Error {
    io::Error::from_raw_os_error(libc::ESTALE)
}

fn cancelled(cancel: &AtomicBool) -> R<()> {
    if cancel.load(Ordering::Acquire) {
        return Err(io::Error::from_raw_os_error(libc::ECANCELED));
    }
    Ok(())
}

fn parent(path: &str) -> (&str, &str) {
    path.rsplit_once('/').unwrap_or(("", path))
}

fn directory(root: &Dir, path: &str) -> R<Dir> {
    let mut dir = root.clone();
    if !path.is_empty() {
        for part in path.split('/') {
            dir = dir.child(part.as_ref())?;
        }
    }
    Ok(dir)
}

fn open(path: &Path) -> R<Dir> {
    let root = Dir::open_root(path)?;
    #[cfg(unix)]
    if !root.has_mount_identity() {
        return Err(invalid("Ghost benötigt eindeutige Linux-Mountkennungen"));
    }
    #[cfg(unix)]
    root.verify_reopen_support()?;
    #[cfg(windows)]
    super::host::local(&root)?;
    Ok(root)
}

fn read_checked(mut file: File, id: &Fingerprint, cancel: &AtomicBool) -> R<Vec<u8>> {
    id.check(&file)?;
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(id.size as usize)
        .map_err(io::Error::other)?;
    bytes.resize(id.size as usize, 0);
    for chunk in bytes.chunks_mut(64 * 1024) {
        cancelled(cancel)?;
        file.read_exact(chunk)?;
    }
    id.check(&file)?;
    Ok(bytes)
}

#[derive(PartialEq, Eq)]
struct Work {
    id: Fingerprint,
    modified: SystemTime,
    dir: bool,
    regular: bool,
}

impl Work {
    fn new(file: &File) -> R<Self> {
        let meta = file.metadata()?;
        let link = crate::local_access::classify_open_file(file)?.link_like;
        Ok(Self {
            id: Fingerprint::capture(file)?,
            modified: meta.modified()?,
            dir: !link && meta.is_dir(),
            regular: !link && meta.is_file(),
        })
    }
}

// Git supplies the authorized file *names*, never the working bytes or a
// clean/dirty verdict. Directory-only hints must not admit ignored files that
// now occupy the name of a deleted ancestor.
fn inspect(
    root: &Dir,
    policy: &Policy,
    names: &Names,
    cancel: &AtomicBool,
) -> R<BTreeMap<String, Work>> {
    let mut candidates = BTreeMap::new();
    for (path, hint) in &names.paths {
        cancelled(cancel)?;
        if path.is_empty() || path.len() > 4096 || path.split('/').count() > MAX_DEPTH {
            return Err(invalid("Ungültiger oder zu tiefer Git-Pfad"));
        }
        for (i, _) in path.match_indices('/') {
            candidates.entry(&path[..i]).or_insert(Hint::Directory);
        }
        candidates.insert(path.as_str(), *hint);
        if candidates.len() > MAX_SOURCES {
            return Err(invalid("Zu viele Pfade für die Ghost-Sicht"));
        }
    }
    let mut work = BTreeMap::new();
    work.insert(String::new(), Work::new(root.file())?);
    let mut untracked = 0;
    let mut total_names = 0;
    for (path, hint) in candidates {
        cancelled(cancel)?;
        let (prefix, name) = parent(path);
        if !work.get(prefix).is_some_and(|entry| entry.dir)
            || (policy.classify(path, true) != Class::Source
                && policy.classify(path, false) != Class::Source)
        {
            continue;
        }
        let dir = directory(root, prefix)?;
        work[prefix].id.check(dir.file())?;
        let pin = match dir.entry(name.as_ref()) {
            Ok(pin) => pin,
            // A tracked path can be genuinely absent from the working tree.
            Err(e) if e.kind() == io::ErrorKind::NotFound && hint != Hint::Other => continue,
            Err(e) => return Err(e),
        };
        let item = Work::new(&pin)?;
        if policy.classify(path, item.dir) != Class::Source {
            continue;
        }
        if item.regular {
            if hint == Hint::Directory {
                continue;
            }
            if item.id.size > MAX_FILE {
                return Err(invalid("Quelldatei zu groß für die Ghost-Sicht"));
            }
            if hint == Hint::Other {
                untracked += item.id.size;
                if untracked > MAX_UNTRACKED {
                    return Err(invalid("Mehr als 64 MiB unversionierte Ghost-Eingaben"));
                }
            }
        }
        total_names += path.len();
        if total_names > 64 * 1024 * 1024 {
            return Err(invalid("Git-Pfadnamen zu groß für die Ghost-Sicht"));
        }
        work.insert(path.to_owned(), item);
    }
    Ok(work)
}

fn sources(
    root: &Dir,
    repo: &Repo,
    shared: &Path,
    commit: &str,
    work: &BTreeMap<String, Work>,
    cancel: &AtomicBool,
) -> R<Tree> {
    let head = repo.tree(commit, cancel)?;
    let mut batch = repo.batch()?;
    let mut tree = Tree::default();
    for (path, item) in work {
        cancelled(cancel)?;
        let modified = item.modified;
        let perm = item.id.mode & 0o777;
        let entry = if item.dir {
            Entry::Dir { perm, modified }
        } else if item.regular {
            let (prefix, name) = parent(path);
            let dir = directory(root, prefix)?;
            work[prefix].id.check(dir.file())?;
            let file = dir.open_file(name.as_ref(), false, false, false, false)?;
            let bytes = read_checked(file, &item.id, cancel)?;
            let hash = catalog::hash(&bytes);
            // Raw comparison includes CRLF, working-tree encodings, LFS and
            // deliberately hidden changes (assume-unchanged/skip-worktree).
            let blob = match head.get(path) {
                Some(id) if batch.blob(id, cancel)? == bytes => Some(id.clone()),
                _ => {
                    cancelled(cancel)?;
                    catalog::store_changed(shared, &bytes, &hash)?;
                    None
                }
            };
            Entry::Source {
                perm,
                modified,
                size: item.id.size,
                hash,
                blob,
            }
        } else {
            tree.omitted.insert(path.clone());
            continue;
        };
        tree.nodes.insert(path.clone(), entry);
    }
    Ok(tree)
}

#[derive(Default)]
struct Cache {
    // Git batch output is a sequential stream. Do not decompress and
    // verify a large object afresh for every FUSE page. Keep at most one
    // such verified source, never an oversized dependency.
    large: Option<(u64, Arc<Vec<u8>>)>,
    data: VecDeque<(u64, Arc<Vec<u8>>)>,
    bytes: usize,
}

impl Cache {
    fn get(&self, ino: u64) -> Option<Arc<Vec<u8>>> {
        self.large
            .iter()
            .chain(self.data.iter())
            .find(|(i, _)| *i == ino)
            .map(|(_, v)| v.clone())
    }

    fn remember(&mut self, ino: u64, bytes: Vec<u8>) -> Arc<Vec<u8>> {
        let data = Arc::new(bytes);
        if data.capacity() <= CACHE_BYTES {
            while self.data.len() >= CACHE_FILES || self.bytes + data.capacity() > CACHE_BYTES {
                let Some((_, old)) = self.data.pop_front() else {
                    break;
                };
                self.bytes -= old.capacity();
            }
            self.bytes += data.capacity();
            self.data.push_back((ino, data.clone()));
        } else {
            self.large = Some((ino, data.clone()));
        }
        data
    }
}

pub(super) struct Basis {
    root: Dir,
    shared: PathBuf,
    repo: Repo,
    batch: Option<git::Batch>,
    entries: Arc<BTreeMap<String, Attr>>,
    pub(super) exclusions: Arc<Exclusions>,
    origins: Vec<Entry>,
    omitted: BTreeSet<String>,
    cache: Cache,
    /// Package files listed after the opening (`live.rs`).
    live: HashMap<u64, Fingerprint>,
    /// Package directories by their identity at the last listing.
    listed: HashMap<u64, Fingerprint>,
}

impl Basis {
    pub(super) fn capture(
        root: &Path,
        shared: &Path,
        policy: &Policy,
        cancel: &AtomicBool,
    ) -> R<(String, Self)> {
        cancelled(cancel)?;
        let dir = open(root).map_err(stage("Quellvolume"))?;
        let repo = Repo::open(&dir, cancel).map_err(stage("Git-Repository"))?;
        let exclusions = Snapshot::capture(&dir, &repo, policy, cancel).map_err(stage("Regeln"))?;
        let names = repo.scan(policy, cancel).map_err(stage("Git-Dateiliste"))?;
        // Preflight names and the entire untracked budget before storing any
        // bytes. Repeat the inventory under the caller's project lock to catch
        // external changes, including removals and new untracked paths.
        let work = inspect(&dir, policy, &names, cancel).map_err(stage("Arbeitsbaum"))?;
        let sources = sources(&dir, &repo, shared, &names.commit, &work, cancel)
            .map_err(stage("Quellinhalte"))?;
        let packages = packages::capture(&dir, policy, &sources, cancel).map_err(stage("Pakete"))?;
        if repo.scan(policy, cancel)? != names
            || inspect(&dir, policy, &names, cancel)? != work
            || Snapshot::capture(&dir, &repo, policy, cancel)? != exclusions
            || repo.head(cancel)? != names.commit
            || open(root)?.identity()? != dir.identity()?
        {
            return Err(stale());
        }
        cancelled(cancel)?;
        let catalog = Catalog {
            sources,
            packages,
            exclusions,
        };
        let (key, catalog) =
            catalog.persist(shared, dir.identity()?, repo.identity.clone(), names.commit)?;
        cancelled(cancel)?;
        let basis = Self::assemble(dir, shared, repo, catalog, policy).map_err(stage("Katalog"))?;
        Ok((key, basis))
    }

    pub(super) fn resume(root: &Path, shared: &Path, key: &str, policy: &Policy) -> R<Self> {
        let dir = open(root)?;
        let repo = Repo::open(&dir, &NO_CANCEL)?;
        // No HEAD resolution, rescan, or fallback to a new generation.
        let catalog = Catalog::resume(shared, key, &dir.identity()?, &repo.identity)?;
        Self::assemble(dir, shared, repo, catalog, policy)
    }

    fn assemble(
        root: Dir,
        shared: &Path,
        repo: Repo,
        catalog: Catalog,
        policy: &Policy,
    ) -> R<Self> {
        let allowed = packages::link_checker(&catalog.sources, &catalog.packages);
        for (path, item) in &catalog.packages.nodes {
            if matches!(item, Entry::Link { .. }) && !allowed(path) {
                return Err(stale());
            }
        }
        drop(allowed);
        let mut entries = BTreeMap::<String, Attr>::new();
        let mut origins = Vec::new();
        let mut omitted = BTreeSet::new();
        // Ordered source paths (root first), followed by ordered package
        // paths. Identical manifests always yield identical inode numbers.
        for (class, tree) in [
            (Class::Source, catalog.sources),
            (Class::Package, catalog.packages),
        ] {
            omitted.extend(tree.omitted);
            for (path, node) in tree.nodes {
                let ino = origins.len() as u64 + 1;
                if (ino == 1) != path.is_empty()
                    || ino >= (1 << 62)
                    || policy.classify(&path, node.is_dir()) != class
                    || (!path.is_empty()
                        && !entries
                            .get(parent(&path).0)
                            .is_some_and(|e| e.kind == Kind::Dir))
                    || (class == Class::Package && matches!(node, Entry::Source { .. }))
                    || (class == Class::Source
                        && matches!(node, Entry::Package { .. } | Entry::Link { .. }))
                {
                    return Err(stale());
                }
                if entries.insert(path, node.attr(ino)?).is_some() {
                    return Err(stale());
                }
                origins.push(node);
            }
        }
        if !entries.get("").is_some_and(|entry| entry.kind == Kind::Dir)
            || omitted.iter().any(|path| entries.contains_key(path))
        {
            return Err(stale());
        }
        let entries = Arc::new(entries);
        let exclusions = Exclusions::new(catalog.exclusions, Arc::clone(&entries))?;
        // Spawn before mounting, for both new and resumed views. During a
        // FUSE read the caller can be this same process: closing inherited
        // CLOEXEC descriptors in the child can then synchronously request
        // FLUSH from the very server waiting for that child.
        let batch = Some(repo.batch()?);
        Ok(Self {
            root,
            shared: shared.to_owned(),
            repo,
            batch,
            entries,
            exclusions: Arc::new(exclusions),
            origins,
            omitted,
            cache: Cache::default(),
            live: HashMap::new(),
            listed: HashMap::new(),
        })
    }

    pub(super) fn entries(&self) -> &BTreeMap<String, Attr> {
        &self.entries
    }

    pub(super) fn omitted(&self) -> &BTreeSet<String> {
        &self.omitted
    }

    pub(super) fn rule_check(
        &self,
    ) -> impl FnOnce(&Dir, &Path, &[String], &AtomicBool) -> R<()> + use<> {
        let rules = Arc::clone(&self.exclusions);
        let root = self.root.clone();
        let repo = self.repo.clone();
        move |mount, work, paths, cancel| rules.check(&root, &repo, mount, work, paths, cancel)
    }

    // The kernel may serve even a complete mmap from cache. Check the
    // package installation on open as well as on every backing read.
    pub(super) fn check_package(&self, ino: u64, path: &str) -> R<()> {
        if let Some(identity) = self.identity(ino) {
            packages::checked(&self.root, path, identity).map_err(|_| stale())?;
        }
        Ok(())
    }

    // Dependencies are already local, immutable inputs. Read just the
    // requested range and verify the open descriptor and name on both sides.
    pub(super) fn package_range(
        &self,
        ino: u64,
        path: &str,
        start: u64,
        end: u64,
    ) -> R<Option<Vec<u8>>> {
        let Some(identity) = self.identity(ino) else {
            return Ok(None);
        };
        let file = packages::checked(&self.root, path, identity).map_err(|_| stale())?;
        let mut data = vec![0; (end - start) as usize];
        use std::io::{Seek, SeekFrom};
        let mut reader = &file;
        reader.seek(SeekFrom::Start(start))?;
        reader.read_exact(&mut data)?;
        identity.check(&file)?;
        packages::checked(&self.root, path, identity).map_err(|_| stale())?;
        Ok(Some(data))
    }

    pub(super) fn bytes(&mut self, path: &str) -> R<Arc<Vec<u8>>> {
        let attr = self
            .entries
            .get(path)
            .ok_or_else(|| io::Error::from_raw_os_error(libc::ENOENT))?;
        let ino = attr.ino;
        let node = self.origins.get((ino - 1) as usize).ok_or_else(stale)?;
        let bytes = match node {
            Entry::Package { .. } => return Err(stale()),
            Entry::Source {
                hash, blob, size, ..
            } => {
                if let Some(data) = self.cache.get(ino) {
                    return Ok(data);
                }
                if let Some(id) = blob {
                    // A failed frame poisons this stream. Only an explicit
                    // resume may start a fresh one, never a FUSE callback.
                    let mut batch = self.batch.take().ok_or_else(stale)?;
                    let data = batch.blob(id, &NO_CANCEL)?;
                    if catalog::hash(&data) != *hash {
                        return Err(stale());
                    }
                    self.batch = Some(batch);
                    data
                } else {
                    catalog::changed(&self.shared, hash, *size)?
                }
            }
            Entry::Dir { .. } => return Err(io::Error::from_raw_os_error(libc::EISDIR)),
            Entry::Link { .. } => return Err(io::Error::from_raw_os_error(libc::ELOOP)),
        };
        if bytes.len() as u64 != attr.size {
            return Err(stale());
        }
        Ok(self.cache.remember(ino, bytes))
    }
}
