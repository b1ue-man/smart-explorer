use crate::vfs::{Backend, Scheme, VfsListing, VfsMeta};
use std::collections::HashSet;
use std::io;

/// A local working directory is normally just a starting point. Only a
/// backend that enforces this exact directory makes it a namespace root.
pub(super) fn retained_root(backend: &dyn Backend, path: &str) -> bool {
    backend.is_local()
        && backend.scheme() == Scheme::Local
        && backend.root_confinement(path).is_enforced()
}

/// Include the retained root itself in preflight, never inspect its parent.
pub(super) fn parent_in(backend: &dyn Backend, path: &str) -> Option<String> {
    if retained_root(backend, path) {
        return None;
    }
    super::ops::parent_of(path)
}

#[derive(Clone)]
pub(super) enum DestinationState {
    Missing,
    Directory(VfsMeta),
    File(VfsMeta),
}

pub(super) fn inspect_destination(
    backend: &dyn Backend,
    path: &str,
    source_is_dir: bool,
    force: bool,
) -> Result<DestinationState, String> {
    match backend.stat(path) {
        // Links named in a local destination path were resolved before
        // planning; any link left here would redirect the write.
        Ok(metadata) if metadata.is_symlink => Err(format!(
            "destination {path} is a link; Smart Explorer does not write through it (only links in a local destination path are followed). Name the path the link points to instead."
        )),
        Ok(metadata) if source_is_dir && metadata.is_dir => {
            Ok(DestinationState::Directory(metadata))
        }
        Ok(_) if source_is_dir => Err(format!(
            "destination exists and is not a plain directory: {path}"
        )),
        Ok(metadata) if metadata.is_dir => Err(format!(
            "destination exists and is not a regular file: {path}"
        )),
        Ok(_) if !force => Err(format!("destination exists; pass --force: {path}")),
        Ok(metadata) => Ok(DestinationState::File(metadata)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(DestinationState::Missing),
        Err(error) => Err(format!("cannot inspect destination {path}: {error}")),
    }
}

pub(super) fn validate_destination_state(
    backend: &dyn Backend,
    path: &str,
    expected: &DestinationState,
    must_be_directory: bool,
) -> Result<(), String> {
    match (expected, backend.stat(path)) {
        (DestinationState::Missing, Err(error)) if error.kind() == io::ErrorKind::NotFound => {
            Ok(())
        }
        (DestinationState::Missing, Ok(_)) => {
            Err(format!("destination appeared after preflight: {path}"))
        }
        (DestinationState::Missing, Err(error)) => Err(format!(
            "destination changed after preflight: {path}: {error}"
        )),
        (DestinationState::Directory(before), Ok(after)) if must_be_directory => {
            validate_same_destination(before, &after, path, true)
        }
        (DestinationState::File(before), Ok(after)) if !must_be_directory => {
            validate_same_destination(before, &after, path, false)
        }
        (_, Ok(_)) => Err(format!("destination changed type after preflight: {path}")),
        (_, Err(error)) => Err(format!(
            "destination changed after preflight: {path}: {error}"
        )),
    }
}

pub(super) fn validate_same_source(
    expected: &VfsMeta,
    actual: &VfsMeta,
    path: &str,
) -> Result<(), String> {
    let identity_changed = expected.id != actual.id;
    let time_changed = !expected.is_dir
        && expected.mtime_ms != 0
        && actual.mtime_ms != 0
        && expected.mtime_ms != actual.mtime_ms;
    let hash_changed = !expected.is_dir && expected.content_md5 != actual.content_md5;
    if expected.name != actual.name
        || expected.is_dir != actual.is_dir
        || expected.is_symlink != actual.is_symlink
        || actual.is_symlink
        || (!expected.is_dir && expected.size != actual.size)
        || identity_changed
        || time_changed
        || hash_changed
    {
        Err(format!("source type, identity, or size changed: {path}"))
    } else {
        Ok(())
    }
}

pub(super) fn validate_listing(
    listed: &VfsMeta,
    fresh: &VfsMeta,
    path: &str,
) -> Result<(), String> {
    if listed.name != fresh.name
        || listed.is_dir != fresh.is_dir
        || listed.is_symlink != fresh.is_symlink
        || (!listed.is_dir && listed.size != fresh.size)
        || listed
            .id
            .as_deref()
            .is_some_and(|id| fresh.id.as_deref() != Some(id))
    {
        Err(format!(
            "source changed while it was being preflighted: {path}"
        ))
    } else {
        Ok(())
    }
}

/// A folder listing for the terminal commands. On a local disk the tolerant
/// one: an entry whose name is no path here (not valid Unicode, a name Win32
/// cannot address, U9) is named among the omissions instead of failing the
/// folder. Elsewhere the backend's own listing, unchanged: remote listings
/// keep the names their commands address (Google Drive's projected names).
pub(super) fn listing(backend: &dyn Backend, path: &str) -> io::Result<VfsListing> {
    if backend.scheme() == Scheme::Local && backend.is_local() {
        crate::vfs::list_dir_tolerant(backend, path)
    } else {
        backend.list_dir(path).map(VfsListing::complete)
    }
}

pub(super) fn validate_listed_names(path: &str, listed: &[VfsMeta]) -> Result<(), String> {
    let mut names = HashSet::with_capacity(listed.len());
    for child in listed {
        crate::vfs::validate_child_name(&child.name).map_err(|error| error.to_string())?;
        if !names.insert(child.name.as_str()) {
            return Err(format!(
                "backend returned duplicate child name in {path}: {:?}",
                child.name
            ));
        }
    }
    Ok(())
}

fn validate_same_destination(
    expected: &VfsMeta,
    actual: &VfsMeta,
    path: &str,
    directory: bool,
) -> Result<(), String> {
    let identity_changed = expected.id != actual.id;
    if actual.is_symlink
        || actual.is_dir != directory
        || identity_changed
        || (!directory
            && (expected.size != actual.size
                || (expected.mtime_ms != 0
                    && actual.mtime_ms != 0
                    && expected.mtime_ms != actual.mtime_ms)
                || expected.content_md5 != actual.content_md5))
    {
        Err(format!("destination changed after preflight: {path}"))
    } else {
        Ok(())
    }
}

/// A link where the plan expected a file or directory (it changed after it
/// was listed, or a caller passed an unresolved link root).
pub(super) fn reject_link(metadata: &VfsMeta, path: &str) -> Result<(), String> {
    if metadata.is_symlink {
        Err(format!("link-like source is not copied: {path}"))
    } else {
        Ok(())
    }
}

pub(super) fn metadata_text_bytes(metadata: &VfsMeta) -> u64 {
    (metadata.name.len() as u64)
        .saturating_add(metadata.id.as_ref().map_or(0, |id| id.len() as u64))
        .saturating_add(
            metadata
                .content_md5
                .as_ref()
                .map_or(0, |hash| hash.len() as u64),
        )
}

pub(super) fn join(parent: &str, child: &str) -> String {
    if parent == "/" {
        format!("/{child}")
    } else {
        format!("{}/{}", parent.trim_end_matches('/'), child)
    }
}
