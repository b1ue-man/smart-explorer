//! Claude Code: a local marketplace with the Smart Explorer plugin, added and
//! installed through `claude plugin …` (docs/refs/claude-code-plugins-mcp-2026-10-12.md §2).
use super::files::{self, MARKETPLACE};
use super::host_cli;
use crate::cli::hook::hook_harden;
use serde_json::{json, Value};
use std::path::Path;

pub(super) const PLUGIN_ID: &str = "smart-explorer@smart-explorer";

pub(super) fn install(executable: &Path) -> Result<Value, String> {
    let root = files::write_claude(executable)?;
    let root_text = root.to_string_lossy().into_owned();
    let Some(claude) = host_cli::find("claude") else {
        return Ok(json!({
            "host": "claude",
            "installed": false,
            "files": root,
            "error": "Claude Code (`claude`) was not found on PATH",
            "next": [
                format!("claude plugin marketplace add \"{root_text}\""),
                format!("claude plugin install {PLUGIN_ID}"),
            ],
        }));
    };
    // Never remove an existing host registration as an installation step.
    // A conflicting marketplace remains visible for explicit repair.
    let added = host_cli::run(
        &claude,
        &[
            "plugin",
            "marketplace",
            "add",
            root_text.as_str(),
            "--scope",
            "user",
        ],
    )?;
    if !added.success && !marketplace_is_ours(&claude, &root)? {
        return Err(format!(
            "`claude plugin marketplace add` failed ({})",
            added.detail()
        ));
    }
    let installed = host_cli::run(
        &claude,
        &["plugin", "install", PLUGIN_ID, "--scope", "user", "-y"],
    )?;
    if !installed.success {
        return Err(format!(
            "`claude plugin install {PLUGIN_ID}` failed ({})",
            installed.detail()
        ));
    }
    // `plugin install` keeps an older recorded copy as it is.
    let recorded = sync_recorded_copy_with(&claude);
    Ok(json!({
        "host": "claude",
        "installed": true,
        "cli": claude,
        "files": root,
        "tools": format!("mcp__plugin_smart-explorer_{}__<tool>", files::CLAUDE_SERVER),
        "managed_hooks": hook_harden::refresh_if_needed(),
        "recorded_copy": recorded,
        "next": "Start a new Claude Code session (or run /reload-plugins) to load the Smart Explorer tools.",
    }))
}

pub(super) fn uninstall() -> Result<Value, String> {
    // Removing the plugin takes its lockdown hook along: the user confirms it.
    hook_harden::confirm_if_locked(
        "Smart Explorer: Plugin aus Claude Code entfernen, obwohl eine Maskenliste Ordner schützt",
    )?;
    let managed_hooks = hook_harden::remove(true, false);
    let root = files::claude_marketplace_dir();
    if files::generated_files_absent(&root)? {
        return Ok(
            json!({"host":"claude","removed_files":false,"steps":[],"managed_hooks":managed_hooks}),
        );
    }
    files::verify_owned(&root)?;
    let mut host = Vec::new();
    if let Some(claude) = host_cli::find("claude") {
        if !marketplace_is_ours(&claude, &root)? {
            return Err(
                "integration_conflict: Claude marketplace points to an unowned source".into(),
            );
        }
        for args in [
            &["plugin", "uninstall", PLUGIN_ID, "--scope", "user", "-y"][..],
            &["plugin", "marketplace", "remove", MARKETPLACE][..],
        ] {
            let output = host_cli::run(&claude, args)?;
            if !output.success {
                return Err(format!(
                    "Claude removal failed ({}); generated ownership files retained for retry",
                    output.detail()
                ));
            }
            host.push(json!({
                "command": format!("claude {}", args.join(" ")),
                "ok": output.success,
                "detail": output.detail(),
            }));
        }
    }
    let removed = files::remove_generated(&files::claude_marketplace_dir())?;
    Ok(
        json!({ "host": "claude", "removed_files": removed, "steps": host, "managed_hooks": managed_hooks }),
    )
}

