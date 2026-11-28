//! Ignore files of a host content search (`content_search_ignore_v1`), as
//! git reads them, within the session's read limits: a file is read only
//! where the session may read it on this host. A local folder or file is
//! read only through a local export of the session that holds it (its
//! virtual path resolved with the session's rights, opened as a regular file
//! relative to held folders, never in the host's own storage), so the
//! folders between the export root and the search root count, and those
//! above the export root up to the top as far as another export of the
//! session holds them (the first that none holds ends the way up); a
//! `.git` file's repository (`gitdir:`, `commondir`, `info/exclude`) counts
//! where an export holds it. An exported connection reads its folders
//! between its root and the search root through its own backend, never
//! above its root (`remote_ignores`). `core.excludesFile` is the host's
//! (the search runs here; not in the host's own storage).
use super::{tree::RemoteIgnores, Shared};
use crate::{
    agent_proto::{
        read_ignore_file, ContentQuery, IgnoreChain, IgnoreFiles, ParentIgnore, EXCLUDE_PARTS,
        GITIGNORE_FILE, GIT_ENTRY, IGNORE_FILE,
    },
    local_access::DirectoryHandle,
    share::{fs::ResolvedTarget, fs_access::FsAccess, storage_roots},
    vfs::Scheme,
};
use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
};

/// A local export of the session: its virtual root and its physical root.
struct Cover {
    virtual_root: String,
    physical: PathBuf,
}

/// The local exports of the session that may hold folders and files the
/// ignore rules read: the search's own export, and every local export of a
/// session that sees the export table. Empty without `respect_ignore_files`.
#[derive(Default)]
pub(super) struct Covers {
    covers: Vec<Cover>,
}

impl Covers {
    /// The covers of a search with `query` below the virtual path `path`.
    pub(super) fn of(query: &ContentQuery, access: &FsAccess, path: &str) -> Self {
        if !query.respect_ignore_files {
            return Self::default();
        }
        let mut covers = Vec::new();
        if let Some(own) = own_export(access, path) {
            covers.push(own);
        }
        if access.is_dynamic() {
            for entry in access.list_dir("/").unwrap_or_default() {
                // The container of the exported connections holds no folder.
                if !entry.is_dir || entry.is_symlink || entry.name == "Verbindungen" {
                    continue;
                }
                let virtual_root = format!("/{}", entry.name);
                let Ok(target) = access.resolve(&virtual_root) else {
                    continue;
                };
                if let Some(physical) = local_physical(&target) {
                    covers.push(Cover {
                        virtual_root,
                        physical,
                    });
                }
            }
        }
        Self { covers }
    }

    /// The virtual path of the local path `path` (already canonical) in the
    /// export that holds it most narrowly.
    fn virtual_path(&self, path: &Path) -> Option<String> {
        let cover = self
            .covers
            .iter()
            .filter(|cover| path.starts_with(&cover.physical))
            .max_by_key(|cover| cover.physical.components().count())?;
        let rest = path.strip_prefix(&cover.physical).ok()?;
        let mut virtual_path = cover.virtual_root.clone();
        for part in rest.components() {
            let std::path::Component::Normal(name) = part else {
                return None;
            };
            virtual_path.push('/');
            virtual_path.push_str(name.to_str()?);
        }
        Some(virtual_path)
    }

    /// The local folder `path` (canonical), opened through the export that
    /// holds it with the session's rights.
    fn open_folder(&self, shared: &Shared<'_>, path: &Path) -> Option<DirectoryHandle> {
        shared.access.check_read().ok()?;
        let target = shared.access.resolve(&self.virtual_path(path)?).ok()?;
        let physical = local_physical(&target)?;
        storage_roots::open_local(&target)
            .ok()
            .filter(|_| physical == path)
    }

    /// The local regular file `path` (any spelling), read through the export
    /// that holds its real location with the session's rights.
    fn read_file(&self, shared: &Shared<'_>, path: &Path) -> Option<Vec<u8>> {
        shared.access.check_read().ok()?;
        let real = std::fs::canonicalize(path).ok()?;
        if storage_roots::is_private(&real) {
            return None;
        }
        let target = shared.access.resolve(&self.virtual_path(&real)?).ok()?;
        let mut file = storage_roots::open_local_file(&target).ok()?;
        read_ignore_file(&mut file)
    }
}

/// The physical path of a local target outside the host's own storage.
fn local_physical(target: &ResolvedTarget) -> Option<PathBuf> {
    if target.backend.scheme() != Scheme::Local {
        return None;
    }
    let physical = storage_roots::local_path(target).ok()?;
    (!storage_roots::is_private(&physical)).then_some(physical)
}

/// The export that holds the search root `path`: the virtual path of its
/// physical root (the search root's virtual path without the components
/// below that root).
fn own_export(access: &FsAccess, path: &str) -> Option<Cover> {
    let target = access.resolve(path).ok()?;
    let physical = local_physical(&target)?;
    // The export root as `storage_roots::local_path` spells it.
    let configured =
        crate::local_access::normalize_scan_root(Path::new(&target.backend.root_display()));
    let root = std::fs::canonicalize(&configured).unwrap_or(configured);
    let below = physical.strip_prefix(&root).ok()?.components().count();
    let parts = crate::share::fs::split_clean(path).ok()?;
    let kept = parts.len().checked_sub(below)?;
    Some(Cover {
        virtual_root: format!("/{}", parts[..kept].join("/")),
        physical: root,
    })
}

