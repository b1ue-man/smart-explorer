//! Policy and atomic name operations. Relative names are keys, never
//! arguments to host path APIs. An inode can outlive its last name.
#[cfg(windows)]
use super::super::host::errors as libc;
use super::super::tree;
use super::{err, sql, Attr, Class, Delta, Kind, Node, State, FIRST_PRIVATE, R};
use std::collections::{BTreeSet, HashSet};
use std::time::SystemTime;

fn child_path(parent: &str, name: &str) -> R<String> {
    tree::component(name).map_err(|_| err(libc::EINVAL))?;
    if name.len() > 255 || parent.len() + name.len() + 1 > 4096 {
        return Err(err(libc::ENAMETOOLONG));
    }
    Ok(if parent.is_empty() {
        name.to_owned()
    } else {
        format!("{parent}/{name}")
    })
}

impl State {
    pub(super) fn recover(&mut self, edits: Vec<Node>) -> R<()> {
        let base = self.basis.entries();
        let mut hidden = HashSet::new();
        for path in &self.gone {
            let item = base.get(path).ok_or_else(|| err(libc::EIO))?;
            if path.is_empty()
                || !matches!(
                    self.policy.classify(path, item.kind == Kind::Dir),
                    Class::Source | Class::Scratch
                )
            {
                return Err(err(libc::EIO));
            }
            hidden.insert(path.clone());
        }
        for n in edits {
            let dir = n.kind == Kind::Dir;
            let class = self.policy.classify(&n.path, dir);
            if n.ino == 0
                || n.ino >= self.next
                || !hidden.insert(n.path.clone())
                || !matches!(n.kind, Kind::File | Kind::Dir)
                || !matches!(class, Class::Source | Class::Scratch)
                || self.basis.omitted().contains(&n.path)
                || base.get(&n.path).is_some_and(|a| a.kind != n.kind)
                || n.prefix > n.size
                || n.size > i64::MAX as u64
                || n.perm & !0o777 != 0
                || (!n.moved_from.is_empty()
                    && (dir
                        || class != Class::Source
                        || n.moved_from.iter().any(|p| {
                            !base.get(p).is_some_and(|a| a.kind == Kind::File)
                                || self.policy.classify(p, false) != Class::Source
                        })))
                || (dir && (n.private || n.prefix != 0 || n.origin.is_some()))
            {
                return Err(err(libc::EIO));
            }
            if let Some(path) = n.source() {
                let b = base.get(path).ok_or_else(|| err(libc::EIO))?;
                if b.kind != Kind::File
                    || n.prefix > b.size
                    || self.policy.classify(path, false) != class
                {
                    return Err(err(libc::EIO));
                }
            } else if n.prefix != 0 {
                return Err(err(libc::EIO));
            }
            self.edited.insert(n.ino);
            if self.nodes.insert(n.ino, n).is_some() {
                return Err(err(libc::EIO));
            }
        }
        for (path, a) in base {
            if hidden.contains(path) {
                continue;
            }
            let parent = path.rsplit_once('/').map_or("", |(p, _)| p);
            let parent = base.get(parent).ok_or_else(|| err(libc::EIO))?.ino;
            let n = Node {
                path: path.clone(),
                parent,
                ino: a.ino,
                kind: a.kind.clone(),
                size: a.size,
                modified: a.modified,
                perm: a.perm,
                prefix: if a.kind == Kind::File { a.size } else { 0 },
                origin: None,
                moved_from: BTreeSet::new(),
                fresh_name: false,
                private: false,
                detached: false,
            };
            if a.ino == 0 || a.ino >= FIRST_PRIVATE || self.nodes.insert(a.ino, n).is_some() {
                return Err(err(libc::EIO));
            }
        }
        let root = self.node(1)?;
        if !root.path.is_empty() || root.kind != Kind::Dir || root.parent != 1 {
            return Err(err(libc::EIO));
        }
        for n in self.nodes.values().filter(|n| n.ino != 1) {
            let parent = self.nodes.get(&n.parent).ok_or_else(|| err(libc::EIO))?;
            if parent.kind != Kind::Dir || child_path(&parent.path, n.name())? != n.path {
                return Err(err(libc::EIO));
            }
            if self.edited.contains(&n.ino) {
                self.destination(&parent.path, &n.path, n.kind == Kind::Dir)?;
            }
            if self
                .children
                .entry(n.parent)
                .or_default()
                .insert(n.name().into(), n.ino)
                .is_some()
            {
                return Err(err(libc::EIO));
            }
        }
        Ok(())
    }

