//! Immutable, project-shared storage. A view persists just the manifest key.
//! Keep the (potentially large) package inventory shared across source changes.
use super::{exclusions::Snapshot, git, invalid, stale, Attr, Kind, MAX_FILE, R};
use crate::support_dirs as private;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
#[cfg(unix)]
use std::fs::Metadata;
use std::io::{self, Read};
#[cfg(unix)]
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::time::SystemTime;

const MAX_CATALOG: u64 = 128 * 1024 * 1024;
const VERSION: u32 = 2;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Fingerprint {
    device: u64,
    inode: u64,
    changed: (i64, i64),
    modified: (i64, i64),
    pub size: u64,
    pub mode: u32,
}

#[cfg(unix)]
impl From<&Metadata> for Fingerprint {
    fn from(meta: &Metadata) -> Self {
        Self {
            device: meta.dev(),
            inode: meta.ino(),
            changed: (meta.ctime(), meta.ctime_nsec()),
            modified: (meta.mtime(), meta.mtime_nsec()),
            size: meta.len(),
            mode: meta.mode(),
        }
    }
}

impl Fingerprint {
    pub fn capture(file: &File) -> R<Self> {
        #[cfg(unix)]
        return Ok(Self::from(&file.metadata()?));
        #[cfg(windows)]
        {
            let (device, inode, high, changed, modified) = super::super::host::facts(file)?;
            let meta = file.metadata()?;
            Ok(Self {
                device,
                inode,
                changed: (changed, high),
                modified: (modified, 0),
                size: meta.len(),
                mode: if meta.is_dir() { 0o755 } else { 0o644 },
            })
        }
    }

    pub fn check(&self, file: &File) -> R<()> {
        if *self != Self::capture(file)? {
            return Err(stale());
        }
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
pub(super) enum Entry {
    Dir {
        perm: u32,
        modified: SystemTime,
    },
    Source {
        perm: u32,
        modified: SystemTime,
        size: u64,
        hash: String,
        blob: Option<String>,
    },
    Package {
        identity: Fingerprint,
        modified: SystemTime,
    },
    Link {
        target: String,
        modified: SystemTime,
    },
}

impl Entry {
    pub fn is_dir(&self) -> bool {
        matches!(self, Self::Dir { .. })
    }

    pub fn attr(&self, ino: u64) -> R<Attr> {
        let (kind, perm, size, modified) = match self {
            Self::Dir { perm, modified } => (Kind::Dir, *perm, 0, *modified),
            Self::Link { target, modified } => (
                Kind::Link(target.clone()),
                0o777,
                target.len() as u64,
                *modified,
            ),
            Self::Package { identity, modified } => {
                (Kind::File, identity.mode & 0o555, identity.size, *modified)
            }
            Self::Source {
                perm,
                modified,
                size,
                hash,
                blob,
            } => {
                if !key(hash) || blob.as_ref().is_some_and(|id| !git::oid(id)) {
                    return Err(stale());
                }
                (Kind::File, *perm, *size, *modified)
            }
        };
        if size > MAX_FILE || perm & !0o777 != 0 {
            return Err(invalid("Ungültige Ghost-Dateigröße oder Rechte"));
        }
        Ok(Attr {
            ino,
            kind,
            size,
            perm,
            modified,
        })
    }
}

#[derive(Default, Serialize, Deserialize)]
pub(super) struct Tree {
    pub nodes: BTreeMap<String, Entry>,
    pub omitted: BTreeSet<String>,
}

#[derive(Serialize, Deserialize)]
struct Manifest {
    version: u32,
    root: String,
    git: String,
    commit: String,
    packages: String,
    sources: Tree,
    exclusions: Snapshot,
}

pub(super) fn hash(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

fn key(id: &str) -> bool {
    id.len() == 64 && git::oid(id)
}

fn load(folder: &Path, id: &str, limit: u64) -> R<Vec<u8>> {
    if !key(id) {
        return Err(invalid("Ungültiger Schlüssel der Ghost-Grundlage"));
    }
    let file = private::open_private_file(&folder.join(id))?;
    let size = file.metadata()?.len();
    if size > limit {
        return Err(invalid("Ghost-Objekt zu groß"));
    }
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(size as usize)
        .map_err(io::Error::other)?;
    file.take(size + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 != size || hash(&bytes) != id {
        return Err(invalid("Prüfsumme der Ghost-Grundlage stimmt nicht"));
    }
    Ok(bytes)
}

fn save(folder: &Path, id: &str, data: &[u8]) -> R<()> {
    // All callers derive the key from these bytes. An existing but corrupted
    // object is evidence of damage, not permission to repair an old view.
    let path = folder.join(id);
    match private::open_private_file(&path) {
        Ok(file) => {
            if file.metadata()?.len() != data.len() as u64 {
                return Err(stale());
            }
            let mut reader = file.take(data.len() as u64 + 1);
            let mut digest = Sha256::new();
            if io::copy(&mut reader, &mut digest)? != data.len() as u64
                || format!("{:x}", digest.finalize()) != id
            {
                return Err(stale());
            }
            Ok(())
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => private::write_private_atomic(&path, data),
        Err(e) => Err(e),
    }
}

pub(super) fn store_changed(shared: &Path, data: &[u8], id: &str) -> R<()> {
    save(&shared.join("objects"), id, data)
}

pub(super) fn changed(shared: &Path, id: &str, size: u64) -> R<Vec<u8>> {
    match load(&shared.join("objects"), id, size.min(MAX_FILE)) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Err(stale()),
        other => other,
    }
}

fn store_metadata(folder: &Path, value: &impl Serialize) -> R<String> {
    let bytes = serde_json::to_vec(value)?;
    if bytes.len() as u64 > MAX_CATALOG {
        return Err(invalid("Ghost-Katalog zu groß"));
    }
    let id = hash(&bytes);
    save(folder, &id, &bytes)?;
    Ok(id)
}

pub(super) struct Catalog {
    pub sources: Tree,
    pub packages: Tree,
    pub exclusions: Snapshot,
}

impl Catalog {
    pub fn persist(
        self,
        shared: &Path,
        root: String,
        git: String,
        commit: String,
    ) -> R<(String, Self)> {
        let packages = store_metadata(&shared.join("packages"), &self.packages)?;
        let manifest = Manifest {
            version: VERSION,
            root,
            git,
            commit,
            packages,
            sources: self.sources,
            exclusions: self.exclusions,
        };
        let id = store_metadata(&shared.join("manifests"), &manifest)?;
        private::sync_private_dir(shared)?;
        Ok((
            id,
            Self {
                sources: manifest.sources,
                packages: self.packages,
                exclusions: manifest.exclusions,
            },
        ))
    }

    pub fn resume(shared: &Path, id: &str, root: &str, git: &str) -> R<Self> {
        let manifest: Manifest =
            serde_json::from_slice(&load(&shared.join("manifests"), id, MAX_CATALOG)?)?;
        if manifest.version != VERSION
            || manifest.root != root
            || manifest.git != git
            || !git::oid(&manifest.commit)
        {
            return Err(stale());
        }
        let packages = serde_json::from_slice(&load(
            &shared.join("packages"),
            &manifest.packages,
            MAX_CATALOG,
        )?)?;
        Ok(Self {
            sources: manifest.sources,
            packages,
            exclusions: manifest.exclusions,
        })
    }
}
