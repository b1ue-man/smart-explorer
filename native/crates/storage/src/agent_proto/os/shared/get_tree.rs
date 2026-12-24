//! Bounded, link-free local subtree collection and streaming (`GetTree`).
use std::collections::HashSet;
use std::io::{self, Read};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use super::super::fs::{is_pseudo_dir, systemtime_ms};
use super::super::local_platform;
use super::super::promotion::validate_destination_root;
use super::super::put_tree::TreeManifestValidator;
use super::super::session::{emit, Sink};
use super::super::{Frame, ValidatedRelativePath, CHUNK};

#[derive(Clone)]
pub struct LocalTreeEntry {
    pub relative: ValidatedRelativePath,
    pub is_dir: bool,
    pub size: u64,
    pub mtime_ms: i64,
    identity: Option<local_platform::FileIdentity>,
    modified: Option<std::time::SystemTime>,
}

/// Build a bounded, link-free manifest before emitting the first tree frame.
pub fn collect_local_tree(root: &Path, cancel: &AtomicBool) -> io::Result<Vec<LocalTreeEntry>> {
    validate_destination_root(root)?;
    let root_metadata = std::fs::symlink_metadata(root)?;
    if local_platform::metadata_is_link_like(root, &root_metadata) || !root_metadata.is_dir()
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "bulk source root must be a plain directory",
        ));
    }
    if root.to_str().is_some_and(is_pseudo_dir) {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "bulk transfer of a pseudo-filesystem is unsupported",
        ));
    }

    let mut manifest = TreeManifestValidator::default();
    let mut entries = Vec::new();
    let mut stack = vec![String::new()];
    while let Some(parent_relative) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "bulk source collection canceled",
            ));
        }
        let directory = if parent_relative.is_empty() {
            root.to_path_buf()
        } else {
            ValidatedRelativePath::parse(&parent_relative)?.join_local(root)
        };
        let directory_metadata = std::fs::symlink_metadata(&directory)?;
        if local_platform::metadata_is_link_like(&directory, &directory_metadata)
            || !directory_metadata.is_dir()
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "bulk source directory changed type during preflight",
            ));
        }
        let mut child_names = HashSet::new();
        for entry in std::fs::read_dir(&directory)? {
            if cancel.load(Ordering::Relaxed) {
                return Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    "bulk source collection canceled",
                ));
            }
            let entry = entry?;
            let name = entry.file_name().into_string().map_err(|_| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    "bulk source name is not valid UTF-8",
                )
            })?;
            ValidatedRelativePath::parse(&name)?;
            if !child_names.insert(name.clone()) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "bulk source directory contains duplicate child names",
                ));
            }
            let relative_text = if parent_relative.is_empty() {
                name
            } else {
                format!("{parent_relative}/{name}")
            };
            let relative = ValidatedRelativePath::parse(&relative_text)?;
            let path = entry.path();
            let metadata = std::fs::symlink_metadata(&path)?;
            if local_platform::metadata_is_link_like(&path, &metadata) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("bulk source contains a link-like entry: {relative_text}"),
                ));
            }
            if metadata.is_dir() {
                if path.to_str().is_some_and(is_pseudo_dir) {
                    return Err(io::Error::new(
                        io::ErrorKind::Unsupported,
                        "bulk source contains a pseudo-filesystem",
                    ));
                }
                manifest.record(&relative, true)?;
                entries.push(LocalTreeEntry {
                    relative,
                    is_dir: true,
                    size: 0,
                    mtime_ms: 0,
                    identity: None,
                    modified: None,
                });
                stack.push(relative_text);
            } else if metadata.is_file() {
                let file = std::fs::File::open(&path)?;
                let opened_metadata = file.metadata()?;
                let identity = local_platform::file_identity(&file)?;
                if !local_platform::path_matches_identity(&path, identity)? {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "bulk source changed identity during preflight",
                    ));
                }
                manifest.record(&relative, false)?;
                entries.push(LocalTreeEntry {
                    relative,
                    is_dir: false,
                    size: opened_metadata.len(),
                    mtime_ms: opened_metadata
                        .modified()
                        .ok()
                        .map(systemtime_ms)
                        .unwrap_or(0),
                    identity: Some(identity),
                    modified: opened_metadata.modified().ok(),
                });
            } else {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("bulk source contains a special entry: {relative_text}"),
                ));
            }
        }
        let after = std::fs::symlink_metadata(&directory)?;
        if local_platform::metadata_is_link_like(&directory, &after) || !after.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "bulk source directory changed type during preflight",
            ));
        }
    }
    Ok(entries)
}

