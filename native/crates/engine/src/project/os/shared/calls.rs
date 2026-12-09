//! Notes of allowed se writes into work folders (plan C6 (c)): Claude Code
//! sends the ID of every tool call to the MCP server
//! (`_meta["claudecode/toolUseId"]`) and the same ID to the PostToolUse hook
//! (`tool_use_id`). The MCP server, which knows the resolved target, notes
//! `<AD>/projects/calls/<tool_use_id>.json` with the project ID; the hook
//! takes the note and marks its session as taking part in the order.
use std::io;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

use super::store::ProjectStore;

/// Notes older than this are removed (C6: „Dateien älter als 1 h“).
pub const CALL_MAX_AGE: Duration = Duration::from_secs(60 * 60);
const CALLS_DIR: &str = "calls";
const MAX_ID_LEN: usize = 200;

#[derive(Debug, Serialize, Deserialize)]
struct CallNote {
    project_id: String,
}

/// A tool-use ID usable as a file name (letters, digits, `_`, `-`).
pub fn valid_call_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID_LEN
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn note_path(store: &ProjectStore, tool_use_id: &str) -> io::Result<PathBuf> {
    if !valid_call_id(tool_use_id) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "ungültige Werkzeugaufruf-Kennung",
        ));
    }
    Ok(store
        .dir()
        .join(CALLS_DIR)
        .join(format!("{tool_use_id}.json")))
}

/// Notes that the tool call `tool_use_id` wrote into a work folder of
/// `project_id` (MCP server, after the allowed write).
pub fn note_call(store: &ProjectStore, tool_use_id: &str, project_id: &str) -> io::Result<()> {
    let path = note_path(store, tool_use_id)?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let bytes = serde_json::to_vec(&CallNote {
        project_id: project_id.to_owned(),
    })
    .map_err(io::Error::other)?;
    let stage = path.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&stage, bytes)?;
    std::fs::rename(&stage, &path).inspect_err(|_| {
        let _ = std::fs::remove_file(&stage);
    })
}

/// Takes the note of `tool_use_id` (hook): its project ID, and the note is
/// gone. `None` without a note or with an unreadable one.
pub fn take_call(store: &ProjectStore, tool_use_id: &str) -> Option<String> {
    let path = note_path(store, tool_use_id).ok()?;
    let bytes = std::fs::read(&path).ok()?;
    let _ = std::fs::remove_file(&path);
    serde_json::from_slice::<CallNote>(&bytes)
        .ok()
        .map(|note| note.project_id)
}

/// Removes notes older than [`CALL_MAX_AGE`]; returns how many.
pub fn sweep_calls(store: &ProjectStore) -> usize {
    let Ok(entries) = std::fs::read_dir(store.dir().join(CALLS_DIR)) else {
        return 0;
    };
    let now = SystemTime::now();
    let mut removed = 0;
    for entry in entries.flatten() {
        let old = entry
            .metadata()
            .and_then(|meta| meta.modified())
            .is_ok_and(|modified| now.duration_since(modified).unwrap_or_default() > CALL_MAX_AGE);
        if old && std::fs::remove_file(entry.path()).is_ok() {
            removed += 1;
        }
    }
    removed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_sync_task_call_notes_are_taken_once() {
        let dir = tempfile::tempdir().unwrap();
        let store = ProjectStore::at(dir.path().join("projects"));
        note_call(&store, "toolu_01AbC-x", "p1").unwrap();
        assert_eq!(take_call(&store, "toolu_01AbC-x").as_deref(), Some("p1"));
        assert_eq!(take_call(&store, "toolu_01AbC-x"), None);
        assert!(note_call(&store, "../x", "p1").is_err());
        assert!(note_call(&store, "", "p1").is_err());
        assert_eq!(sweep_calls(&store), 0);
    }
}