/// The ignore files of a held folder (at the host path `physical`), opened
/// as regular files relative to it after the right was checked again;
/// `.git/info/exclude` only below a `.git` folder the host's handle check
/// admits, for a `.git` file that of the repository it names where an
/// export of the session holds it. Unreadable = absent.
pub(super) fn held_ignore_files(
    shared: &Shared<'_>,
    directory: &DirectoryHandle,
    physical: &Path,
) -> IgnoreFiles {
    let covers = &shared.covers;
    if shared.access.check_read().is_err() {
        return IgnoreFiles::default();
    }
    let read = |folder: &DirectoryHandle, name: &str| {
        let mut file = folder.open_regular_child(OsStr::new(name)).ok()?;
        read_ignore_file(&mut file)
    };
    let git_folder = directory
        .open_child(OsStr::new(GIT_ENTRY))
        .ok()
        .filter(|git| crate::share::fs::ensure_local_share_handle_allowed(git).is_ok());
    let git_file = match &git_folder {
        Some(_) => None,
        None => read(directory, GIT_ENTRY),
    };
    let exclude = match (&git_folder, &git_file) {
        (Some(git), _) => git
            .open_child(OsStr::new(EXCLUDE_PARTS[0]))
            .ok()
            .and_then(|info| read(&info, EXCLUDE_PARTS[1])),
        // A linked work tree or a submodule names its repository.
        (None, Some(dot_git)) => {
            IgnoreFiles::local_git_file_exclude_with(physical, dot_git, &|path| {
                covers.read_file(shared, path)
            })
        }
        (None, None) => None,
    };
    let has_git = git_folder.is_some()
        || git_file.is_some()
        || directory.open_regular_child(OsStr::new(GIT_ENTRY)).is_ok();
    IgnoreFiles {
        ignore: read(directory, IGNORE_FILE),
        gitignore: read(directory, GITIGNORE_FILE),
        exclude,
        has_git,
    }
}

/// The host's `core.excludesFile`, unless it lies in the host's own storage.
pub(super) fn host_excludes() -> Option<Vec<u8>> {
    let path = IgnoreChain::machine_excludes_file()?;
    let real = std::fs::canonicalize(&path).ok()?;
    if storage_roots::is_private(&real) {
        return None;
    }
    IgnoreChain::machine_excludes()
}

/// The ignore rules of the folders above the local search root `path`
/// (nearest first: between it and its export root, then above that root
/// as far as an export of the session holds the folders) and the host's
/// `core.excludesFile`.
pub(super) fn parent_ignores(shared: &Shared<'_>, path: &str) -> IgnoreChain {
    if !shared.query.respect_ignore_files {
        return IgnoreChain::default();
    }
    let chain = |parents: &[ParentIgnore]| {
        IgnoreChain::above_root(parents).with_excludes(host_excludes().as_deref())
    };
    let Some(root) = shared
        .access
        .resolve(path)
        .ok()
        .as_ref()
        .and_then(local_physical)
    else {
        return chain(&[]);
    };
    let mut parents = Vec::new();
    let mut lead: Vec<String> = Vec::new();
    let mut current = root.as_path();
    while let (Some(parent), Some(name)) = (current.parent(), current.file_name()) {
        let Some(name) = name.to_str() else {
            break;
        };
        lead.insert(0, name.to_string());
        let Some(handle) = shared.covers.open_folder(shared, parent) else {
            break;
        };
        let files = held_ignore_files(shared, &handle, parent);
        if !files.is_empty() {
            parents.push(ParentIgnore {
                lead: lead.join("/"),
                files,
            });
        }
        current = parent;
    }
    chain(&parents)
}

/// With `respect_ignore_files` the ignore files of an exported connection's
/// folders between its root and the search root `path` (its backend path
/// `target.path`, at `rel` below the search's root), read through the
/// connection opened at its root and never outside that root. A connection
/// below the search's root, a root that cannot be found, or one whose
/// backend path does not lie above `target.path` is the search's edge.
pub(super) fn remote_ignores(
    shared: &Shared<'_>,
    path: &str,
    rel: &str,
    target: &ResolvedTarget,
) -> Option<RemoteIgnores> {
    if !shared.query.respect_ignore_files {
        return None;
    }
    let edge = || RemoteIgnores::new(target.backend.clone(), &target.path, Vec::new());
    let Ok(parts) = crate::share::fs::split_clean(path) else {
        return Some(edge());
    };
    if !rel.is_empty() {
        return Some(edge());
    }
    // The shortest virtual path of the same connection is its root.
    let found = (1..parts.len()).find_map(|depth| {
        let virtual_root = format!("/{}", parts[..depth].join("/"));
        let root = shared.access.resolve(&virtual_root).ok()?;
        (root.mount_key == target.mount_key && root.backend.scheme() == target.backend.scheme())
            .then_some((depth, root))
    });
    let Some((depth, root)) = found else {
        return Some(edge());
    };
    let ignores = RemoteIgnores::new(root.backend.clone(), &root.path, Vec::new()).read_between(
        shared,
        &target.path,
        &parts[depth..],
    );
    Some(ignores.unwrap_or_else(edge))
}

#[cfg(test)]
#[path = "host_content_search_ignore_rest_tests.rs"]
mod rest_tests;
