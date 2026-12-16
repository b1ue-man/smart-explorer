//! Package files are not source snapshots. Record identities, never import their
//! contents. Link resolution is against the *virtual* catalog, not the host.
use super::catalog::{Entry, Fingerprint, Tree};
use super::{
    cancelled, directory, invalid, parent, stale, Class, Dir, Policy, MAX_DEPTH, MAX_FILE, R,
};
use std::fs::File;
use std::io;
#[cfg(unix)]
use std::os::fd::AsRawFd;
use std::sync::atomic::AtomicBool;

const MAX_ENTRIES: usize = 500_000;
const MAX_NAMES: usize = 64 * 1024 * 1024;

pub(super) fn capture(root: &Dir, policy: &Policy, sources: &Tree, cancel: &AtomicBool) -> R<Tree> {
    let mut scan = Scan {
        tree: Tree::default(),
        cancel,
        policy,
        count: 0,
        names: 0,
    };
    for (path, entry) in &sources.nodes {
        if !entry.is_dir() {
            continue;
        }
        cancelled(cancel)?;
        let name = join(path, "node_modules");
        if policy.classify(&name, true) != Class::Package {
            continue;
        }
        let dir = directory(root, path)?;
        match dir.entry("node_modules".as_ref()) {
            Ok(pin) => scan.add(&dir, name, pin)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
    }

    // Wait until all workspaces have been seen. A .bin link can pass through
    // another internal package link, including a pnpm package directory.
    let mut omitted = Vec::new();
    let allowed = link_checker(sources, &scan.tree);
    for (path, entry) in &scan.tree.nodes {
        if matches!(entry, Entry::Link { .. }) {
            cancelled(cancel)?;
            if !allowed(path) {
                omitted.push(path.to_owned());
            }
        }
    }
    drop(allowed);
    for path in omitted {
        scan.tree.nodes.remove(&path);
        scan.tree.omitted.insert(path);
    }
    Ok(scan.tree)
}

fn join(prefix: &str, name: &str) -> String {
    if prefix.is_empty() {
        name.to_owned()
    } else {
        format!("{prefix}/{name}")
    }
}

struct Scan<'a> {
    tree: Tree,
    cancel: &'a AtomicBool,
    policy: &'a Policy,
    count: usize,
    names: usize,
}

impl Scan<'_> {
    fn add(&mut self, dir: &Dir, path: String, pin: File) -> R<()> {
        self.count += 1;
        self.names += path.len();
        if self.count > MAX_ENTRIES
            || path.len() > 4096
            || self.names > MAX_NAMES
            || path.split('/').count() > MAX_DEPTH
        {
            return Err(invalid(
                "Paketbaum zu groß oder zu tief für eine Ghost-Sicht",
            ));
        }
        let meta = pin.metadata()?;
        let modified = meta.modified()?;
        let identity = Fingerprint::capture(&pin)?;
        let (_, name) = parent(&path);
        let link = crate::local_access::classify_open_file(&pin)?.link_like;
        let item = if !link && meta.is_dir() {
            let child = dir.child(name.as_ref())?;
            identity.check(child.file())?;
            let modules = name == "node_modules";
            for item in child.list()? {
                cancelled(self.cancel)?;
                let item = item?;
                let part = item
                    .name
                    .to_str()
                    .ok_or_else(|| invalid("Paketname ist kein UTF-8"))?;
                if modules && matches!(part, ".cache" | ".vite" | ".vite-temp") {
                    continue;
                }
                let next = join(&path, part);
                if self.policy.classify(&next, true) != Class::Package {
                    continue;
                }
                let entry = child.entry(&item.name)?;
                self.add(&child, next, entry)?;
            }
            identity.check(child.file())?;
            // FUSE needs writable parents for private scratch children. The
            // namespace policy, not mode alone, forbids changing package data.
            Entry::Dir {
                perm: 0o755,
                modified,
            }
        } else if self.policy.classify(&path, false) != Class::Package {
            return Ok(());
        } else if !link && meta.is_file() {
            if meta.len() > MAX_FILE {
                return Err(invalid("Paketdatei zu groß für eine Ghost-Sicht"));
            }
            Entry::Package { identity, modified }
        } else if link {
            let Some(target) = link_text(&pin, &path)? else {
                self.tree.omitted.insert(path);
                return Ok(());
            };
            identity.check(&pin)?;
            Entry::Link { target, modified }
        } else {
            self.tree.omitted.insert(path);
            return Ok(());
        };
        self.tree.nodes.insert(path, item);
        Ok(())
    }
}

