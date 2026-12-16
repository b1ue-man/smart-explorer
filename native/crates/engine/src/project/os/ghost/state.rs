//! Mutable half of one mounted generation. State is serialized by the
//! mount's mutex; no filesystem callback holds a separate copy of a node.
#[cfg(windows)]
use super::host::errors as libc;
use super::{basis::Basis, Attr, Class, Kind, Policy};
use refresh::FIRST_LIVE;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io;
use std::path::Path;
use std::time::SystemTime;

#[path = "delta.rs"]
mod delta;
#[cfg(windows)]
#[path = "windows/names.rs"]
mod names;
#[path = "namespace.rs"]
mod namespace;
#[path = "nodes.rs"]
mod nodes;
#[path = "refresh.rs"]
mod refresh;

use delta::{sql, Delta};

type R<T> = io::Result<T>;
const FIRST_PRIVATE: u64 = 1 << 62;

fn err(code: i32) -> io::Error {
    io::Error::from_raw_os_error(code)
}

#[derive(Clone, Serialize, Deserialize)]
struct Node {
    ino: u64,
    parent: u64,
    path: String,
    kind: Kind,
    perm: u32,
    size: u64,
    #[serde(with = "stamp")]
    modified: SystemTime,
    // Only the first prefix bytes may still come from the basis. Truncating
    // and growing again must not expose the old tail through a sparse hole.
    prefix: u64,
    // None on an original inode means its *own* name (until first rename).
    // New inodes have no implicit origin.
    origin: Option<String>,
    // Independent of the backing bytes: identical replacements and
    // compaction must not erase the publication dependency of a rename.
    moved_from: BTreeSet<String>,
    // Evidence only for atomic cache initialization. A recovered or
    // renamed inode cannot prove direct creation under its current name.
    #[serde(skip)]
    fresh_name: bool,
    private: bool,
    detached: bool,
}

// SystemTime's standard serde representation cannot encode pre-epoch mtimes.
mod stamp {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    pub fn serialize<S: Serializer>(t: &SystemTime, s: S) -> Result<S::Ok, S::Error> {
        match t.duration_since(UNIX_EPOCH) {
            Ok(d) => (false, d),
            Err(e) => (true, e.duration()),
        }
        .serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<SystemTime, D::Error> {
        let (negative, delta) = <(bool, Duration)>::deserialize(d)?;
        if negative {
            UNIX_EPOCH.checked_sub(delta)
        } else {
            UNIX_EPOCH.checked_add(delta)
        }
        .ok_or_else(|| serde::de::Error::custom("invalid mtime"))
    }
}

impl Node {
    fn attr(&self) -> Attr {
        Attr {
            ino: self.ino,
            kind: self.kind.clone(),
            size: self.size,
            perm: self.perm,
            modified: self.modified,
        }
    }

    fn source(&self) -> Option<&str> {
        self.origin.as_deref().or_else(|| {
            (self.ino < FIRST_PRIVATE && self.kind == Kind::File).then_some(self.path.as_str())
        })
    }

    fn regular(&self) -> R<()> {
        match self.kind {
            Kind::Dir => Err(err(libc::EISDIR)),
            Kind::Link(_) => Err(err(libc::ELOOP)),
            Kind::File => Ok(()),
        }
    }

    fn name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or("")
    }
}

#[derive(Default)]
struct Handles {
    readers: usize,
    writers: usize,
}

pub(super) struct State {
    basis: Basis,
    policy: Policy,
    delta: Delta,
    // This index is RAM only. Readdir visits just the immediate children.
    nodes: HashMap<u64, Node>,
    children: HashMap<u64, BTreeMap<String, u64>>,
    edited: HashSet<u64>,
    gone: BTreeSet<String>,
    next: u64,
    handles: HashMap<u64, Handles>,
    frozen: bool,
    #[cfg(windows)]
    directory_writers: usize,
    #[cfg(windows)]
    pub(super) fault: Option<String>,
    // Package entries that follow the host (`refresh.rs`), RAM only.
    live_next: u64,
    /// Counts namespace changes by the host since the opening.
    changed: u64,
    /// Links checked at `changed`.
    link_checked: HashMap<u64, u64>,
    /// Directories whose refresh is running (no re-entry).
    refreshing: HashSet<u64>,
}

impl State {
    pub(super) fn open(home: &Path, basis: Basis, policy: Policy, fresh: bool) -> R<Self> {
        let (delta, recovered) = Delta::open(home, fresh)?;
        let mut state = Self {
            nodes: HashMap::with_capacity(basis.entries().len()),
            children: HashMap::new(),
            basis,
            policy,
            delta,
            edited: HashSet::new(),
            gone: recovered.tombstones,
            next: recovered.next,
            handles: HashMap::new(),
            frozen: false,
            #[cfg(windows)]
            directory_writers: 0,
            #[cfg(windows)]
            fault: None,
            live_next: FIRST_LIVE,
            changed: 0,
            link_checked: HashMap::new(),
            refreshing: HashSet::new(),
        };
        state.recover(recovered.nodes)?;
        #[cfg(windows)]
        state.validate_names()?;
        Ok(state)
    }

