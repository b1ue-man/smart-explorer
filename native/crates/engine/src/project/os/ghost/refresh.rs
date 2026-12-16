//! Package directories of a view follow the host (`basis/live.rs`). A lookup
//! or listing in a package directory first brings its children up to date:
//! an entry the host replaced gets a new inode, a removed one leaves the
//! namespace, a new one appears. Private and scratch nodes of the view are
//! never touched; an open inode only loses its name. Links are checked
//! against the current namespace when they are followed (`link_allowed`).
use super::super::basis::{allowed_by, HostEntry, Step};
use super::{Class, Kind, Node, State, R};
use std::collections::{BTreeMap, BTreeSet};

/// First inode of entries listed after the opening. Catalog inodes stay below
/// `FIRST_PRIVATE`, new private inodes count up from it.
pub(super) const FIRST_LIVE: u64 = 3 << 61;

impl State {
    /// An unchanged package node of the basis or of a later listing.
    fn is_package(&self, n: &Node) -> bool {
        !n.private
            && !n.detached
            && !self.edited.contains(&n.ino)
            && self.policy.classify(&n.path, n.kind == Kind::Dir) == Class::Package
    }

    /// Brings package directory `ino` up to date with the host: all of it
    /// when it changed, otherwise only the file `name`.
    pub(super) fn refresh(&mut self, ino: u64, name: Option<&str>) -> R<()> {
        let Some(dir) = self.nodes.get(&ino) else {
            return Ok(());
        };
        if dir.kind != Kind::Dir || !self.is_package(dir) || !self.refreshing.insert(ino) {
            return Ok(());
        }
        let path = dir.path.clone();
        let result =
            match self
                .basis
                .host_listing(ino, &path, &self.policy, cfg!(windows) && name.is_none())
            {
                Ok(Some(host)) => self.apply(ino, &path, host),
                Ok(None) => name.map_or(Ok(()), |name| self.refresh_file(ino, &path, name)),
                Err(e) => Err(e),
            };
        self.refreshing.remove(&ino);
        result
    }

    /// A file changed in place leaves its directory's identity unchanged.
    fn refresh_file(&mut self, parent: u64, path: &str, name: &str) -> R<()> {
        let Some(id) = self
            .children
            .get(&parent)
            .and_then(|c| c.get(name))
            .copied()
        else {
            return Ok(());
        };
        let node = self.node(id)?;
        if node.kind != Kind::File || !self.is_package(node) {
            return Ok(());
        }
        let entry = self.basis.host_child(path, name, &self.policy)?;
        if entry
            .as_ref()
            .is_some_and(|e| e.kind == Kind::File && self.basis.shows(id, e))
        {
            return Ok(());
        }
        if self.drop_tree(id) {
            if let Some(entry) = entry.filter(|e| !matches!(e.kind, Kind::Link(_))) {
                self.add(parent, path, name, entry);
            }
            self.changed += 1;
        }
        Ok(())
    }

    fn apply(&mut self, parent: u64, path: &str, host: BTreeMap<String, HostEntry>) -> R<()> {
        let current: Vec<(String, u64)> = self
            .children
            .get(&parent)
            .map(|c| c.iter().map(|(n, i)| (n.clone(), *i)).collect())
            .unwrap_or_default();
        let mut changed = false;
        for (name, id) in current {
            let node = self.node(id)?;
            if !self.is_package(node) {
                continue;
            }
            let keep = host
                .get(&name)
                .is_some_and(|e| match (&node.kind, &e.kind) {
                    (Kind::Dir, Kind::Dir) => true,
                    (Kind::File, Kind::File) => self.basis.shows(id, e),
                    (Kind::Link(old), Kind::Link(new)) => old == new,
                    _ => false,
                });
            if !keep && self.drop_tree(id) {
                changed = true;
            }
        }
        let mut links = Vec::new();
        for (name, entry) in host {
            if self
                .children
                .get(&parent)
                .is_some_and(|c| c.contains_key(&name))
            {
                continue;
            }
            let link = matches!(entry.kind, Kind::Link(_));
            let ino = self.add(parent, path, &name, entry);
            if link {
                links.push(ino);
            }
            changed = true;
        }
        // As at the opening (`packages::allowed`), a link that leaves the view
        // is omitted, not shown: checked once every new name is in place.
        for ino in links {
            let link_path = self.nodes.get(&ino).map(|n| n.path.clone());
            if let Some(link_path) = link_path {
                if !allowed_by(&link_path, |next| self.step(next)) {
                    self.drop_tree(ino);
                }
            }
        }
        if changed {
            self.changed += 1;
        }
        Ok(())
    }