    fn directory(&self, ino: u64) -> R<&Node> {
        let n = self.node(ino)?;
        if n.kind != Kind::Dir {
            return Err(err(libc::ENOTDIR));
        }
        Ok(n)
    }

    fn child(&self, parent: u64, name: &str) -> Option<u64> {
        self.children.get(&parent)?.get(name).copied()
    }

    pub(super) fn find(&self, parent: u64, name: &str) -> R<&Node> {
        self.directory(parent)?;
        tree::component(name).map_err(|_| err(libc::EINVAL))?;
        self.node(self.child(parent, name).ok_or_else(|| err(libc::ENOENT))?)
    }

    fn destination(&self, parent: &str, path: &str, dir: bool) -> R<Class> {
        let class = self.policy.classify(path, dir);
        self.writable(class)?;
        if self.basis.omitted().contains(path)
            || (class == Class::Source && self.policy.classify(parent, true) != Class::Source)
        {
            return Err(err(libc::EACCES));
        }
        // This also covers a name hidden by a preceding unlink/rmdir.
        if self
            .basis
            .entries()
            .get(path)
            .is_some_and(|a| (a.kind == Kind::Dir) != dir)
        {
            return Err(err(libc::EOPNOTSUPP));
        }
        Ok(class)
    }

    #[cfg(unix)]
    pub(in super::super) fn lookup(&mut self, parent: u64, name: &str) -> R<Attr> {
        self.refresh(parent, Some(name))?;
        Ok(self.find(parent, name)?.attr())
    }

    pub(in super::super) fn list(&mut self, ino: u64) -> R<Vec<(String, Attr)>> {
        self.refresh(ino, None)?;
        let here = self.directory(ino)?;
        let mut entries = vec![
            (".".into(), here.attr()),
            ("..".into(), self.directory(here.parent)?.attr()),
        ];
        if let Some(names) = self.children.get(&ino) {
            for (name, id) in names {
                entries.push((name.clone(), self.node(*id)?.attr()));
            }
        }
        Ok(entries)
    }

    pub(in super::super) fn create(
        &mut self,
        parent: u64,
        name: &str,
        perm: u32,
        dir: bool,
    ) -> R<Attr> {
        let folder = &self.directory(parent)?.path;
        let path = child_path(folder, name)?;
        self.destination(folder, &path, dir)?;
        if self.child(parent, name).is_some() {
            return Err(err(libc::EEXIST));
        }
        if self.next >= i64::MAX as u64 {
            return Err(err(libc::ENOSPC));
        }
        // A recreated file starts empty, not as a copy. Keep the old source
        // as a comparison target so an identical rewrite needs no blocks.
        let origin = (!dir && self.basis.entries().contains_key(&path)).then(|| path.clone());
        let node = Node {
            ino: self.next,
            parent,
            path,
            kind: if dir { Kind::Dir } else { Kind::File },
            size: 0,
            perm: perm & 0o777,
            modified: SystemTime::now(),
            origin,
            moved_from: BTreeSet::new(),
            fresh_name: true,
            prefix: 0,
            private: false,
            detached: false,
        };
        let attr = node.attr();
        self.commit_names(vec![node], None)?;
        Ok(attr)
    }

    pub(super) fn removable(&self, node: &Node, dir: bool) -> R<()> {
        self.can_edit(node)?;
        match node.kind {
            Kind::Dir if !dir => Err(err(libc::EISDIR)),
            Kind::Dir if self.children.get(&node.ino).is_some_and(|c| !c.is_empty()) => {
                Err(err(libc::ENOTEMPTY))
            }
            Kind::Link(_) => Err(err(libc::EROFS)),
            Kind::File if dir => Err(err(libc::ENOTDIR)),
            _ => Ok(()),
        }
    }

