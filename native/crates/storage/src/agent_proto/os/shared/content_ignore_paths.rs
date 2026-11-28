//! The ignore files of a `/`-separated namespace (a backend, a peer, a
//! Share host's exported connection) read through two functions: `list`
//! (the entries of a folder) and `open` (the bytes of one listed regular
//! file, at most `IGNORE_FILE_MAX`). Links and special files are never read:
//! only entries listed as `TreeKind::File` or `TreeKind::Folder` count. The
//! caller's functions carry its read limits (rights, the edge of an export).
use std::cell::RefCell;
use std::collections::HashMap;

use super::super::{TreeEntry, TreeKind};
use super::{
    git, IgnoreFiles, ParentIgnore, EXCLUDE_PARTS, GITIGNORE_FILE, GIT_ENTRY, IGNORE_FILE,
};

/// The entries of a folder; `None` = not listable.
pub(super) type List<'a> = &'a dyn Fn(&str) -> Option<Vec<TreeEntry>>;
/// The bytes of a listed regular file; `None` = not readable.
pub(super) type Open<'a> = &'a dyn Fn(&str, &TreeEntry) -> Option<Vec<u8>>;

/// Lists every folder once per lookup (a `.git` file's repository is read
/// file by file).
struct Reader<'a> {
    list: List<'a>,
    open: Open<'a>,
    listed: RefCell<HashMap<String, Option<Vec<TreeEntry>>>>,
}

impl Reader<'_> {
    fn entries(&self, folder: &str) -> Option<Vec<TreeEntry>> {
        if let Some(entries) = self.listed.borrow().get(folder) {
            return entries.clone();
        }
        let entries = (self.list)(folder);
        self.listed
            .borrow_mut()
            .insert(folder.to_string(), entries.clone());
        entries
    }

    fn find(&self, folder: &str, name: &str) -> Option<TreeEntry> {
        self.entries(folder)?
            .into_iter()
            .find(|entry| entry.name == name)
    }

    fn file_in(&self, folder: &str, name: &str) -> Option<Vec<u8>> {
        let entry = self.find(folder, name)?;
        (entry.kind == TreeKind::File)
            .then(|| (self.open)(&git::join(folder, name), &entry))
            .flatten()
    }

    /// The regular file `path`, found in the listing of its folder.
    fn file(&self, path: &str) -> Option<Vec<u8>> {
        let (folder, name) = split_parent(path)?;
        self.file_in(&folder, &name)
    }
}

/// The ignore files of `folder`, listed as `entries`.
pub(super) fn from_entries(
    list: List<'_>,
    open: Open<'_>,
    folder: &str,
    entries: Vec<TreeEntry>,
) -> IgnoreFiles {
    let reader = Reader {
        list,
        open,
        listed: RefCell::new(HashMap::from([(folder.to_string(), Some(entries))])),
    };
    let git_entry = reader.find(folder, GIT_ENTRY);
    let exclude = match git_entry.as_ref().map(|entry| &entry.kind) {
        Some(TreeKind::Folder) => {
            let git = git::join(folder, GIT_ENTRY);
            match reader.find(&git, EXCLUDE_PARTS[0]) {
                Some(info) if info.kind == TreeKind::Folder => {
                    reader.file_in(&git::join(&git, EXCLUDE_PARTS[0]), EXCLUDE_PARTS[1])
                }
                _ => None,
            }
        }
        Some(TreeKind::File) => reader
            .file_in(folder, GIT_ENTRY)
            .and_then(|dot_git| git::exclude(&|path| reader.file(path), folder, &dot_git)),
        _ => None,
    };
    IgnoreFiles {
        ignore: reader.file_in(folder, IGNORE_FILE),
        gitignore: reader.file_in(folder, GITIGNORE_FILE),
        exclude,
        has_git: git_entry.is_some(),
    }
}

/// The ignore files of `folder`; a folder that cannot be listed has none.
pub(super) fn folder_files(list: List<'_>, open: Open<'_>, folder: &str) -> IgnoreFiles {
    match list(folder) {
        Some(entries) => from_entries(list, open, folder, entries),
        None => IgnoreFiles::default(),
    }
}

/// The folder above `path` and the name of `path` in it; `None` at a root
/// (`/`, `C:/`, or a path without separator).
pub(super) fn split_parent(path: &str) -> Option<(String, String)> {
    let trimmed = path.trim_end_matches(['/', '\\']);
    let cut = trimmed.rfind(['/', '\\'])?;
    let name = trimmed[cut + 1..].to_string();
    if name.is_empty() {
        return None;
    }
    let mut parent = trimmed[..cut].to_string();
    if parent.is_empty() || parent.ends_with(':') {
        parent.push('/');
    }
    Some((parent, name))
}

/// The ignore files of the folders above `root`, nearest first, up to the
/// top of the namespace. Above the nearest work tree root only `.ignore`
/// files apply (git and ripgrep), so only they are read there.
pub(super) fn walk_up(list: List<'_>, open: Open<'_>, root: &str) -> Vec<ParentIgnore> {
    let mut parents = Vec::new();
    let mut lead: Vec<String> = Vec::new();
    let mut current = root.to_string();
    let mut git_seen = false;
    while let Some((parent, name)) = split_parent(&current) {
        if parent == current {
            break;
        }
        lead.insert(0, name);
        let files = if git_seen {
            IgnoreFiles {
                ignore: list(&parent).and_then(|entries| {
                    let entry = entries
                        .into_iter()
                        .find(|entry| entry.name == IGNORE_FILE && entry.kind == TreeKind::File)?;
                    open(&git::join(&parent, IGNORE_FILE), &entry)
                }),
                ..IgnoreFiles::default()
            }
        } else {
            folder_files(list, open, &parent)
        };
        git_seen = git_seen || files.has_git;
        if !files.is_empty() {
            parents.push(ParentIgnore {
                lead: lead.join("/"),
                files,
            });
        }
        current = parent;
    }
    parents
}