pub fn open_local_tree_file(root: &Path, entry: &LocalTreeEntry) -> io::Result<std::fs::File> {
    validate_local_source_ancestors(root, entry)?;
    let path = entry.relative.join_local(root);
    let expected = entry
        .identity
        .ok_or_else(|| io::Error::other("bulk directory cannot be opened as a file"))?;
    let link_metadata = std::fs::symlink_metadata(&path)?;
    if local_platform::metadata_is_link_like(&path, &link_metadata)
        || !link_metadata.is_file()
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "bulk source changed into a link or non-file",
        ));
    }
    let file = std::fs::File::open(&path)?;
    let metadata = file.metadata()?;
    if local_platform::file_identity(&file)? != expected
        || metadata.len() != entry.size
        || metadata.modified().ok() != entry.modified
        || !local_platform::path_matches_identity(&path, expected)?
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "bulk source changed before it was read",
        ));
    }
    Ok(file)
}

pub fn finish_local_tree_file(
    root: &Path,
    entry: &LocalTreeEntry,
    file: &std::fs::File,
    sent: u64,
) -> io::Result<()> {
    validate_local_source_ancestors(root, entry)?;
    let path = entry.relative.join_local(root);
    let expected = entry
        .identity
        .ok_or_else(|| io::Error::other("bulk directory was read as a file"))?;
    let metadata = file.metadata()?;
    let link_metadata = std::fs::symlink_metadata(&path)?;
    if sent != entry.size
        || metadata.len() != entry.size
        || metadata.modified().ok() != entry.modified
        || local_platform::file_identity(file)? != expected
        || local_platform::metadata_is_link_like(&path, &link_metadata)
        || !local_platform::path_matches_identity(&path, expected)?
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "bulk source changed while it was read",
        ));
    }
    Ok(())
}

fn validate_local_source_ancestors(root: &Path, entry: &LocalTreeEntry) -> io::Result<()> {
    validate_destination_root(root)?;
    let mut current = root.to_path_buf();
    let root_metadata = std::fs::symlink_metadata(&current)?;
    if local_platform::metadata_is_link_like(root, &root_metadata) || !root_metadata.is_dir()
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "bulk source root changed into a link or non-directory",
        ));
    }
    let components: Vec<&str> = entry.relative.as_str().split('/').collect();
    for component in components.iter().take(components.len().saturating_sub(1)) {
        current.push(component);
        let metadata = std::fs::symlink_metadata(&current)?;
        if local_platform::metadata_is_link_like(&current, &metadata) || !metadata.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "bulk source ancestor changed into a link or non-directory",
            ));
        }
    }
    Ok(())
}

/// Stream an entire subtree down after a bounded, link-free preflight.
pub fn handle_get_tree(sink: &Sink, id: u64, root: &str, cancel: &AtomicBool) -> io::Result<()> {
    let entries = collect_local_tree(Path::new(root), cancel)?;
    let mut buffer = vec![0u8; CHUNK];
    for entry in entries {
        if cancel.load(Ordering::Relaxed) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "agent get-tree canceled",
            ));
        }
        emit(
            sink,
            id,
            &Frame::TreeEntry {
                rel: entry.relative.as_str().to_string(),
                is_dir: entry.is_dir,
                size: entry.size,
                mtime_ms: entry.mtime_ms,
            },
        )?;
        if entry.is_dir {
            continue;
        }
        let mut file = open_local_tree_file(Path::new(root), &entry)?;
        let mut sent = 0u64;
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    "agent get-tree canceled",
                ));
            }
            let read = file.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            emit(sink, id, &Frame::Data(buffer[..read].to_vec()))?;
            sent = sent
                .checked_add(read as u64)
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "file size overflow"))?;
        }
        finish_local_tree_file(Path::new(root), &entry, &file, sent)?;
    }
    emit(sink, id, &Frame::End)
}
