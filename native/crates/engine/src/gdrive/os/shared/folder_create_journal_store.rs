//! Host filesystem persistence of the Google Drive folder-create journal
//! with private directory (`0o700` / user DACL) and file (`0o600`) permissions
//! (`R2-2-012`).
use std::ffi::OsStr;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::folder_create_journal::{
    generation_key, parse_disk_record, resolved_prefix, serialize_disk_record,
    PendingFolderCreate, MAX_RECORD_BYTES, RECORD_FILE, RECORD_ROOT, STAGED_RECORD_FILE,
};

pub(super) fn record_dir() -> PathBuf {
    crate::support_dirs::app_data_dir()
        .join("gdrive")
        .join(RECORD_ROOT)
}

pub(super) fn active_dir(root: &Path, generation: &str) -> PathBuf {
    root.join(format!("{generation}.pending"))
}

pub(super) fn load(
    root: &Path,
    account_key: &str,
    key: &str,
) -> io::Result<Option<PendingFolderCreate>> {
    load_generations(root, account_key, key, true)
}

fn load_resolved(
    root: &Path,
    account_key: &str,
    key: &str,
) -> io::Result<Option<PendingFolderCreate>> {
    load_generations(root, account_key, key, false)
}

fn load_generations(
    root: &Path,
    account_key: &str,
    key: &str,
    include_active: bool,
) -> io::Result<Option<PendingFolderCreate>> {
    let generation = generation_key(account_key, key);
    let active_name = format!("{generation}.pending");
    let resolved = resolved_prefix(&generation);
    let entries = match std::fs::read_dir(root) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let mut found: Option<PendingFolderCreate> = None;
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let matches = (include_active && name == active_name) || name.starts_with(&resolved);
        if !matches {
            continue;
        }
        if !entry.file_type()?.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Drive folder journal generation is not a directory",
            ));
        }
        let create = load_generation(&entry.path(), account_key, key)?;
        if found.as_ref().is_some_and(|current| current != &create) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Drive folder journal contains conflicting generations",
            ));
        }
        found = Some(create);
    }
    Ok(found)
}

fn load_generation(
    directory: &Path,
    account_key: &str,
    key: &str,
) -> io::Result<PendingFolderCreate> {
    let text =
        crate::support_dirs::read_private_text(&directory.join(RECORD_FILE), MAX_RECORD_BYTES)
            .map_err(|error| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("Drive folder journal generation is incomplete: {error}"),
                )
            })?;
    parse_disk_record(&text, account_key, key)
}

pub(super) fn claim(
    root: &Path,
    proposed: &PendingFolderCreate,
) -> io::Result<(PendingFolderCreate, bool)> {
    crate::support_dirs::ensure_private_dir(root)?;
    if let Some(existing) = load(root, &proposed.account_key, &proposed.key)? {
        return Ok((existing, false));
    }
    let generation = generation_key(&proposed.account_key, &proposed.key);
    let active_name = format!("{generation}.pending");
    let active = active_dir(root, &generation);
    let parent = crate::local_access::DirectoryHandle::open_root(root)?;
    match parent.create_private_child(OsStr::new(&active_name)) {
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            let existing = load(root, &proposed.account_key, &proposed.key)?.ok_or_else(|| {
                io::Error::other("Drive folder reservation disappeared during claim")
            })?;
            return Ok((existing, false));
        }
        Err(error) => return Err(error),
    }

    // Close the scan/create race with a concurrent resolver: if an atomically
    // renamed generation exists, release our still-empty claim and use it.
    match load_resolved(root, &proposed.account_key, &proposed.key) {
        Ok(Some(existing)) => {
            std::fs::remove_dir(&active)?;
            return Ok((existing, false));
        }
        Ok(None) => {}
        Err(error) => {
            let _ = std::fs::remove_dir(&active);
            return Err(error);
        }
    }
    if let Err(error) = write_generation(&active, proposed) {
        let _ = std::fs::remove_file(active.join(STAGED_RECORD_FILE));
        let _ = std::fs::remove_dir(&active);
        return Err(error);
    }
    Ok((proposed.clone(), true))
}

fn write_generation(directory: &Path, create: &PendingFolderCreate) -> io::Result<()> {
    let staged = directory.join(STAGED_RECORD_FILE);
    let bytes = serialize_disk_record(create)?;
    let mut file = crate::support_dirs::create_private_file(&staged)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(staged, directory.join(RECORD_FILE))
}

pub(super) fn clear(root: &Path, expected: &PendingFolderCreate) -> io::Result<()> {
    let generation = generation_key(&expected.account_key, &expected.key);
    let active = active_dir(root, &generation);
    let tombstone = unique_tombstone(root, &generation)?;
    match std::fs::rename(&active, &tombstone) {
        Ok(()) => clear_generation(&tombstone, expected)?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }

    // A crash after the rename leaves a discoverable resolved generation. A
    // later exact-ID reconciliation clears it here without touching any newer
    // active generation at the original path.
    let prefix = resolved_prefix(&generation);
    let entries = match std::fs::read_dir(root) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    for entry in entries {
        let entry = entry?;
        if entry.file_name().to_string_lossy().starts_with(&prefix) {
            clear_generation(&entry.path(), expected)?;
        }
    }
    Ok(())
}

fn clear_generation(directory: &Path, expected: &PendingFolderCreate) -> io::Result<()> {
    let moved = load_generation(directory, &expected.account_key, &expected.key)?;
    if &moved != expected {
        return Err(io::Error::other(
            "refusing to clear a different Drive folder reservation generation",
        ));
    }
    let mut saw_record = false;
    for entry in std::fs::read_dir(directory)? {
        let entry = entry?;
        if entry.file_name() != RECORD_FILE || !entry.file_type()?.is_file() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Drive folder journal generation contains an unexpected entry",
            ));
        }
        saw_record = true;
    }
    if !saw_record {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Drive folder journal generation has no record",
        ));
    }
    // Remove only the validated leaf and then the now-empty directory. Never
    // recurse through an attacker-controlled link/reparse child.
    std::fs::remove_file(directory.join(RECORD_FILE))?;
    std::fs::remove_dir(directory)
}

pub(super) fn unique_tombstone(root: &Path, generation: &str) -> io::Result<PathBuf> {
    static NEXT_TOMBSTONE: AtomicU64 = AtomicU64::new(0);

    for _ in 0..1_000 {
        let nonce = NEXT_TOMBSTONE.fetch_add(1, Ordering::Relaxed);
        let path = root.join(format!(
            "{}.resolved-{}-{nonce:016x}",
            generation,
            std::process::id()
        ));
        match std::fs::symlink_metadata(&path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(path),
            Ok(_) => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "could not allocate Drive folder-journal tombstone",
    ))
}
