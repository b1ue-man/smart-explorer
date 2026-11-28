//! An exported connection searched with ignore files: where the connection
//! has its own search (the SSH agent next to the data, a peer) and no folder
//! between the connection's root and the search root holds ignore files, it
//! searches itself (the agent is confined to the search root, so it reads
//! nothing above it). Otherwise the host walks the connection itself
//! (`agent_proto::search_tree` through the export guard), with the ignore
//! files of those folders above the search root and a `.git` file's
//! repository read through the connection opened at its root, never outside
//! that root, and the host's `core.excludesFile`.
use super::{ignore_files::host_excludes, Shared};
use crate::agent_proto::{
    read_ignore_file, search_tree, ContentEvent, ContentQuery, ContentSummary, ContentTree,
    IgnoreFiles, ParentIgnore, TreeEntry, TreeKind,
};
use crate::vfs::{Backend, BackendHandle, VfsMeta};
use crossbeam_channel::Sender;
use std::{
    io::{self, Read},
    sync::atomic::AtomicBool,
};

/// Files the host reads at once through a connection.
const READ_THREADS: usize = 8;

/// The ignore files of a connection's folders above the search root, and the
/// connection opened at its root through which they and a `.git` file's
/// repository are read.
pub(super) struct RemoteIgnores {
    backend: BackendHandle,
    /// The connection root's backend path, normalized.
    base: String,
    parents: Vec<ParentIgnore>,
}

/// `path` normalized (`/`-separated, `.` and `..` applied).
fn normalized(path: &str) -> String {
    IgnoreFiles::locate_git_path("/", path)
}

fn tree_entry(meta: VfsMeta) -> TreeEntry {
    let kind = if meta.is_symlink || meta.special {
        TreeKind::Other
    } else if meta.is_dir {
        TreeKind::Folder
    } else {
        TreeKind::File
    };
    TreeEntry {
        hidden: meta.hidden || meta.name.starts_with('.'),
        name: meta.name,
        kind,
        size: meta.size,
        mtime_ms: meta.mtime_ms,
        id: meta.id,
    }
}

impl RemoteIgnores {
    pub(super) fn new(backend: BackendHandle, base: &str, parents: Vec<ParentIgnore>) -> Self {
        Self {
            backend,
            base: normalized(base),
            parents,
        }
    }

    /// Whether `path` lies at or below the connection's root.
    fn within(&self, path: &str) -> bool {
        let path = normalized(path);
        let base = self.base.trim_end_matches('/');
        path == self.base
            || path
                .strip_prefix(base)
                .is_some_and(|rest| rest.starts_with('/'))
    }

    /// The entries of the connection folder `path` below its root.
    pub(super) fn list(&self, shared: &Shared<'_>, path: &str) -> Option<Vec<TreeEntry>> {
        if !self.within(path) || shared.access.check_read().is_err() {
            return None;
        }
        let listing = self.backend.list_dir(path).ok()?;
        Some(listing.into_iter().map(tree_entry).collect())
    }

    /// The listed regular file `path` below the connection's root.
    pub(super) fn open(
        &self,
        shared: &Shared<'_>,
        path: &str,
        listed: &TreeEntry,
    ) -> Option<Vec<u8>> {
        if listed.kind != TreeKind::File
            || !self.within(path)
            || shared.access.check_read().is_err()
        {
            return None;
        }
        let mut reader = self.backend.open_read_id(path, listed.id.as_deref()).ok()?;
        read_ignore_file(&mut reader)
    }

    /// These ignores with the ignore files of the folders between the
    /// connection's root and the search root `search` (its backend path;
    /// `below` the names from the root down to it), nearest first. `None`
    /// when `search` does not lie that many folders below the root.
    pub(super) fn read_between(
        mut self,
        shared: &Shared<'_>,
        search: &str,
        below: &[String],
    ) -> Option<Self> {
        let mut folders = Vec::new();
        let mut current = search.to_string();
        for _ in below {
            let (parent, _) = ParentIgnore::split_parent(&current)?;
            folders.push(parent.clone());
            current = parent;
        }
        if normalized(&current) != self.base {
            return None;
        }
        let mut parents = Vec::new();
        for (index, folder) in folders.iter().enumerate() {
            let files = IgnoreFiles::read_folder(
                folder,
                &|path| self.list(shared, path),
                &|path, listed| self.open(shared, path, listed),
            );
            if !files.is_empty() {
                parents.push(ParentIgnore {
                    lead: below[below.len() - index - 1..].join("/"),
                    files,
                });
            }
        }
        self.parents = parents;
        Some(self)
    }

