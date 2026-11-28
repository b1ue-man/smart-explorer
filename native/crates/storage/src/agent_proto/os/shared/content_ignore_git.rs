//! A `.git` file (linked work tree, submodule) as git reads it: the line
//! `gitdir: <path>` names the repository folder, relative to the folder of
//! the `.git` file unless absolute (git `setup.c`, `read_gitfile_gently`:
//! trailing `\n`/`\r` cut, the folder must be a repository, here: hold
//! `HEAD`); its file `commondir` names the shared repository, relative to
//! it unless absolute (`get_common_dir_noenv`), else it is shared itself;
//! `info/exclude` is read from the shared repository (git `path.c`,
//! `common_list`: `info` lies in the common folder).
//!
//! Two namespaces: the local file system (`local_exclude`, the OS resolves
//! the path) and a `/`-separated namespace read through a backend or a
//! peer (`exclude`). There an absolute `gitdir` of another machine's file
//! system (an FTP or WebDAV server that serves a folder of its disk) is
//! mapped by dropping leading components, and a candidate counts only when
//! its back link (`<gitdir>/gitdir`, written by `git worktree add`) names
//! this very `.git` file under the same dropped prefix.
use std::path::{Path, PathBuf};

use super::{read_ignore_file, EXCLUDE_PARTS};

/// The path of a `.git` file's `gitdir:` line; `None` for another content.
pub(super) fn gitdir_text(dot_git: &[u8]) -> Option<&str> {
    let text = std::str::from_utf8(dot_git).ok()?;
    let text = text.strip_prefix("gitdir: ")?;
    let text = text.trim_end_matches(['\n', '\r']);
    (!text.is_empty()).then_some(text)
}

/// The content of `commondir` without the trailing line end.
fn commondir_text(bytes: &[u8]) -> Option<&str> {
    let text = std::str::from_utf8(bytes).ok()?;
    let text = text.trim_end_matches(['\n', '\r']);
    (!text.is_empty()).then_some(text)
}

/// git's `is_absolute_path`: a leading separator or a drive (`C:`).
pub(super) fn is_absolute(text: &str) -> bool {
    let bytes = text.as_bytes();
    matches!(bytes.first(), Some(b'/' | b'\\'))
        || (bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':')
}

/// The components of `path` with `.` dropped and `..` applied (never above
/// the first component of an absolute path); separators `/` and `\`.
fn components(path: &str) -> Vec<&str> {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    parts
}

/// `path` normalized: `/`-separated, `.` and `..` applied, a leading `/`
/// kept; a drive spelling (`C:`) stays its first component.
pub(super) fn normalize(path: &str) -> String {
    let joined = components(path).join("/");
    if path.starts_with(['/', '\\']) {
        format!("/{joined}")
    } else {
        joined
    }
}

/// `text` (from a `.git` file or `commondir`) relative to the folder `base`.
pub(super) fn locate(base: &str, text: &str) -> String {
    if is_absolute(text) {
        normalize(text)
    } else {
        normalize(&format!("{base}/{text}"))
    }
}

/// `name` inside the folder `folder` of a `/`-separated namespace.
pub(super) fn join(folder: &str, name: &str) -> String {
    if folder.ends_with(['/', '\\']) {
        format!("{folder}{name}")
    } else {
        format!("{folder}/{name}")
    }
}

/// Reads one regular file of a `/`-separated namespace (`None` = absent,
/// unreadable, a link or too long).
pub(super) type ReadPath<'a> = &'a dyn Fn(&str) -> Option<Vec<u8>>;

/// How a foreign absolute path maps into the namespace: the number of
/// leading components dropped.
#[derive(Clone, Copy)]
struct Dropped(usize);

impl Dropped {
    fn apply(self, absolute: &str) -> Option<String> {
        let parts = components(absolute);
        (parts.len() > self.0).then(|| format!("/{}", parts[self.0..].join("/")))
    }
}