    pub(in super::super) fn remove(&mut self, parent: u64, name: &str, dir: bool) -> R<()> {
        let node = self.find(parent, name)?;
        self.removable(node, dir)?;
        self.commit_names(Vec::new(), Some(node.clone()))
    }

    // Cargo tags a temporary sibling before renaming it to target. Do not
    // classify target* as scratch: real sources may have the same prefix.
    // The only thing allowed to cross this boundary is a new cache marker.
    fn install_cargo_cache(&mut self, mut dir: Node, path: String) -> R<()> {
        const MARKER: &str = "CACHEDIR.TAG";
        const SIGNATURE: &str = "Signature: 8a477f597d28d172789f06886806bc55";
        let tag_id = self
            .children
            .get(&dir.ino)
            .filter(|names| names.len() == 1)
            .and_then(|names| names.get(MARKER))
            .ok_or_else(|| err(libc::EXDEV))?;
        let mut tag = self.node(*tag_id)?.clone();
        let dest = child_path(&path, MARKER)?;
        let base = self.basis.entries();
        if dir.ino < FIRST_PRIVATE
            || tag.ino < FIRST_PRIVATE
            || !dir.fresh_name
            || !tag.fresh_name
            || tag.kind != Kind::File
            || tag.source().is_some()
            || tag.prefix != 0
            || !tag.moved_from.is_empty()
            || tag.size > 4096
            || self.handles.get(&tag.ino).is_some_and(|h| h.writers != 0)
            || base.contains_key(&dir.path)
            || base.contains_key(&tag.path)
            || base.contains_key(&path)
            || base.contains_key(&dest)
            || self.destination(&path, &dest, false)? != Class::Scratch
        {
            return Err(err(libc::EXDEV));
        }
        let bytes = self.read(tag.ino, 0, tag.size as u32)?;
        let mut lines = std::str::from_utf8(&bytes)
            .map_err(|_| err(libc::EXDEV))?
            .lines();
        if lines.next() != Some(SIGNATURE)
            || lines.any(|line| !line.is_empty() && !line.starts_with('#'))
        {
            return Err(err(libc::EXDEV));
        }
        // Same parent, same inodes, no replacement or tombstones. Both
        // names move in the usual single transaction under the state lock.
        dir.path = path;
        tag.path = dest;
        self.commit_names(vec![dir, tag], None)
    }

    pub(in super::super) fn rename(
        &mut self,
        parent: u64,
        name: &str,
        to: u64,
        new_name: &str,
        no_replace: bool,
    ) -> R<()> {
        let mut n = self.find(parent, name)?.clone();
        self.can_edit(&n)?;
        let dir = n.kind == Kind::Dir;
        let folder = &self.directory(to)?.path;
        let path = child_path(folder, new_name)?;
        let class = self.destination(folder, &path, dir)?;
        let old_class = self.policy.classify(&n.path, dir);
        if dir
            && old_class == Class::Source
            && class == Class::Scratch
            && parent == to
            && new_name == "target"
            && name.starts_with(new_name)
            && self.child(to, new_name).is_none()
        {
            return self.install_cargo_cache(n, path);
        }
        if class != old_class || matches!(n.kind, Kind::Link(_)) {
            return Err(err(libc::EXDEV));
        }
        let mut replaced = None;
        if let Some(ino) = self.child(to, new_name) {
            if no_replace {
                return Err(err(libc::EEXIST));
            }
            if ino == n.ino {
                return Ok(());
            }
            let old = self.node(ino)?;
            self.removable(old, dir)?;
            replaced = Some(old.clone());
        }
        if dir {
            if path.starts_with(&format!("{}/", n.path)) {
                return Err(err(libc::EINVAL));
            }
            // Never give a shared subtree a new rule context. A build may
            // promote a wholly private scratch tree (e.g. rustc incremental).
            if n.ino < FIRST_PRIVATE
                || (class != Class::Scratch
                    && self.children.get(&n.ino).is_some_and(|c| !c.is_empty()))
            {
                return Err(err(libc::EOPNOTSUPP));
            }
        } else {
            if class == Class::Source {
                if self.basis.entries().contains_key(&n.path) {
                    n.moved_from.insert(n.path.clone());
                }
                // A later atomic editor save at the destination replaces
                // the inode, but not the obligation to publish that name.
                if let Some(old) = &replaced {
                    n.moved_from.extend(old.moved_from.iter().cloned());
                }
            }
            n.origin = n.source().map(str::to_owned);
        }
        n.parent = to;
        n.path = path;
        let mut moved = vec![n];
        if dir {
            let mut index = 0;
            while index < moved.len() {
                let parent = &moved[index];
                let folder = parent.path.clone();
                if let Some(children) = self.children.get(&parent.ino) {
                    for (name, ino) in children {
                        let mut child = self.node(*ino)?.clone();
                        let dir = child.kind == Kind::Dir;
                        let path = child_path(&folder, name)?;
                        if child.ino < FIRST_PRIVATE
                            || matches!(child.kind, Kind::Link(_))
                            || self.policy.classify(&child.path, dir) != Class::Scratch
                            || self.destination(&folder, &path, dir)? != Class::Scratch
                        {
                            return Err(err(libc::EXDEV));
                        }
                        child.path = path;
                        moved.push(child);
                    }
                }
                index += 1;
            }
        } else if class == Class::Source {
            self.reuse_identical(&mut moved[0])?;
        }
        self.commit_names(moved, replaced)
    }

