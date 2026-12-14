//! Antigravity (AGY) `hooks.json` generation, installation, uninstallation,
//! and status verification (plan `docs/plaene/2026-12-14-projektordner-schutz/plan.md`,
//! contract `docs/refs/agy-hooks-contract-2026-12-14.md`).
//!
//! Reuses `hook_program`, `TIMEOUT_SECONDS`, `sh_quote`, `cmd_quote`, and
//! `cmd_program` from `hook_install.rs` so all hosts share one quoting and
//! installation-path source.
use super::hook_install::{cmd_program, cmd_quote, hook_program, sh_quote, TIMEOUT_SECONDS};
use serde_json::{json, Map, Value};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Top-level hook key Smart Explorer manages in AGY `hooks.json`.
pub(in crate::cli) const AGY_HOOK_NAME: &str = "smart-explorer";

/// `PostToolUse` matcher for AGY write tools and SE MCP calls.
pub(in crate::cli) const AGY_POST_MATCHER: &str =
    "^(write_file|edit_file|write_to_file|replace_file_content|multi_replace_file_content|apply_patch|call_mcp_tool|mcp_.*smart.explorer.*)$";

/// Default user-level AGY hooks file (`~/.gemini/config/hooks.json`).
/// Never invents undocumented environment overrides; callers can pass `--path`
/// for isolated session homes.
pub(in crate::cli) fn default_hooks_path() -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| {
            "HOME/USERPROFILE ist nicht gesetzt – Pfad explizit mit `--path` angeben.".to_string()
        })?;
    Ok(home.join(".gemini").join("config").join("hooks.json"))
}

/// Shell command executed by AGY (`sh -c` on Unix, `cmd /c` on Windows).
/// When the `se` binary was uninstalled, exits 0 without blocking AGY.
pub(in crate::cli) fn agy_command(executable: &Path, windows: bool) -> String {
    let resolved = hook_program(executable);
    let exe = resolved.to_string_lossy();
    if windows {
        let program = cmd_program(&exe);
        let delayed = program.contains('!') && crate::cli::os::cmd_delayed_expansion();
        let quoted = cmd_quote(program, delayed);
        format!("if not exist {quoted} exit /b 0 & {quoted} hook agy")
    } else {
        let quoted = sh_quote(&exe);
        format!("[ -x {quoted} ] || exit 0; exec {quoted} hook agy")
    }
}

/// One AGY command handler entry.
pub(in crate::cli) fn agy_handler(executable: &Path, windows: bool) -> Value {
    json!({
        "type": "command",
        "command": agy_command(executable, windows),
        "timeout": TIMEOUT_SECONDS,
    })
}

/// The `"smart-explorer"` hook entry inside AGY `hooks.json`:
/// grouped `PreToolUse` (`*`), grouped `PostToolUse`, flat `Stop`.
pub(in crate::cli) fn agy_entry(executable: &Path, windows: bool) -> Value {
    let handler = agy_handler(executable, windows);
    json!({
        "PreToolUse": [{"matcher": "*", "hooks": [handler.clone()]}],
        "PostToolUse": [{"matcher": AGY_POST_MATCHER, "hooks": [handler.clone()]}],
        "Stop": [handler],
    })
}

/// Standalone AGY `hooks.json` document containing only Smart Explorer.
pub(in crate::cli) fn agy_hooks_document(executable: &Path, windows: bool) -> Value {
    json!({ AGY_HOOK_NAME: agy_entry(executable, windows) })
}

/// Idempotently installs or updates the `"smart-explorer"` entry in `path`,
/// preserving all foreign top-level hook entries verbatim.
pub(in crate::cli) fn install_at(path: &Path, executable: &Path) -> Result<Value, String> {
    let program = hook_program(executable);
    let mut root = read_object_or_empty(path)?;
    let entry = agy_entry(&program, cfg!(windows));
    let changed = root.get(AGY_HOOK_NAME) != Some(&entry);
    root.insert(AGY_HOOK_NAME.into(), entry);
    if changed || !path.exists() {
        write_atomic(path, &Value::Object(root))?;
    }
    Ok(json!({
        "host": "agy",
        "installed": true,
        "changed": changed,
        "path": path,
        "hook_program": program,
    }))
}

/// Removes only the `"smart-explorer"` entry from `path`, keeping foreign
/// hook entries intact (removes the file only if no other entries remain).
pub(in crate::cli) fn uninstall_at(path: &Path) -> Result<Value, String> {
    if !path.exists() {
        return Ok(json!({
            "host": "agy",
            "installed": false,
            "removed": false,
            "path": path,
        }));
    }
    let mut root = read_object_or_empty(path)?;
    let removed = root.remove(AGY_HOOK_NAME).is_some();
    if removed {
        if root.is_empty() {
            std::fs::remove_file(path)
                .map_err(|e| format!("{}: {e}", path.display()))?;
        } else {
            write_atomic(path, &Value::Object(root))?;
        }
    }
    Ok(json!({
        "host": "agy",
        "installed": false,
        "removed": removed,
        "path": path,
    }))
}

/// Inspects `path` and classifies Smart Explorer's AGY hook installation:
/// `"current"`, `"disabled"` (`"enabled": false`), `"outdated"`, `"absent"`,
/// `"conflict"` (invalid JSON or non-object), or `"unreadable"`.
pub(in crate::cli) fn status_at(path: &Path, executable: &Path) -> Value {
    let program = hook_program(executable);
    let expected = agy_entry(&program, cfg!(windows));
    let state = match std::fs::read(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => "absent",
        Err(_) => "unreadable",
        Ok(bytes) => match serde_json::from_slice::<Value>(&bytes) {
            Ok(Value::Object(map)) => match map.get(AGY_HOOK_NAME) {
                None => "absent",
                Some(entry) if entry.get("enabled") == Some(&Value::Bool(false)) => "disabled",
                Some(entry) if *entry == expected => "current",
                Some(_) => "outdated",
            },
            _ => "conflict",
        },
    };
    json!({
        "host": "agy",
        "state": state,
        "installed": state == "current",
        "path": path,
        "hook_program": program,
    })
}

fn read_object_or_empty(path: &Path) -> Result<Map<String, Value>, String> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Map::new()),
        Err(error) => return Err(format!("{}: {error}", path.display())),
    };
    if bytes.iter().all(u8::is_ascii_whitespace) {
        return Ok(Map::new());
    }
    match serde_json::from_slice::<Value>(&bytes) {
        Ok(Value::Object(map)) => Ok(map),
        Ok(_) => Err(format!(
            "integration_conflict: {} ist kein JSON-Objekt",
            path.display()
        )),
        Err(error) => Err(format!(
            "integration_conflict: {} ist kein gültiges JSON: {error}",
            path.display()
        )),
    }
}

fn write_atomic(path: &Path, value: &Value) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("{}: kein Elternordner", path.display()))?;
    std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    let mut bytes = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
    bytes.push(b'\n');
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "hooks.json".into());
    let stage = parent.join(format!(".{name}.{}.se-staged", std::process::id()));
    let write = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&stage)
        .and_then(|mut file| file.write_all(&bytes).and_then(|()| file.sync_all()))
        .and_then(|()| std::fs::rename(&stage, path));
    if let Err(error) = write {
        let _ = std::fs::remove_file(&stage);
        return Err(format!("{}: {error}", path.display()));
    }
    Ok(())
}