#[cfg(windows)]
pub(super) use super::super::host::link_text;

#[cfg(unix)]
pub(super) fn link_text(pin: &File, _: &str) -> R<Option<String>> {
    let mut bytes = vec![0u8; 4096];
    // SAFETY: pin is the held O_PATH | O_NOFOLLOW symlink itself. Linux's
    // empty path reads that inode, never a replaceable name or its target.
    let n = unsafe {
        libc::readlinkat(
            pin.as_raw_fd(),
            c"".as_ptr(),
            bytes.as_mut_ptr().cast(),
            bytes.len(),
        )
    };
    if n < 0 {
        return Err(io::Error::last_os_error());
    }
    if n == 0 || n as usize >= bytes.len() {
        return Ok(None);
    }
    bytes.truncate(n as usize);
    Ok(String::from_utf8(bytes).ok())
}

/// What a virtual path names, for [`allowed_by`].
pub(in super::super) enum Step {
    Link(String),
    Dir,
    Other,
}

pub(super) fn link_checker<'a>(
    sources: &'a Tree,
    packages: &'a Tree,
) -> impl Fn(&str) -> bool + 'a {
    #[cfg(windows)]
    let folded: std::collections::HashMap<_, _> = sources
        .nodes
        .iter()
        .chain(&packages.nodes)
        .map(|(name, item)| (crate::mount::windows_ordinal_key(name), item))
        .collect();
    move |path| {
        allowed_by(path, |next| {
            #[cfg(windows)]
            let entry = folded
                .get(&crate::mount::windows_ordinal_key(next))
                .copied();
            #[cfg(unix)]
            let entry = packages.nodes.get(next).or_else(|| sources.nodes.get(next));
            match entry {
                Some(Entry::Link { target, .. }) => Some(Step::Link(target.clone())),
                Some(entry) if entry.is_dir() => Some(Step::Dir),
                Some(_) => Some(Step::Other),
                None => None,
            }
        })
    }
}

/// Whether the link at `path` resolves inside the view, expanding every link
/// on the way through `node` (what a virtual path names).
pub(in super::super) fn allowed_by(path: &str, mut node: impl FnMut(&str) -> Option<Step>) -> bool {
    let mut remaining: Vec<String> = path.split('/').rev().map(str::to_owned).collect();
    let mut prefix = String::new();
    let mut links = 0;
    let mut is_dir = true;
    // Resolve '..' *after* expanding preceding symlinks. Lexically removing
    // components first would accept escapes through a short directory link.
    for _ in 0..1024 {
        let Some(part) = remaining.pop() else {
            return true;
        };
        if !is_dir {
            return false;
        }
        match part.as_str() {
            "." | "" => continue,
            ".." => {
                if prefix.is_empty() {
                    return false;
                }
                prefix.truncate(prefix.rfind('/').unwrap_or(0));
            }
            _ => {
                let next = join(&prefix, &part);
                match node(&next) {
                    Some(Step::Link(target)) => {
                        links += 1;
                        if links > 40 || target.is_empty() || target.starts_with('/') {
                            return false;
                        }
                        remaining.extend(target.split('/').rev().map(str::to_owned));
                    }
                    Some(step) => {
                        is_dir = matches!(step, Step::Dir);
                        prefix = next;
                    }
                    None => return false,
                }
            }
        }
    }
    false
}

// Re-open through every confined ancestor even on a userspace cache hit.
// This also rechecks ordinary host read access and rejects replaced parents,
// mount crossings, symlinks, special files and in-place changes.
pub(super) fn checked(root: &Dir, path: &str, expected: &Fingerprint) -> R<File> {
    let (prefix, name) = parent(path);
    let file = directory(root, prefix)?.open_file(name.as_ref(), false, false, false, false)?;
    let meta = file.metadata()?;
    if !meta.is_file() {
        return Err(stale());
    }
    expected.check(&file)?;
    Ok(file)
}
