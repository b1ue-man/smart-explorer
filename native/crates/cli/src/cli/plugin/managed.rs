//! Compare-before-replace transactions for our own profile fields and files.
#[cfg(test)]
#[path = "batches_managed_task_tests.rs"]
mod batches_managed_task_tests;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::Path;

pub(super) fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
pub(super) fn read(path: &Path) -> Result<Option<Vec<u8>>, String> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}
pub(super) fn replace(path: &Path, before: Option<&[u8]>, after: &[u8]) -> Result<(), String> {
    if read(path)?.as_deref() != before {
        return Err(format!(
            "integration_conflict: {} changed before replacement",
            path.display()
        ));
    }
    let parent = path.parent().ok_or("integration_parent_missing")?;
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let mut staged = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
    staged
        .write_all(after)
        .and_then(|()| staged.as_file().sync_all())
        .map_err(|e| e.to_string())?;
    if read(path)?.as_deref() != before {
        return Err(format!(
            "integration_conflict: {} changed during staging",
            path.display()
        ));
    }
    staged.persist(path).map_err(|e| e.to_string())?;
    if read(path)?.as_deref() != Some(after) {
        return Err(format!(
            "integration_conflict: {} changed after replacement",
            path.display()
        ));
    }
    Ok(())
}
pub(super) fn lock() -> Result<std::fs::File, String> {
    let root = crate::support_dirs::app_data_dir().join("ai-plugins");
    crate::support_dirs::ensure_private_dir(&root).map_err(|e| e.to_string())?;
    let file = crate::support_dirs::open_private_lock(&root.join("integration.lock"))
        .map_err(|e| e.to_string())?;
    file.try_lock()
        .map_err(|e| format!("integration_busy: {e}"))?;
    Ok(file)
}
pub(super) fn write_set(
    root: &Path,
    files: &[(String, Vec<u8>)],
    mut marker: Value,
) -> Result<(), String> {
    let _lock = lock()?;
    let marker_path = root.join(".se-generated.json");
    let marker_before = read(&marker_path)?;
    let old_marker: Option<Value> = marker_before
        .as_deref()
        .map(serde_json::from_slice)
        .transpose()
        .map_err(|e| format!("integration_conflict: {}: {e}", marker_path.display()))?;
    if old_marker
        .as_ref()
        .and_then(|m| m["installation_id"].as_str())
        .is_some_and(|id| Some(id) != marker["installation_id"].as_str())
    {
        return Err(format!(
            "integration_conflict: {} belongs to a different installation",
            root.display()
        ));
    }
    let mut changes = Vec::new();
    let mut fingerprints = serde_json::Map::new();
    let mut field_fingerprints = serde_json::Map::new();
    for (name, after) in files {
        let path = root.join(name);
        let before = read(&path)?;
        if let Some(before) = &before {
            let expected = old_marker
                .as_ref()
                .and_then(|m| m["fingerprints"][name].as_str());
            let legacy = old_marker
                .as_ref()
                .is_some_and(|m| m.get("schema").is_none())
                && old_marker
                    .as_ref()
                    .is_some_and(|m| super::files::legacy_file_matches(name, before, m));
            if expected != Some(hash(before).as_str())
                && !legacy
                && !old_marker
                    .as_ref()
                    .is_some_and(|m| super::files::own_fields_match(name, before, m))
            {
                return Err(format!(
                    "integration_conflict: {} fingerprint differs",
                    path.display()
                ));
            }
        } else if old_marker.as_ref().is_some_and(|m| {
            m["fingerprints"].get(name).is_some() || m["field_fingerprints"].get(name).is_some()
        }) {
            return Err(format!(
                "integration_conflict: {} was removed",
                path.display()
            ));
        }
        let after = merge_profile(name, before.as_deref(), after, old_marker.as_ref())?;
        if let Some(fields) = super::files::owned_fields_fingerprint(name, &after) {
            field_fingerprints.insert(name.clone(), Value::String(fields));
        } else {
            fingerprints.insert(name.clone(), Value::String(hash(&after)));
        }
        changes.push((path, before, after));
    }
    marker["fingerprints"] = Value::Object(fingerprints);
    marker["field_fingerprints"] = Value::Object(field_fingerprints);
    changes.push((
        marker_path,
        marker_before,
        serde_json::to_vec_pretty(&marker).map_err(|e| e.to_string())?,
    ));
    for (index, (path, before, after)) in changes.iter().enumerate() {
        if let Err(error) = replace(path, before.as_deref(), after) {
            let mut error = error;
            for (path, old, new) in changes[..index].iter().rev() {
                if let Err(failure) = rollback(path, old.as_deref(), new) {
                    error.push_str(&format!("; rollback {}: {failure}", path.display()));
                }
            }
            return Err(error);
        }
    }
    Ok(())
}

// Merge only from the locked snapshot that replace() will compare.
fn merge_profile(
    name: &str,
    before: Option<&[u8]>,
    after: &[u8],
    marker: Option<&Value>,
) -> Result<Vec<u8>, String> {
    let Some(bytes) = before.filter(|_| name.ends_with("/.mcp.json")) else {
        return Ok(after.to_vec());
    };
    if !marker.is_some_and(|m| super::files::own_fields_match(name, bytes, m)) {
        return Err(format!("integration_conflict: {name} command/args"));
    }
    let mut existing: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    let generated: Value = serde_json::from_slice(after).map_err(|e| e.to_string())?;
    let server = super::files::CLAUDE_SERVER;
    for field in ["command", "args"] {
        existing["mcpServers"][server][field] = generated["mcpServers"][server][field].clone();
    }
    serde_json::to_vec_pretty(&existing).map_err(|e| e.to_string())
}

fn rollback(path: &Path, old: Option<&[u8]>, written: &[u8]) -> Result<(), String> {
    let current = read(path)?;
    if current.as_deref() == old {
        return Ok(());
    }
    if current.as_deref() != Some(written) {
        return Err("integration_conflict: changed after write; not restored".into());
    }
    match old {
        Some(bytes) => replace(path, Some(written), bytes),
        None => std::fs::remove_file(path).map_err(|e| e.to_string()),
    }
}