fn is_repository(read: ReadPath<'_>, gitdir: &str) -> bool {
    read(&join(gitdir, "HEAD")).is_some()
}

/// The repository folder a `gitdir:` line names, and how absolute paths map.
fn repository(read: ReadPath<'_>, folder: &str, text: &str) -> Option<(String, Option<Dropped>)> {
    let direct = locate(folder, text);
    if is_repository(read, &direct) {
        return Some((direct, None));
    }
    if !is_absolute(text) {
        return None;
    }
    let own = normalize(&join(folder, super::GIT_ENTRY));
    let parts = components(text);
    (1..parts.len()).find_map(|drop| {
        let dropped = Dropped(drop);
        let candidate = dropped.apply(text)?;
        if !is_repository(read, &candidate) {
            return None;
        }
        let back = read(&join(&candidate, "gitdir"))?;
        let back = commondir_text(&back)?;
        (components(back).get(..drop) == parts.get(..drop)
            && dropped.apply(back).as_deref() == Some(own.as_str()))
        .then_some((candidate, Some(dropped)))
    })
}

/// `info/exclude` of the repository the `.git` file `dot_git` (inside the
/// folder `folder`) names, read through `read`.
pub(super) fn exclude(read: ReadPath<'_>, folder: &str, dot_git: &[u8]) -> Option<Vec<u8>> {
    let text = gitdir_text(dot_git)?;
    let (gitdir, dropped) = repository(read, folder, text)?;
    let common = match read(&join(&gitdir, "commondir")) {
        Some(bytes) => {
            let text = commondir_text(&bytes)?;
            match dropped {
                Some(dropped) if is_absolute(text) => dropped.apply(text)?,
                _ => locate(&gitdir, text),
            }
        }
        None => gitdir,
    };
    read(&join(&join(&common, EXCLUDE_PARTS[0]), EXCLUDE_PARTS[1]))
}

fn read_local(path: &Path) -> Option<Vec<u8>> {
    let metadata = std::fs::metadata(path).ok()?;
    if !metadata.is_file() {
        return None;
    }
    let mut file = std::fs::File::open(path).ok()?;
    read_ignore_file(&mut file)
}

/// `text` (from a `.git` file or `commondir`) relative to the local folder
/// `base`, as the OS resolves it. Below a verbatim base (Windows `\\?\`,
/// what `canonicalize` returns there) the OS takes `/` and `..` literally,
/// so there they are applied here.
fn local_join(base: &Path, text: &str) -> PathBuf {
    use std::path::{Component, Prefix};
    let verbatim = matches!(
        base.components().next(),
        Some(Component::Prefix(prefix)) if matches!(
            prefix.kind(),
            Prefix::Verbatim(_) | Prefix::VerbatimDisk(_) | Prefix::VerbatimUNC(..)
        )
    );
    if !verbatim || Path::new(text).is_absolute() || is_absolute(text) {
        return base.join(text);
    }
    let mut path = base.to_path_buf();
    for part in text.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => {
                path.pop();
            }
            part => path.push(part),
        }
    }
    path
}

/// `exclude` on the local file system: the paths as the OS resolves them,
/// every file read through `read` (the caller's read limits).
pub(super) fn local_exclude_with(
    folder: &Path,
    dot_git: &[u8],
    read: &dyn Fn(&Path) -> Option<Vec<u8>>,
) -> Option<Vec<u8>> {
    let text = gitdir_text(dot_git)?;
    let gitdir = local_join(folder, text);
    read(&gitdir.join("HEAD"))?;
    let common = match read(&gitdir.join("commondir")) {
        Some(bytes) => local_join(&gitdir, commondir_text(&bytes)?),
        None => gitdir,
    };
    read(&common.join(EXCLUDE_PARTS[0]).join(EXCLUDE_PARTS[1]))
}

/// `local_exclude_with` reading any regular file of this machine.
pub(super) fn local_exclude(folder: &Path, dot_git: &[u8]) -> Option<Vec<u8>> {
    local_exclude_with(folder, dot_git, &read_local)
}
