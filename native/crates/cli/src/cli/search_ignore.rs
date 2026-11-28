//! Ignore files of a name search (`se search --gitignore`, MCP `search`
//! `gitignore`): `.gitignore` in a Git work tree, `.ignore`,
//! `.git/info/exclude` (for a `.git` file that of the repository it names)
//! and `core.excludesFile`, as git, ripgrep and the content search read them
//! (`agent_proto::IgnoreChain`). The files are read through the backend of
//! the target, folder by folder as hits arrive, so a search next to the data
//! (SSH agent, Share host), which knows no ignore files, keeps its speed: its
//! hits are checked here, and a hit below an ignored folder is left out. The
//! folders above the searched one count on every backend, as in the content
//! search; `core.excludesFile` is this machine's (the check runs here).
use std::cell::RefCell;
use std::collections::HashMap;

use crate::agent_proto::{
    read_ignore_file, IgnoreChain, IgnoreFiles, ParentIgnore, TreeEntry, TreeKind,
};
use crate::vfs::{Backend, VfsMeta};

pub(super) struct BackendIgnores<'b> {
    backend: &'b dyn Backend,
    root: String,
    /// The rules that apply in each folder (relative to the root) read so far.
    chains: RefCell<HashMap<String, IgnoreChain>>,
    /// Folders (relative to the root) found ignored or kept.
    folders: RefCell<HashMap<String, bool>>,
}

/// A listed entry as the ignore readers see it: links and special files
/// are never read.
fn tree_entry(meta: VfsMeta) -> TreeEntry {
    let kind = if meta.is_symlink || meta.special {
        TreeKind::Other
    } else if meta.is_dir {
        TreeKind::Folder
    } else {
        TreeKind::File
    };
    TreeEntry {
        hidden: meta.hidden,
        name: meta.name,
        kind,
        size: meta.size,
        mtime_ms: meta.mtime_ms,
        id: meta.id,
    }
}

fn list(backend: &dyn Backend, path: &str) -> Option<Vec<TreeEntry>> {
    Some(
        backend
            .list_dir(path)
            .ok()?
            .into_iter()
            .map(tree_entry)
            .collect(),
    )
}

fn open(backend: &dyn Backend, path: &str, listed: &TreeEntry) -> Option<Vec<u8>> {
    if listed.kind != TreeKind::File {
        return None;
    }
    let mut reader = backend.open_read_id(path, listed.id.as_deref()).ok()?;
    read_ignore_file(&mut reader)
}

/// The ignore files of the backend folder `path`; unreadable = absent.
fn folder_files(backend: &dyn Backend, path: &str) -> IgnoreFiles {
    IgnoreFiles::read_folder(path, &|path| list(backend, path), &|path, listed| {
        open(backend, path, listed)
    })
}

/// The ignore files of the folders above `root`, nearest first.
fn parent_files(backend: &dyn Backend, root: &str) -> Vec<ParentIgnore> {
    ParentIgnore::walk_up(root, &|path| list(backend, path), &|path, listed| {
        open(backend, path, listed)
    })
}

fn parent_rel(rel: &str) -> &str {
    rel.rsplit_once('/').map_or("", |(parent, _)| parent)
}

impl<'b> BackendIgnores<'b> {
    pub(super) fn new(backend: &'b dyn Backend, root: &str) -> Self {
        let above = parent_files(backend, root);
        let mut chains = HashMap::new();
        chains.insert(
            String::new(),
            IgnoreChain::above_root(&above)
                .with_excludes(IgnoreChain::machine_excludes().as_deref())
                .child("", &folder_files(backend, root)),
        );
        Self {
            backend,
            root: root.to_string(),
            chains: RefCell::new(chains),
            folders: RefCell::new(HashMap::new()),
        }
    }

    /// The rules inside the folder `folder` (relative to the root).
    fn chain(&self, folder: &str) -> IgnoreChain {
        if let Some(chain) = self.chains.borrow().get(folder) {
            return chain.clone();
        }
        let above = self.chain(parent_rel(folder));
        let files = folder_files(self.backend, &crate::cli::ops::join(&self.root, folder));
        let chain = above.child(folder, &files);
        self.chains
            .borrow_mut()
            .insert(folder.to_string(), chain.clone());
        chain
    }

    /// Whether the folder `folder` or one above it is ignored.
    fn folder_ignored(&self, folder: &str) -> bool {
        if folder.is_empty() {
            return false;
        }
        if let Some(ignored) = self.folders.borrow().get(folder) {
            return *ignored;
        }
        let parent = parent_rel(folder);
        let ignored = self.folder_ignored(parent) || self.chain(parent).ignored(folder, true);
        self.folders
            .borrow_mut()
            .insert(folder.to_string(), ignored);
        ignored
    }

