//! One rename within a folder, as the names of a replacement and their undo
//! do it (plan docs/plaene/2026-11-29-namen-sperre-mcp, C3 and D2): the new
//! name is checked against the target's naming rules, the folder's names
//! and, where only the case of another entry differs, against what the
//! backend resolves; the rename goes through `Backend::rename_no_replace`
//! (never overwrites; a backend without it is `RenameUnsupported`). A change
//! of case alone on a backend that resolves both spellings to the same entry
//! takes two steps through a free interim name, since a no-replace rename
//! refuses a destination that is the source itself there. Afterwards the
//! folder is listed again: the new name must be there, the old one gone.
use std::collections::{HashMap, HashSet};
use std::io;

use crate::agent_proto::ReplaceSkip;

use super::{Backend, NameIssue, TargetLimits, VfsMeta};

/// Purpose in the interim names (`<name>.se-name-replace-<16 hex>`).
const INTERIM_PURPOSE: &str = "name-replace";

/// How names compare where the backend may resolve another case to the
/// same entry (every backend that has not proven case-sensitive lookup).
pub(super) fn fold(name: &str) -> String {
    name.to_lowercase()
}

/// The names of one folder, exactly and folded.
pub(super) struct Names {
    exact: HashSet<String>,
    folded: HashMap<String, usize>,
}

impl Names {
    pub(super) fn of(listing: &[VfsMeta]) -> Self {
        let mut names = Self {
            exact: HashSet::new(),
            folded: HashMap::new(),
        };
        for meta in listing {
            names.add(&meta.name);
        }
        names
    }

    /// The names of the backend folder `parent`.
    pub(super) fn list(backend: &dyn Backend, parent: &str) -> io::Result<Self> {
        Ok(Self::of(&backend.list_dir(parent)?))
    }

    pub(super) fn contains(&self, name: &str) -> bool {
        self.exact.contains(name)
    }

    /// Another entry whose name differs from `name` only in case (or in
    /// what lower-casing folds), `name` itself not being listed.
    fn has_variant(&self, name: &str) -> bool {
        let folded = self.folded.get(&fold(name)).copied().unwrap_or(0);
        folded > usize::from(self.contains(name))
    }

    fn add(&mut self, name: &str) {
        if self.exact.insert(name.to_string()) {
            *self.folded.entry(fold(name)).or_default() += 1;
        }
    }

    /// `from` is now named `to`.
    pub(super) fn moved(&mut self, from: &str, to: &str) {
        if self.exact.remove(from) {
            let key = fold(from);
            if let Some(count) = self.folded.get_mut(&key) {
                *count -= 1;
                if *count == 0 {
                    self.folded.remove(&key);
                }
            }
        }
        self.add(to);
    }
}

/// How a checked rename is done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Plan {
    /// One no-replace rename.
    Direct,
    /// A change of case the backend resolves to the source itself: two
    /// renames through a free interim name.
    ViaInterim,
}

/// Why `name` cannot be a name on the target with `limits`, in German.
pub(super) fn name_issue(limits: &TargetLimits, name: &str) -> Option<String> {
    if name.is_empty() {
        return Some("leerer Name".to_string());
    }
    if matches!(name, "." | "..") {
        return Some("„.“ und „..“ sind keine Namen".to_string());
    }
    if name.contains(['/', '\\']) {
        return Some("enthält einen Pfadtrenner (/ oder \\)".to_string());
    }
    if name.contains('\0') {
        return Some("enthält ein NUL-Zeichen".to_string());
    }
    match limits.name_issue(name)? {
        NameIssue::Windows(issue) => Some(issue.label_de().to_string()),
        NameIssue::TooLong => Some("zu lang für das Ziel".to_string()),
    }
}

/// The backend path of `name` in the folder `parent`.
pub(super) fn child_path(parent: &str, name: &str) -> String {
    if parent.is_empty() || parent.ends_with('/') {
        format!("{parent}{name}")
    } else {
        format!("{parent}/{name}")
    }
}

/// `(folder, name)` of a backend path.
pub(super) fn split_path(path: &str) -> (&str, &str) {
    match path.rfind('/') {
        Some(0) => ("/", &path[1..]),
        Some(index) => (&path[..index], &path[index + 1..]),
        None => ("", path),
    }
}

/// Checks the rename of `from` to `to` in the folder `parent` whose names
/// are `names`; `case_sensitive` = the backend has proven that another case
/// is another name.
pub(super) fn check(
    backend: &dyn Backend,
    parent: &str,
    (from, to): (&str, &str),
    names: &Names,
    case_sensitive: bool,
) -> Result<Plan, ReplaceSkip> {
    let resolves = |name: &str| match backend.stat(&child_path(parent, name)) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(ReplaceSkip::RenameFailed(error.to_string())),
    };
    if names.contains(to) {
        return Err(ReplaceSkip::NameExists);
    }
    if !case_sensitive && fold(from) == fold(to) {
        // Only the case changes: where the new spelling finds the entry
        // itself, it takes two steps.
        return Ok(if resolves(to)? {
            Plan::ViaInterim
        } else {
            Plan::Direct
        });
    }
    if !case_sensitive && names.has_variant(to) && resolves(to)? {
        return Err(ReplaceSkip::NameExists);
    }
    Ok(Plan::Direct)
}

/// A free interim name beside `from_path`.
pub(super) fn interim(backend: &dyn Backend, from_path: &str) -> Result<String, ReplaceSkip> {
    super::unique_staging_path(backend, from_path, INTERIM_PURPOSE)
        .map_err(|error| ReplaceSkip::RenameFailed(error.to_string()))
}

fn mapped(error: io::Error) -> ReplaceSkip {
    match error.kind() {
        io::ErrorKind::AlreadyExists => ReplaceSkip::NameExists,
        io::ErrorKind::Unsupported => ReplaceSkip::RenameUnsupported,
        _ => ReplaceSkip::RenameFailed(error.to_string()),
    }
}

/// Renames `from_path` to `to_path` without overwriting, through `via`
/// where given. A failed second step is turned back where it can be; the
/// entry may then stay under `via` (the journal names it).
pub(super) fn execute(
    backend: &dyn Backend,
    (from_path, to_path): (&str, &str),
    via: Option<&str>,
) -> Result<(), ReplaceSkip> {
    let Some(via) = via else {
        return backend
            .rename_no_replace(from_path, to_path)
            .map_err(mapped);
    };
    backend.rename_no_replace(from_path, via).map_err(mapped)?;
    if let Err(error) = backend.rename_no_replace(via, to_path) {
        let _ = backend.rename_no_replace(via, from_path);
        return Err(mapped(error));
    }
    Ok(())
}

/// The folder `parent` lists `to` and no longer `from`.
pub(super) fn verified(backend: &dyn Backend, parent: &str, from: &str, to: &str) -> bool {
    Names::list(backend, parent).is_ok_and(|names| names.contains(to) && !names.contains(from))
}

/// Whether `path` exists (errors count as present: nothing is assumed gone).
pub(super) fn present(backend: &dyn Backend, path: &str) -> bool {
    !matches!(backend.stat(path), Err(error) if error.kind() == io::ErrorKind::NotFound)
}
