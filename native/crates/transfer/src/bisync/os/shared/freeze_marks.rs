//! Project Sync: freeze marks per pair lock id (plan C4 „Einfrier-Marken“).
//!
//! A mark is the file `<sync data>/project-frozen/<lock_id>.<reason>`, one
//! file per cause (`hub` or `member-<16 hex>`), created with `create_new` and
//! removed with `remove_file`: no cause ever rewrites another cause's file.
//! Only the project module of the hub device sets and clears marks; every
//! writing taker of the pair lock checks them (`PairLock::acquire`).
use serde::{Deserialize, Serialize};
use std::io::{self, Write};
use std::path::PathBuf;
use std::time::SystemTime;

/// Longest accepted lock identity (hex digits), as the pair lock.
const MAX_ID_LEN: usize = 64;
/// Longest accepted reason.
const MAX_REASON_LEN: usize = 64;
/// Largest mark content read back.
const MAX_MARK_BYTES: u64 = 64 * 1024;

/// What a mark records about the work that froze the pair.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FreezeInfo {
    pub project_id: String,
    pub project_name: String,
    pub device_name: String,
    pub goal: String,
    pub since_ms: i64,
}

/// One present mark of a pair.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FreezeMark {
    /// `hub` or `member-<16 hex>`.
    pub reason: String,
    /// The recorded work; `None` when the content is unreadable (still a
    /// mark: a half-written or damaged file freezes all the same).
    pub info: Option<FreezeInfo>,
    /// Modification time of the mark file, when the file system reports one.
    pub modified: Option<SystemTime>,
}

impl FreezeMark {
    /// The refusal a writing taker of the pair lock returns for this mark.
    pub fn refusal(&self) -> super::FrozenPair {
        match &self.info {
            Some(info) => super::FrozenPair::new(
                info.project_name.clone(),
                info.device_name.clone(),
                info.goal.clone(),
            ),
            None => super::FrozenPair::from_text(format!(
                "Eingefroren: Projekt-Arbeit läuft (Marke „{}“ unlesbar) – nach `submit` wieder möglich",
                self.reason
            )),
        }
    }
}

/// Sets the mark `reason` of the pair `lock_id`. Atomic (`create_new`); an
/// existing mark of the same reason counts as set (`Ok`).
pub fn set(lock_id: &str, reason: &str, info: &FreezeInfo) -> io::Result<()> {
    let path = mark_path(lock_id, reason)?;
    let bytes = serde_json::to_vec_pretty(info).map_err(io::Error::other)?;
    let mut file = match crate::support_dirs::create_private_file(&path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => return Ok(()),
        Err(error) => return Err(error),
    };
    let written = file.write_all(&bytes).and_then(|()| file.sync_all());
    if let Err(error) = written {
        drop(file);
        // A failed set leaves no half mark behind; the caller sets it again.
        let _ = std::fs::remove_file(&path);
        return Err(error);
    }
    Ok(())
}

/// Removes the mark `reason` of the pair `lock_id`; an absent mark is `Ok`.
pub fn clear(lock_id: &str, reason: &str) -> io::Result<()> {
    match std::fs::remove_file(mark_path(lock_id, reason)?) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

/// Every present mark of the pair `lock_id`, ordered by reason.
pub fn reasons(lock_id: &str) -> io::Result<Vec<FreezeMark>> {
    let id = checked_id(lock_id)?;
    Ok(all()?
        .into_iter()
        .filter(|(mark_id, _)| *mark_id == id)
        .map(|(_, mark)| mark)
        .collect())
}

/// Every present mark of every pair, as `(lock_id, mark)`, for cleaning up
/// marks whose project or work no longer exists.
pub fn all() -> io::Result<Vec<(String, FreezeMark)>> {
    let dir = marks_dir();
    let entries = match std::fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut marks = Vec::new();
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        let Some((id, reason)) = name.split_once('.') else {
            continue;
        };
        if checked_id(id).ok().as_deref() != Some(id) || check_reason(reason).is_err() {
            continue;
        }
        let path = entry.path();
        let modified = match std::fs::symlink_metadata(&path) {
            Ok(meta) if meta.is_file() => meta.modified().ok(),
            Ok(_) => continue,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(_) => None,
        };
        let info = match crate::support_dirs::read_private_text(&path, MAX_MARK_BYTES) {
            Ok(text) => serde_json::from_str::<FreezeInfo>(&text).ok(),
            // Cleared between the listing and the read: no longer a mark.
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(_) => None,
        };
        marks.push((
            id.to_string(),
            FreezeMark {
                reason: reason.to_string(),
                info,
                modified,
            },
        ));
    }
    marks.sort_by(|left, right| (&left.0, &left.1.reason).cmp(&(&right.0, &right.1.reason)));
    Ok(marks)
}

fn marks_dir() -> PathBuf {
    crate::support_dirs::sync_data_dir().join("project-frozen")
}

fn mark_path(lock_id: &str, reason: &str) -> io::Result<PathBuf> {
    let id = checked_id(lock_id)?;
    check_reason(reason)?;
    Ok(marks_dir().join(format!("{id}.{reason}")))
}

/// A pair lock id: hex digits only, lower case (as `PairLock` stores it).
fn checked_id(lock_id: &str) -> io::Result<String> {
    if lock_id.is_empty()
        || lock_id.len() > MAX_ID_LEN
        || !lock_id.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "invalid freeze mark lock id",
        ));
    }
    Ok(lock_id.to_ascii_lowercase())
}

/// A reason: lower-case letters, digits and `-` only, so it holds no path
/// separator, no `.` (and therefore no `..`) and no drive or stream syntax.
fn check_reason(reason: &str) -> io::Result<()> {
    if reason.is_empty()
        || reason.len() > MAX_REASON_LEN
        || !reason
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "invalid freeze mark reason",
        ));
    }
    Ok(())
}

#[cfg(test)]
#[path = "freeze_marks_tests.rs"]
mod tests;
