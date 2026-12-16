//! Package directories follow the host. `npm install` replaces package
//! folders and files under new inodes; the catalog of the view's opening
//! then names files that no longer exist. A package directory is read again
//! whenever its own identity (inode, ctime, mtime) changed, and a file that
//! appeared after the opening is read under the identity it had when it was
//! listed. Every access still goes through the confined ancestors
//! (`packages::checked`); nothing here follows a host symlink.
#[cfg(windows)]
use super::super::host::errors as libc;
use super::catalog::Fingerprint;
use super::packages::link_text;
use super::{directory, Basis, Class, Dir, Kind, Policy, MAX_FILE, R};
use std::collections::BTreeMap;
use std::io;
use std::time::SystemTime;

/// Names below a `node_modules` directory the catalog never lists either.
const SKIPPED: [&str; 3] = [".cache", ".vite", ".vite-temp"];

/// One entry of a package directory on the host.
pub(in super::super) struct HostEntry {
    pub(in super::super) kind: Kind,
    pub(in super::super) perm: u32,
    pub(in super::super) size: u64,
    pub(in super::super) modified: SystemTime,
    id: Fingerprint,
}

impl Basis {
    /// The current entries of the package directory `path` (inode `ino`),
    /// or `None` when the directory is unchanged since the last listing.
    /// A directory missing on the host lists as empty.
    pub(in super::super) fn host_listing(
        &mut self,
        ino: u64,
        path: &str,
        policy: &Policy,
        force: bool,
    ) -> R<Option<BTreeMap<String, HostEntry>>> {
        let dir = match directory(&self.root, path) {
            Ok(dir) => dir,
            Err(e) if gone(&e) => {
                self.listed.remove(&ino);
                return Ok(Some(BTreeMap::new()));
            }
            Err(e) => return Err(e),
        };
        let id = Fingerprint::capture(dir.file())?;
        if !force && self.listed.get(&ino) == Some(&id) {
            return Ok(None);
        }
        let modules = path == "node_modules" || path.ends_with("/node_modules");
        let mut entries = BTreeMap::new();
        #[cfg(windows)]
        let mut folded = std::collections::BTreeSet::new();
        for item in dir.list()? {
            let item = item?;
            let Some(name) = item.name.to_str() else {
                continue;
            };
            if modules && SKIPPED.contains(&name) {
                continue;
            }
            if let Some(entry) = host_entry(&dir, path, name, policy)? {
                #[cfg(windows)]
                if !folded.insert(crate::mount::windows_ordinal_key(name)) {
                    return Err(super::invalid("Mehrdeutige Paketnamen"));
                }
                entries.insert(name.to_owned(), entry);
            }
        }
        // A change during the listing is read again on the next access.
        if Fingerprint::capture(dir.file())? == id {
            self.listed.insert(ino, id);
        } else {
            self.listed.remove(&ino);
        }
        Ok(Some(entries))
    }

    /// The host entry `name` of the package directory `path`, if any.
    pub(in super::super) fn host_child(
        &self,
        path: &str,
        name: &str,
        policy: &Policy,
    ) -> R<Option<HostEntry>> {
        match directory(&self.root, path) {
            Ok(dir) => host_entry(&dir, path, name, policy),
            Err(e) if gone(&e) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Whether the file inode `ino` still shows the host file `entry`.
    pub(in super::super) fn shows(&self, ino: u64, entry: &HostEntry) -> bool {
        self.identity(ino) == Some(&entry.id)
    }

    /// Records the identity of a file listed after the view's opening.
    pub(in super::super) fn adopt(&mut self, ino: u64, entry: &HostEntry) {
        if entry.kind == Kind::File {
            self.live.insert(ino, entry.id.clone());
        }
    }

    /// Forgets an inode that left the view.
    pub(in super::super) fn release_live(&mut self, ino: u64) {
        self.live.remove(&ino);
        self.listed.remove(&ino);
    }

    /// Identity of a package file: from the catalog or listed later.
    pub(super) fn identity(&self, ino: u64) -> Option<&Fingerprint> {
        match ino
            .checked_sub(1)
            .and_then(|i| self.origins.get(usize::try_from(i).ok()?))
        {
            Some(super::catalog::Entry::Package { identity, .. }) => Some(identity),
            Some(_) => None,
            None => self.live.get(&ino),
        }
    }
}

fn gone(error: &io::Error) -> bool {
    matches!(
        error.raw_os_error(),
        Some(libc::ENOENT | libc::ENOTDIR | libc::ELOOP)
    ) || error.kind() == io::ErrorKind::NotFound
}

fn join(prefix: &str, name: &str) -> String {
    if prefix.is_empty() {
        name.to_owned()
    } else {
        format!("{prefix}/{name}")
    }
}

/// The entry as the catalog would record it: package class only, no special
/// files, no oversized files, a link only with a readable UTF-8 target.
fn host_entry(dir: &Dir, path: &str, name: &str, policy: &Policy) -> R<Option<HostEntry>> {
    let pin = match dir.entry(name.as_ref()) {
        Ok(pin) => pin,
        Err(e) if gone(&e) => return Ok(None),
        Err(e) => return Err(e),
    };
    let meta = pin.metadata()?;
    let child = join(path, name);
    if policy.classify(&child, meta.is_dir()) != Class::Package {
        return Ok(None);
    }
    let id = Fingerprint::capture(&pin)?;
    let modified = meta.modified()?;
    let link = crate::local_access::classify_open_file(&pin)?.link_like;
    let (kind, perm, size) = if !link && meta.is_dir() {
        (Kind::Dir, 0o755, 0)
    } else if !link && meta.is_file() {
        if meta.len() > MAX_FILE {
            return Ok(None);
        }
        (Kind::File, id.mode & 0o555, id.size)
    } else if link {
        let Some(target) = link_text(&pin, &child)? else {
            return Ok(None);
        };
        if target.is_empty() || target.starts_with('/') {
            return Ok(None);
        }
        let size = target.len() as u64;
        (Kind::Link(target), 0o777, size)
    } else {
        return Ok(None);
    };
    Ok(Some(HostEntry {
        kind,
        perm,
        size,
        modified,
        id,
    }))
}