pub(super) fn status(executable: &Path) -> Value {
    let cli = host_cli::find("claude");
    let listed = cli
        .as_ref()
        .and_then(|claude| host_cli::run(claude, &["plugin", "list", "--json"]).ok())
        .map(|output| output.success && output.stdout.contains(files::PLUGIN));
    json!({
        "host": "claude",
        "cli": cli,
        "plugin_listed": listed,
        "files": files::generated_state(Some(files::claude_marketplace_dir()), executable),
    })
}

/// Brings Claude Code's recorded copy of the plugin to the generated files
/// (user 2026-11-30: after updates se was missing in the agents, and Claude
/// Desktop failed to start it). `claude plugin install` copies a plugin of a
/// folder marketplace into `~/.claude/plugins/cache/…/<version>` and records
/// that version; a later `install` keeps the old copy. Claude Code 2.1.332
/// loads a folder plugin in place, but the Claude Code inside Claude Desktop
/// (2.1.330 on 2026-11-30) and Claude Desktop's shared server pool start the
/// recorded copy: on one device that was still 0.5.182 with `se mcp` of the
/// installed program, which every update ends, instead of the launcher that
/// keeps the connection. `marketplace update` and `plugin update` copy the
/// current files again. Runs only when the recorded version differs; a user
/// who removed the plugin is not given it back. Called by `se plugin
/// refresh` (after every update and in the background of each MCP start).
pub(super) fn sync_recorded_copy() -> Value {
    match recorded_version() {
        None => return json!("not_installed"),
        Some(version) if version == env!("CARGO_PKG_VERSION") => return json!("current"),
        Some(_) => {}
    }
    match host_cli::find("claude") {
        Some(claude) => sync_recorded_copy_with(&claude),
        None => json!("claude_not_found"),
    }
}

fn sync_recorded_copy_with(claude: &Path) -> Value {
    let Some(before) = recorded_version() else {
        return json!("not_installed");
    };
    if before == env!("CARGO_PKG_VERSION") {
        return json!("current");
    }
    let steps: [&[&str]; 2] = [
        &["plugin", "marketplace", "update", MARKETPLACE],
        &[
            "plugin", "update", PLUGIN_ID, "--scope", "user", "-y", "--json",
        ],
    ];
    for step in steps {
        match host_cli::run(claude, step) {
            Ok(output) if output.success => {}
            Ok(output) => {
                return json!({"from": before, "error": format!("`claude {}` failed ({})", step.join(" "), output.detail())})
            }
            Err(error) => return json!({"from": before, "error": error}),
        }
    }
    json!({"from": before, "to": recorded_version()})
}

/// The version of the copy Claude Code starts for the user-scope plugin:
/// the `plugin.json` inside the recorded `installPath` (Claude Code decides
/// an update by that folder, not by the recorded `version` field), else the
/// recorded version.
fn recorded_version() -> Option<String> {
    let base = std::env::var_os("CLAUDE_CONFIG_DIR")
        .filter(|value| !value.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| crate::support_dirs::home_dir().map(|home| home.join(".claude")))?;
    let text = std::fs::read_to_string(base.join("plugins").join("installed_plugins.json")).ok()?;
    let (version, install_path) = recorded_in(&serde_json::from_str(&text).ok()?)?;
    let copy = install_path
        .map(|path| Path::new(&path).join(".claude-plugin").join("plugin.json"))
        .and_then(|manifest| std::fs::read_to_string(manifest).ok())
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|manifest| manifest["version"].as_str().map(str::to_string));
    Some(copy.unwrap_or(version))
}

/// The user-scope version and copy folder of `PLUGIN_ID` in an
/// `installed_plugins.json` (schema 2: `plugins.<id>` is a list of
/// installations per scope).
fn recorded_in(registry: &Value) -> Option<(String, Option<String>)> {
    let entry = registry["plugins"][PLUGIN_ID]
        .as_array()?
        .iter()
        .find(|entry| entry["scope"] == "user")?;
    Some((
        entry["version"].as_str()?.to_string(),
        entry["installPath"].as_str().map(str::to_string),
    ))
}

