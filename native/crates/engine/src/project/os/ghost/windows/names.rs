//! Translate drive names to the one spelling owned by the overlay. Junctions
//! inside node_modules are read-only virtual aliases, not OS redirects.
use super::{err, libc, Attr, Kind, State, R};
use crate::mount::windows_ordinal_key as key;
use std::collections::{HashSet, VecDeque};

fn valid(name: &str) -> R<()> {
    super::super::tree::component(name)?;
    let upper = key(name);
    let stem = upper.split('.').next().unwrap_or("").trim_end();
    let port = stem
        .strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"));
    if matches!(stem, "CON" | "CONIN$" | "CONOUT$" | "PRN" | "NUL" | "AUX")
        || port.is_some_and(|s| s.chars().count() == 1 && "0123456789¹²³".contains(s))
        || name.chars().any(|c| c < ' ' || "*?\"<>|".contains(c))
        || name.encode_utf16().count() > 255
    {
        return Err(err(libc::EINVAL));
    }
    Ok(())
}

impl State {
    pub(in super::super) fn private_cache(&self) -> bool {
        self.policy.classify(".cache", true) == super::Class::Scratch
    }

    pub(super) fn validate_names(&self) -> R<()> {
        let mut folded = HashSet::new();
        for path in self
            .basis
            .entries()
            .keys()
            .chain(self.basis.omitted().iter())
            .filter(|p| !p.is_empty())
        {
            let leaf = path.rsplit('/').next().ok_or_else(|| err(libc::EINVAL))?;
            valid(leaf)?;
            if leaf.eq_ignore_ascii_case(".gitignore") && leaf != ".gitignore" {
                return Err(err(libc::EINVAL));
            }
            if !folded.insert(key(path)) {
                return Err(err(libc::EEXIST));
            }
        }
        Ok(())
    }

    fn known(&self, parent: u64, requested: &str) -> Option<String> {
        let children = self.children.get(&parent)?;
        if children.contains_key(requested) {
            return Some(requested.into());
        }
        let wanted = key(requested);
        children.keys().find(|n| key(n) == wanted).cloned()
    }

    pub(super) fn actual(&mut self, parent: u64, requested: &str) -> R<Option<String>> {
        valid(requested)?;
        let known = self.known(parent, requested);
        // No known name: force a fresh listing even when NTFS coalesces
        // directory timestamp changes. A hit checks just the named file.
        self.refresh(parent, known.as_deref())?;
        Ok(self.known(parent, requested))
    }

    pub(in super::super) fn link_target(&mut self, ino: u64) -> R<Attr> {
        let path = self.node(ino)?.path.replace('/', r"\");
        let (_, _, target) = self.resolve(&path, true)?;
        target.ok_or_else(|| err(libc::ENOENT))
    }

    // Only the last component may be absent. Return the parent, canonical
    // spelling, and existing inode; never resolve a raw name against the OS.
    pub(in super::super) fn resolve(
        &mut self,
        path: &str,
        follow: bool,
    ) -> R<(u64, String, Option<Attr>)> {
        let mut parts: VecDeque<String> = path
            .split('\\')
            .filter(|s| !s.is_empty())
            .map(String::from)
            .collect();
        let mut parent = 1;
        let mut links = 0;
        while let Some(name) = parts.pop_front() {
            if name == "." && links > 0 {
                continue;
            }
            if name == ".." && links > 0 && parent != 1 {
                parent = self.node(parent)?.parent;
                continue;
            }
            let Some(actual) = self.actual(parent, &name)? else {
                if !parts.is_empty() || links > 0 {
                    return Err(err(libc::ENOENT));
                }
                // One spelling for new control files: check_names must not miss
                // a rule in a previously empty directory.
                let name = if name.eq_ignore_ascii_case(".gitignore") {
                    String::from(".gitignore")
                } else {
                    name
                };
                let dir = &self.node(parent)?.path;
                let path = if dir.is_empty() {
                    name.clone()
                } else {
                    format!("{dir}/{name}")
                };
                let folded = key(&path);
                if self
                    .gone
                    .iter()
                    .chain(self.basis.omitted().iter())
                    .any(|p| key(p) == folded && *p != path)
                    || name.contains('~')
                        && name
                            .split('~')
                            .skip(1)
                            .any(|p| p.starts_with(|c: char| c.is_ascii_digit()))
                    || (name.eq_ignore_ascii_case("node_modules") && name != "node_modules")
                {
                    return Err(err(libc::EACCES));
                }
                return Ok((parent, name, None));
            };
            let attr = self.find(parent, &actual)?.attr();
            if let Kind::Link(target) = &attr.kind {
                links += 1;
                if !follow || links > 40 || !self.link_allowed(attr.ino) {
                    return Err(err(libc::EACCES));
                }
                for item in target.split('/').rev().filter(|s| !s.is_empty()) {
                    parts.push_front(item.to_string());
                }
                continue;
            }
            if parts.is_empty() {
                return Ok((parent, actual, Some(attr)));
            }
            if attr.kind != Kind::Dir {
                return Err(err(libc::ENOTDIR));
            }
            parent = attr.ino;
        }
        Ok((parent, String::new(), Some(self.attr(parent)?)))
    }

    pub(in super::super) fn mutable_dir(&mut self, ino: u64, acquire: bool) -> R<()> {
        if acquire {
            self.can_edit(self.node(ino)?)?;
            self.directory_writers += 1;
        } else {
            self.directory_writers = self
                .directory_writers
                .checked_sub(1)
                .ok_or_else(|| err(libc::EBADF))?;
        }
        Ok(())
    }

    pub(in super::super) fn unlink(&mut self, ino: u64, commit: bool) -> R<()> {
        // Second Cleanup of the same deleted inode is idempotent. IDs are
        // never recycled; never look the old name up to perform this check.
        if commit && self.nodes.get(&ino).is_none_or(|n| n.detached) {
            return Ok(());
        }
        let n = self.node(ino)?;
        if ino == 1 || n.detached {
            return Err(err(libc::EACCES));
        }
        let dir = n.kind == Kind::Dir;
        self.removable(n, dir)?;
        let (parent, name) = (n.parent, n.name().to_owned());
        if commit {
            self.remove(parent, &name, dir)?
        }
        Ok(())
    }

    pub(in super::super) fn move_to(&mut self, ino: u64, path: &str, replace: bool) -> R<()> {
        let (to, new_name, old) = self.resolve(path, false)?;
        if new_name.is_empty() || old.is_some_and(|a| a.ino == ino) {
            return Err(err(libc::EEXIST));
        }
        let n = self.node(ino)?;
        if ino == 1 || n.detached {
            return Err(err(libc::EACCES));
        }
        let (parent, name) = (n.parent, n.name().to_owned());
        self.rename(parent, &name, to, &new_name, !replace)
    }
}