    fn commit_names(&mut self, moved: Vec<Node>, mut removed: Option<Node>) -> R<()> {
        let mut gone = Vec::new();
        let mut next = self.next;
        let mut reclaim = false;
        let tx = self.delta.db.transaction().map_err(sql)?;
        for node in removed
            .iter()
            .chain(moved.iter().filter_map(|n| self.nodes.get(&n.ino)))
        {
            if self.basis.entries().contains_key(&node.path) {
                tx.execute("INSERT INTO gone VALUES(?1)", [&node.path])
                    .map_err(sql)?;
                gone.push(node.path.clone());
            }
        }
        if let Some(n) = removed.as_mut() {
            if self.handles.contains_key(&n.ino) {
                n.detached = true;
                Delta::save(&tx, n)?;
            } else {
                Delta::forget(&tx, n.ino)?;
                reclaim |= n.private;
            }
        }
        for n in &moved {
            if n.ino == next {
                next += 1;
                tx.execute(
                    "UPDATE info SET next=?1 WHERE id=1",
                    [super::delta::number(next)?],
                )
                .map_err(sql)?;
            }
            if !n.private && self.nodes.get(&n.ino).is_some_and(|old| old.private) {
                tx.execute(
                    "DELETE FROM blocks WHERE ino=?1",
                    [super::delta::number(n.ino)?],
                )
                .map_err(sql)?;
                reclaim = true;
            }
            tx.execute("DELETE FROM gone WHERE path=?1", [&n.path])
                .map_err(sql)?;
            Delta::save(&tx, n)?;
        }
        tx.commit().map_err(sql)?;
        self.next = next;
        self.gone.extend(gone);
        if let Some(n) = removed {
            self.unindex(n.ino);
            if n.detached {
                self.nodes.insert(n.ino, n);
            }
        }
        for mut n in moved {
            // Includes editor replacement and all descendants of a rename,
            // even for private files with no original or moved_from entry.
            if self.nodes.contains_key(&n.ino) {
                n.fresh_name = false;
            }
            self.unindex(n.ino);
            self.gone.remove(&n.path);
            self.children
                .entry(n.parent)
                .or_default()
                .insert(n.name().into(), n.ino);
            self.edited.insert(n.ino);
            self.nodes.insert(n.ino, n);
        }
        if reclaim {
            // Post-commit space reclamation, not another namespace operation.
            // A failed checkpoint can be retried by sync/freeze.
            let _ = self.delta.sync();
        }
        Ok(())
    }

    fn unindex(&mut self, ino: u64) {
        if let Some(old) = self.nodes.remove(&ino) {
            self.edited.remove(&ino);
            if let Some(children) = self.children.get_mut(&old.parent) {
                children.remove(old.name());
                if children.is_empty() {
                    self.children.remove(&old.parent);
                }
            }
        }
    }
}
