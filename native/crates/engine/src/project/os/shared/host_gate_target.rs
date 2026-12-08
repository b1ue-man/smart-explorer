//! Where a write of another device lies relative to the work folders of a
//! project (plan C4 „Host-Pfadvergleich“, B7-03): folders are compared by
//! their physical identity, a path without an effective form by its
//! spelling.
//!
//! - R1-N-01: before any identity is read, a spelling prefilter
//!   (`near`) drops the projects the write cannot lie in; only a tree
//!   change on an existing folder (which asks „contains“) is compared in
//!   full.
//! - R1-N-02: a spelling that cannot be placed (it climbs above its root)
//!   counts as touching.
use std::cell::OnceCell;
use std::path::{Path, PathBuf};

use crate::project::{normalize, relative_below, resolve_existing, within, Change, ProjectRecord};
use crate::share::fs_guard_hold::directory_key;

/// The write target as the gate compares it with the work folders
/// (B7-03).
pub(super) enum Target {
    /// The effective path, compared by the identity of folders.
    Resolved {
        path: PathBuf,
        /// Identities of the existing folders on `path`, itself included;
        /// read on first use, so a write the prefilter places outside every
        /// project reads none.
        folders: OnceCell<Vec<String>>,
        /// Identity of `path` when it names an existing folder and the
        /// change is a tree (only then is „contains“ asked).
        own: Option<String>,
    },
    /// Nothing of the path resolves: its spelling, compared without letter
    /// case.
    Given {
        /// The normalized spelling; `None` when it climbs above its root.
        given: Option<String>,
        /// A tree change: „contains“ is asked as well.
        tree: bool,
    },
}

impl Target {
    pub(super) fn new(path: &str, effective: Option<&Path>, change: Change) -> Self {
        let tree = change == Change::Tree;
        match effective {
            Some(effective) => Self::Resolved {
                path: effective.to_path_buf(),
                folders: OnceCell::new(),
                own: tree.then(|| directory_key(effective)).flatten(),
            },
            None => Self::Given {
                given: normalize(path),
                tree,
            },
        }
    }

    /// Whether the write lies in a work folder of `project` or, for a tree,
    /// contains one (`.` is the whole project folder).
    pub(super) fn touches(&self, project: &ProjectRecord) -> bool {
        // Without an own folder identity only „lies in“ can hold, which the
        // spelling rules out without reading an identity (R1-N-01).
        if let Self::Resolved {
            path, own: None, ..
        } = self
        {
            if !near(path.as_path(), project) {
                return false;
            }
        }
        work_folders(project).any(|folder| self.within(&folder) || self.contains(&folder))
    }

    /// The write lies in `folder`: an ancestor of the effective path, the
    /// path itself included, is that folder.
    fn within(&self, folder: &Path) -> bool {
        match self {
            Self::Resolved { path, folders, .. } => match directory_key(folder) {
                Some(key) => folders
                    .get_or_init(|| path.ancestors().filter_map(directory_key).collect())
                    .contains(&key),
                // A work folder that does not exist (yet) is compared by its
                // spelling with its existing part resolved.
                None => relative_below(&resolve_existing(folder), path).is_some(),
            },
            Self::Given { given, .. } => {
                spelled_within(given.as_deref(), spelling(folder).as_deref())
            }
        }
    }

    /// A tree change on the write's path contains `folder`: the path names
    /// one of the folder's ancestors, the folder itself included.
    fn contains(&self, folder: &Path) -> bool {
        match self {
            Self::Resolved { own: Some(own), .. } => folder
                .ancestors()
                .any(|ancestor| directory_key(ancestor).as_ref() == Some(own)),
            Self::Resolved { own: None, .. } => false,
            Self::Given { given, tree: true } => {
                spelled_within(spelling(folder).as_deref(), given.as_deref())
            }
            Self::Given { tree: false, .. } => false,
        }
    }
}

/// R1-N-01: whether a write on the effective `path` can lie in a work
/// folder of `project`, decided by spelling before any identity is read.
/// The project stays a candidate when its folder (as stored or with its
/// existing part resolved) lies on `path` or below it, or when a work
/// folder reached through a link lies there once resolved; compared
/// without letter case. A spelling that cannot be compared keeps it.
fn near(path: &Path, project: &ProjectRecord) -> bool {
    let Some(path) = spelling(path) else {
        return true;
    };
    let related = |folder: &Path| match spelling(folder) {
        Some(folder) => within(&path, &folder, true) || within(&folder, &path, true),
        None => true,
    };
    let root = Path::new(&project.root);
    related(root)
        || related(resolve_existing(root).as_path())
        || work_folders(project)
            .filter(|folder| through_link(root, folder))
            .any(|folder| related(resolve_existing(&folder).as_path()))
}

/// Whether a part of the work folder `folder` below the project folder
/// `root` is a link (a junction on Windows): its resolved place need not lie
/// in the resolved project folder. The walk ends at a part that cannot be
/// read; the identity comparison cannot see through it either.
fn through_link(root: &Path, folder: &Path) -> bool {
    let Ok(below) = folder.strip_prefix(root) else {
        return true;
    };
    let mut current = root.to_path_buf();
    for part in below.components() {
        current.push(part);
        match std::fs::symlink_metadata(&current) {
            Ok(metadata) if metadata.file_type().is_symlink() => return true,
            Ok(_) => {}
            Err(_) => return false,
        }
    }
    false
}

/// The work folders of `project` as local paths (`.` is the project folder
/// itself).
fn work_folders(project: &ProjectRecord) -> impl Iterator<Item = PathBuf> + '_ {
    let root = Path::new(&project.root);
    project
        .work_folders()
        .iter()
        .filter_map(|folder| normalize(folder))
        .map(move |folder| {
            if folder.is_empty() {
                root.to_path_buf()
            } else {
                root.join(folder)
            }
        })
}

/// A local path in its comparable spelling (`/`, no empty parts).
fn spelling(path: &Path) -> Option<String> {
    normalize(&path.to_string_lossy())
}

/// `path` lies in `folder` by spelling, without letter case (Unicode
/// lowercase). A spelling that cannot be compared (it climbs above its
/// root) cannot be placed and counts as lying there, so a frozen project
/// refuses it (R1-N-02).
fn spelled_within(path: Option<&str>, folder: Option<&str>) -> bool {
    match (path, folder) {
        (Some(path), Some(folder)) => within(path, folder, true),
        _ => true,
    }
}