    /// Whether the entry `rel` (a folder with `is_dir`) is left out by the
    /// ignore files on its way.
    pub(super) fn ignored(&self, rel: &str, is_dir: bool) -> bool {
        if is_dir {
            return self.folder_ignored(rel);
        }
        let parent = parent_rel(rel);
        self.folder_ignored(parent) || self.chain(parent).ignored(rel, false)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::io::{self, Read, Write};

    use super::BackendIgnores;
    use crate::agent_proto::ParentIgnore;
    use crate::vfs::{Backend, Scheme, VfsMeta, VfsResult};

    /// A WebDAV server in memory: `path → content`, folders implied.
    struct Served(BTreeMap<&'static str, &'static str>);

    fn unsupported<T>() -> VfsResult<T> {
        Err(io::Error::from(io::ErrorKind::Unsupported))
    }

    impl Backend for Served {
        fn scheme(&self) -> Scheme {
            Scheme::Webdav
        }
        fn root_display(&self) -> String {
            "/".into()
        }
        fn list_dir(&self, path: &str) -> VfsResult<Vec<VfsMeta>> {
            let prefix = format!("{}/", path.trim_end_matches('/'));
            let mut entries: BTreeMap<String, VfsMeta> = BTreeMap::new();
            for file in self.0.keys() {
                if let Some(rest) = file.strip_prefix(&prefix) {
                    let (name, is_dir) = match rest.split_once('/') {
                        Some((folder, _)) => (folder, true),
                        None => (rest, false),
                    };
                    let meta = VfsMeta {
                        name: name.to_string(),
                        is_dir,
                        ..VfsMeta::default()
                    };
                    entries.insert(name.to_string(), meta);
                }
            }
            Ok(entries.into_values().collect())
        }
        fn stat(&self, path: &str) -> VfsResult<VfsMeta> {
            Ok(VfsMeta {
                is_dir: !self.0.contains_key(path),
                ..VfsMeta::default()
            })
        }
        fn open_read(&self, path: &str) -> VfsResult<Box<dyn Read + Send>> {
            let text = self.0.get(path).ok_or(io::ErrorKind::NotFound)?;
            Ok(Box::new(io::Cursor::new(text.as_bytes().to_vec())))
        }
        fn open_write(&self, _path: &str) -> VfsResult<Box<dyn Write + Send>> {
            unsupported()
        }
        fn rename(&self, _src: &str, _dst: &str) -> VfsResult<()> {
            unsupported()
        }
        fn remove_file(&self, _path: &str) -> VfsResult<()> {
            unsupported()
        }
        fn remove_dir(&self, _path: &str) -> VfsResult<()> {
            unsupported()
        }
        fn mkdir_all(&self, _path: &str) -> VfsResult<()> {
            unsupported()
        }
    }

    #[test]
    fn ignore_rest_task_name_search_reads_parents_on_every_backend() {
        let backend = Served(BTreeMap::from([
            ("/.ignore", "*.bak\n"),
            ("/www/.gitignore", "*.txt\n"),
            ("/www/repo/.git/HEAD", "x\n"),
            ("/www/repo/.git/info/exclude", "local.cfg\n"),
            ("/www/repo/.gitignore", "*.log\n/src/gen/\n"),
            ("/www/repo/src/a.txt", ""),
            (
                "/www/repo/src/wt/.git",
                "gitdir: ../../../main/.git/worktrees/wt\n",
            ),
            ("/www/main/.git/worktrees/wt/HEAD", "x\n"),
            ("/www/main/.git/worktrees/wt/commondir", "../..\n"),
            ("/www/main/.git/info/exclude", "only-wt.txt\n"),
        ]));
        let ignores = BackendIgnores::new(&backend, "/www/repo/src");
        assert!(
            ignores.ignored("b.log", false),
            "`.gitignore` above the root"
        );
        assert!(ignores.ignored("gen", true) && ignores.ignored("gen/e.txt", false));
        assert!(ignores.ignored("local.cfg", false), "`info/exclude` above");
        assert!(ignores.ignored("d.bak", false), "`.ignore` at the top");
        assert!(!ignores.ignored("a.txt", false), "above the work tree root");
        assert!(
            ignores.ignored("wt/only-wt.txt", false),
            "a linked work tree"
        );
        assert!(!ignores.ignored("wt/x.txt", false));
    }

    #[test]
    fn mcp_coding_task_search_ignore_walks_up_backend_paths() {
        let split_parent = ParentIgnore::split_parent;
        let pair = |parent: &str, name: &str| Some((parent.to_string(), name.to_string()));
        assert_eq!(split_parent("/srv/repo/src"), pair("/srv/repo", "src"));
        assert_eq!(split_parent("/srv/"), pair("/", "srv"));
        assert_eq!(split_parent("C:/work"), pair("C:/", "work"));
        assert_eq!(split_parent("C:\\work\\a"), pair("C:\\work", "a"));
        assert_eq!(split_parent("/"), None);
        assert_eq!(split_parent("C:/"), None);
        assert_eq!(split_parent("relative"), None);
    }
}