    fn add(&mut self, parent: u64, folder: &str, name: &str, entry: HostEntry) -> u64 {
        let ino = self.live_next;
        self.live_next += 1;
        let path = if folder.is_empty() {
            name.to_owned()
        } else {
            format!("{folder}/{name}")
        };
        self.basis.adopt(ino, &entry);
        let node = Node {
            ino,
            parent,
            path,
            prefix: if entry.kind == Kind::File {
                entry.size
            } else {
                0
            },
            kind: entry.kind,
            perm: entry.perm,
            size: entry.size,
            modified: entry.modified,
            origin: None,
            moved_from: BTreeSet::new(),
            fresh_name: false,
            private: false,
            detached: false,
        };
        self.children
            .entry(parent)
            .or_default()
            .insert(name.to_owned(), ino);
        self.nodes.insert(ino, node);
        ino
    }

    /// Removes the names of a package node and everything below it; an open
    /// inode stays readable until its last release. Refused (`false`) when the
    /// subtree holds a node of the view itself.
    fn drop_tree(&mut self, root: u64) -> bool {
        let mut all = Vec::new();
        let mut stack = vec![root];
        while let Some(ino) = stack.pop() {
            if let Some(children) = self.children.get(&ino) {
                stack.extend(children.values().copied());
            }
            all.push(ino);
        }
        if all
            .iter()
            .any(|ino| self.nodes.get(ino).is_some_and(|n| !self.is_package(n)))
        {
            return false;
        }
        for ino in all {
            self.children.remove(&ino);
            self.link_checked.remove(&ino);
            let Some(node) = self.nodes.get_mut(&ino) else {
                continue;
            };
            let (parent, name) = (node.parent, node.name().to_owned());
            if self.handles.contains_key(&ino) {
                node.detached = true;
            } else {
                self.nodes.remove(&ino);
                self.basis.release_live(ino);
            }
            if let Some(children) = self.children.get_mut(&parent) {
                if children.get(&name) == Some(&ino) {
                    children.remove(&name);
                }
            }
        }
        true
    }

    /// Whether the link `ino` may be followed: it still resolves inside the
    /// view after every change of the namespace since the opening.
    pub(in super::super) fn link_allowed(&mut self, ino: u64) -> bool {
        if self.changed == 0 && ino < FIRST_LIVE {
            // Checked by the basis against the catalog at the opening.
            return true;
        }
        if self.link_checked.get(&ino) == Some(&self.changed) {
            return true;
        }
        let Some(node) = self.nodes.get(&ino).filter(|n| !n.detached) else {
            return false;
        };
        let path = node.path.clone();
        let allowed = allowed_by(&path, |next| self.step(next));
        if allowed {
            self.link_checked.insert(ino, self.changed);
        }
        allowed
    }

    #[cfg(unix)]
    /// Whether `ino` is a link listed after the opening.
    pub(in super::super) fn live_link(&self, ino: u64) -> bool {
        ino >= FIRST_LIVE
            && self
                .nodes
                .get(&ino)
                .is_some_and(|n| matches!(n.kind, Kind::Link(_)))
    }

    /// What the virtual path `path` names, refreshing package directories on
    /// the way as a lookup would.
    fn step(&mut self, path: &str) -> Option<Step> {
        let mut ino = 1;
        for part in path.split('/') {
            #[cfg(windows)]
            let name = self.actual(ino, part).ok()??;
            #[cfg(windows)]
            let part = name.as_str();
            #[cfg(unix)]
            self.refresh(ino, Some(part)).ok()?;
            ino = self.children.get(&ino)?.get(part).copied()?;
        }
        Some(match &self.nodes.get(&ino)?.kind {
            Kind::Link(target) => Step::Link(target.clone()),
            Kind::Dir => Step::Dir,
            Kind::File => Step::Other,
        })
    }
}