    pub(super) fn basis(&mut self) -> &mut Basis {
        &mut self.basis
    }

    pub(super) fn deleted(&self, path: &str) -> bool {
        // A tombstone is cleared in the same transaction that installs
        // a new name. Never infer one from a lookup, a scan or an I/O error.
        self.gone.contains(path)
            && self
                .basis
                .entries()
                .get(path)
                .is_some_and(|a| a.kind == Kind::File)
            && self.policy.classify(path, false) == Class::Source
    }

    pub(super) fn moves(&self) -> BTreeMap<String, BTreeSet<String>> {
        let mut moves = BTreeMap::<String, BTreeSet<String>>::new();
        for n in self.edited.iter().filter_map(|ino| self.nodes.get(ino)) {
            if n.detached || n.moved_from.is_empty() {
                continue;
            }
            for source in &n.moved_from {
                if self.deleted(source) {
                    moves
                        .entry(source.clone())
                        .or_default()
                        .insert(n.path.clone());
                }
            }
        }
        moves
    }

    pub(super) fn changes(&self) -> Vec<String> {
        let mut paths: Vec<_> = self
            .gone
            .iter()
            .filter(|p| self.deleted(p))
            .cloned()
            .collect();
        for id in &self.edited {
            let Some(n) = self.nodes.get(id) else {
                continue;
            };
            if n.detached
                || n.kind != Kind::File
                || self.policy.classify(&n.path, false) != Class::Source
            {
                continue;
            }
            if n.moved_from.is_empty()
                && self.basis.entries().get(&n.path).is_some_and(|base| {
                    base.kind == Kind::File
                        && base.perm == n.perm
                        && base.size == n.size
                        && !n.private
                        && (n.size == 0
                            || (n.prefix == n.size && n.source() == Some(n.path.as_str())))
                })
            {
                continue;
            }
            paths.push(n.path.clone());
        }
        paths.sort_unstable();
        paths
    }

    pub(super) fn freeze(&mut self) -> R<()> {
        #[cfg(windows)]
        if let Some(reason) = &self.fault {
            return Err(io::Error::other(format!(
                "Ghost: Fehler beim Schließen: {reason}"
            )));
        }
        #[cfg(windows)]
        if self.directory_writers != 0 {
            return Err(err(libc::EBUSY));
        }
        if self.handles.values().any(|h| h.writers != 0) {
            return Err(err(libc::EBUSY));
        }
        self.delta.sync()?;
        self.frozen = true;
        Ok(())
    }

    pub(super) fn thaw(&mut self) {
        self.frozen = false;
    }

    fn writable(&self, class: Class) -> R<()> {
        if self.frozen || class == Class::Package {
            return Err(err(libc::EROFS));
        }
        if class == Class::Deny {
            return Err(err(libc::EACCES));
        }
        Ok(())
    }

    fn can_edit(&self, node: &Node) -> R<()> {
        self.writable(self.policy.classify(&node.path, node.kind == Kind::Dir))
    }

    fn node(&self, ino: u64) -> R<&Node> {
        self.nodes.get(&ino).ok_or_else(|| err(libc::ESTALE))
    }

    pub(super) fn attr(&mut self, ino: u64) -> R<Attr> {
        Ok(self.node(ino)?.attr())
    }

    pub(super) fn acquire(&mut self, ino: u64, writable: bool, truncate: bool) -> R<()> {
        let node = self.node(ino)?;
        node.regular()?;
        self.basis.check_package(ino, &node.path)?;
        if writable {
            self.can_edit(node)?;
        } else if truncate {
            return Err(err(libc::EACCES));
        }
        if truncate {
            self.setattr(ino, None, Some(0), None)?;
        }
        let handles = self.handles.entry(ino).or_default();
        if writable {
            handles.writers += 1;
        } else {
            handles.readers += 1;
        }
        Ok(())
    }

    pub(super) fn release(&mut self, ino: u64, writable: bool) -> R<()> {
        let h = self.handles.get_mut(&ino).ok_or_else(|| err(libc::EBADF))?;
        let n = if writable {
            &mut h.writers
        } else {
            &mut h.readers
        };
        *n = n.checked_sub(1).ok_or_else(|| err(libc::EBADF))?;
        let last_writer = writable && h.writers == 0;
        if h.writers == 0 && h.readers == 0 {
            self.handles.remove(&ino);
            if self.node(ino)?.detached {
                let reclaim = self.node(ino)?.private;
                self.nodes.remove(&ino);
                self.basis.release_live(ino);
                let tx = self.delta.db.transaction().map_err(sql)?;
                Delta::forget(&tx, ino)?;
                tx.commit().map_err(sql)?;
                if reclaim {
                    self.delta.sync()?;
                }
                return Ok(());
            }
        }
        if last_writer {
            self.compact(ino)?;
        }
        Ok(())
    }

    pub(super) fn sync(&mut self, ino: u64) -> R<()> {
        self.node(ino)?;
        self.delta.sync()
    }
}