fn marketplace_is_ours(cli: &std::path::Path, root: &Path) -> Result<bool, String> {
    let listed = host_cli::run(cli, &["plugin", "marketplace", "list", "--json"])?;
    if !listed.success {
        return Err(format!(
            "cannot verify Claude marketplace ownership ({})",
            listed.detail()
        ));
    }
    let value: Value = serde_json::from_str(&listed.stdout)
        .map_err(|_| "integration_conflict: Claude marketplace listing schema unsupported")?;
    Ok(listing_names(&value, root))
}

/// Whether a `claude plugin marketplace list --json` listing has the
/// marketplace `MARKETPLACE` on the folder `root`.
fn listing_names(value: &Value, root: &Path) -> bool {
    fn matches(value: &Value, root: &Path) -> bool {
        match value {
            Value::Array(values) => values.iter().any(|value| matches(value, root)),
            Value::Object(map) => {
                let name = map.get("name").and_then(Value::as_str);
                // The folder of a directory marketplace: `source.path` (older
                // listings), `path` next to `"source": "directory"` (Claude
                // Code 2.1.332), or `source` itself when it is a path.
                let source = map
                    .get("source")
                    .and_then(|s| s.get("path"))
                    .and_then(Value::as_str)
                    .or_else(|| map.get("path").and_then(Value::as_str))
                    .or_else(|| {
                        map.get("source")
                            .and_then(Value::as_str)
                            .filter(|s| Path::new(s).is_absolute())
                    });
                (name == Some(MARKETPLACE)
                    && source.is_some_and(|s| same_folder(Path::new(s), root)))
                    || map.values().any(|value| matches(value, root))
            }
            _ => false,
        }
    }
    matches(value, root)
}

/// `listed` names the folder `root`: equal, or equal once both are resolved
/// (Windows writes `\\?\` prefixes and 8.3 names, symlinked homes elsewhere).
fn same_folder(listed: &Path, root: &Path) -> bool {
    listed == root
        || match (std::fs::canonicalize(listed), std::fs::canonicalize(root)) {
            (Ok(listed), Ok(root)) => listed == root,
            _ => false,
        }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ai_plugin_task_recorded_copy_version_is_read_from_the_user_scope() {
        let registry = json!({"version": 2, "plugins": {
            PLUGIN_ID: [
                {"scope": "project", "version": "0.5.1"},
                {"scope": "user", "installPath": "C:/x/cache/smart-explorer/smart-explorer/0.5.182", "version": "0.5.182"}
            ],
            "other@m": [{"scope": "user", "version": "9"}]
        }});
        assert_eq!(
            recorded_in(&registry),
            Some((
                "0.5.182".to_string(),
                Some("C:/x/cache/smart-explorer/smart-explorer/0.5.182".to_string())
            ))
        );
        let project_only = json!({"plugins": {PLUGIN_ID: [{"scope": "project", "version": "1"}]}});
        assert_eq!(recorded_in(&project_only), None);
        assert_eq!(recorded_in(&json!({"plugins": {}})), None);
        assert_eq!(recorded_in(&json!([])), None);
    }

    #[test]
    fn ai_plugin_task_marketplace_listing_old_and_new_forms_name_the_folder() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("ai-plugins").join("claude");
        std::fs::create_dir_all(&root).unwrap();
        let text = root.to_string_lossy().to_string();
        // Before Claude Code 2.1.332: the folder below `source`.
        let old = json!([{"name": MARKETPLACE, "source": {"source": "directory", "path": text}}]);
        // Claude Code 2.1.332: `"source": "directory"` with `path` beside it.
        let new = json!([{"name": MARKETPLACE, "source": "directory", "path": text,
                          "installLocation": text}]);
        assert!(listing_names(&old, &root));
        assert!(listing_names(&new, &root));
        let other = json!([{"name": MARKETPLACE, "source": "directory", "path": "/elsewhere"}]);
        assert!(!listing_names(&other, &root));
        let foreign = json!([{"name": "other", "source": "directory", "path": text}]);
        assert!(!listing_names(&foreign, &root));
        // The same folder through another spelling (a link to it).
        #[cfg(unix)]
        {
            let link = dir.path().join("link");
            std::os::unix::fs::symlink(&root, &link).unwrap();
            let linked = json!([{"name": MARKETPLACE, "source": "directory",
                                 "path": link.to_string_lossy()}]);
            assert!(listing_names(&linked, &root));
        }
    }
}