    /// The regular file `path`, found in the listing of its folder.
    fn read(&self, shared: &Shared<'_>, path: &str) -> Option<Vec<u8>> {
        let (folder, name) = ParentIgnore::split_parent(path)?;
        let listed = self
            .list(shared, &folder)?
            .into_iter()
            .find(|listed| listed.name == name)?;
        self.open(shared, path, &listed)
    }
}

/// The connection below the search root as the host walks it.
struct HostTree<'t, 's, 'a> {
    shared: &'s Shared<'a>,
    backend: &'t dyn Backend,
    root: &'t str,
    ignores: &'t RemoteIgnores,
}

impl HostTree<'_, '_, '_> {
    fn path(&self, rel: &str) -> String {
        if rel.is_empty() {
            self.root.to_string()
        } else if self.root.ends_with('/') {
            format!("{}{rel}", self.root)
        } else {
            format!("{}/{rel}", self.root)
        }
    }
}

impl ContentTree for HostTree<'_, '_, '_> {
    fn root_file(&self) -> io::Result<Option<TreeEntry>> {
        let Ok(meta) = self.backend.stat(self.root) else {
            return Ok(None);
        };
        if meta.is_dir || meta.is_symlink || meta.special {
            return Ok(None);
        }
        let mut entry = tree_entry(meta);
        if entry.name.is_empty() {
            entry.name = self.root.rsplit('/').next().unwrap_or_default().to_string();
        }
        Ok(Some(entry))
    }

    fn list(&self, rel: &str) -> io::Result<Vec<TreeEntry>> {
        self.shared.access.check_read()?;
        let listing = self.backend.list_dir(&self.path(rel))?;
        Ok(listing
            .into_iter()
            .map(|meta| match crate::vfs::validate_child_name(&meta.name) {
                Ok(()) => tree_entry(meta),
                Err(error) => {
                    let mut refused = tree_entry(meta);
                    refused.kind = TreeKind::Unreadable(error.to_string());
                    refused
                }
            })
            .collect())
    }

    fn open(&self, rel: &str, entry: &TreeEntry) -> io::Result<Box<dyn Read + '_>> {
        self.shared.access.check_read()?;
        let reader: Box<dyn Read + '_> = self
            .backend
            .open_read_id(&self.path(rel), entry.id.as_deref())?;
        Ok(reader)
    }

    fn parent_ignores(&self) -> Vec<ParentIgnore> {
        self.ignores.parents.clone()
    }

    fn git_file_exclude(&self, rel: &str, dot_git: &[u8]) -> Option<Vec<u8>> {
        let read = |path: &str| self.ignores.read(self.shared, path);
        IgnoreFiles::git_file_exclude(&self.path(rel), dot_git, &read)
    }

    fn excludes_file(&self) -> Option<Vec<u8>> {
        host_excludes()
    }
}

/// The search of the connection `backend` below `root` with ignore files.
pub(super) fn search(
    shared: &Shared<'_>,
    backend: &dyn Backend,
    root: &str,
    query: &ContentQuery,
    ignores: &RemoteIgnores,
    tx: Sender<ContentEvent>,
    cancel: &AtomicBool,
) -> io::Result<ContentSummary> {
    crate::agent_proto::prepare_content_search(query)?;
    if ignores.parents.is_empty() {
        if let Some(summary) = backend.content_search(root, query, tx.clone(), cancel)? {
            return Ok(summary);
        }
    }
    let tree = HostTree {
        shared,
        backend,
        root,
        ignores,
    };
    let threads = backend.parallelism().clamp(1, READ_THREADS);
    let emit = |event| tx.send(event).is_ok();
    search_tree(&tree, query, threads, &emit, cancel)
}
