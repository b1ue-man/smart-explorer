//! `se hook` while the mask rules are known: refusals only for file accesses
//! in protected folders (plan 2026-11-29 D4, C5).
use super::hook_paths::{Areas, Locks};
use super::hook_policy::{Decision, HookHost};
use super::{decide_bytes, Lockdown};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Stand-in for the mask rules: every listed folder is protected with its
/// subtree.
pub(super) struct Prefixes(pub(super) Vec<PathBuf>);

impl Locks for Prefixes {
    fn locks(&self, path: &Path) -> bool {
        self.0.iter().any(|folder| path.starts_with(folder))
    }
    fn locks_within(&self, path: &Path) -> bool {
        self.0
            .iter()
            .any(|folder| path.starts_with(folder) || folder.starts_with(path))
    }
}

/// Rules protecting `/p` and `/work/secret`.
pub(super) fn standard() -> Prefixes {
    Prefixes(vec![PathBuf::from("/p"), PathBuf::from("/work/secret")])
}

/// Areas with the app data `/appdata/se`, the installation `/opt/se` and the
/// host configuration of the user `/home/u`.
pub(super) fn areas(rules: &dyn Locks) -> Areas<'_> {
    Areas::new(
        rules,
        vec![PathBuf::from("/appdata/se")],
        vec![PathBuf::from("/opt/se")],
    )
    .with_config(vec![
        PathBuf::from("/home/u/.claude"),
        PathBuf::from("/home/u/.claude.json"),
        PathBuf::from("/home/u/.codex"),
        PathBuf::from("/etc/claude-code"),
    ])
}

fn call_in(cwd: &str, tool: &str, tool_input: Value) -> Vec<u8> {
    serde_json::to_vec(&json!({
        "session_id": "s", "cwd": cwd, "hook_event_name": "PreToolUse",
        "permission_mode": "bypassPermissions", "tool_name": tool,
        "tool_input": tool_input, "tool_use_id": "t1"
    }))
    .unwrap()
}

fn with(rules: &dyn Locks, host: HookHost, bytes: &[u8]) -> Decision {
    decide_bytes(host, &Lockdown::Rules(areas(rules)), bytes, &[])
}

fn claude(tool: &str, tool_input: Value) -> Decision {
    with(
        &standard(),
        HookHost::Claude,
        &call_in("/work", tool, tool_input),
    )
}

fn refused(decision: &Decision) -> &str {
    match decision {
        Decision::Deny(reason) => reason,
        Decision::Allow => panic!("expected a refusal"),
    }
}

#[test]
fn masks_lock_task_paths_read_outside_allowed_inside_refused() {
    assert_eq!(
        claude("Read", json!({"file_path": "/elsewhere/a.txt"})),
        Decision::Allow
    );
    let decision = claude("Read", json!({"file_path": "/p/a.txt"}));
    let reason = refused(&decision);
    assert!(reason.replace('\\', "/").contains("/p/a.txt"), "{reason}");
    assert!(
        reason.contains("mcp__plugin_smart-explorer_se__read"),
        "{reason}"
    );
    // A parent of a protected folder is not inside it.
    assert_eq!(
        claude(
            "Write",
            json!({"file_path": "/work/notes.md", "content": "x"})
        ),
        Decision::Allow
    );
    assert!(matches!(claude("Read", json!({})), Decision::Deny(_)));
}

#[test]
fn masks_lock_task_paths_relative_to_cwd_and_dot_dot() {
    assert!(matches!(
        claude("Edit", json!({"file_path": "secret/a.rs"})),
        Decision::Deny(_)
    ));
    assert_eq!(
        claude("Edit", json!({"file_path": "src/a.rs"})),
        Decision::Allow
    );
    assert!(matches!(
        claude("Read", json!({"file_path": "/work/src/../secret/a"})),
        Decision::Deny(_)
    ));
    assert!(matches!(
        claude("Read", json!({"file_path": "src/../../p/a"})),
        Decision::Deny(_)
    ));
    assert_eq!(
        claude("Read", json!({"file_path": "/p/../q/a"})),
        Decision::Allow
    );
    assert!(matches!(
        claude("NotebookEdit", json!({"notebook_path": "secret/n.ipynb"})),
        Decision::Deny(_)
    ));
    assert!(matches!(
        claude(
            "LSP",
            json!({"operation": "hover", "filePath": "secret/a.rs"})
        ),
        Decision::Deny(_)
    ));
}

#[cfg(unix)]
#[test]
fn masks_lock_task_paths_link_into_protected_folder() {
    let dir = tempfile::tempdir().unwrap();
    let locked = dir.path().join("locked");
    let outside = dir.path().join("outside");
    std::fs::create_dir_all(&locked).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(locked.join("file"), "x").unwrap();
    std::os::unix::fs::symlink(&locked, outside.join("link")).unwrap();
    let rules = Prefixes(vec![std::fs::canonicalize(&locked).unwrap()]);
    let cwd = outside.to_string_lossy().into_owned();
    let read = |path: &str| {
        with(
            &rules,
            HookHost::Claude,
            &call_in(&cwd, "Read", json!({"file_path": path})),
        )
    };
    assert!(matches!(read("link/file"), Decision::Deny(_)));
    // A file not created yet below the link is resolved through it as well.
    assert!(matches!(read("link/new/deeper"), Decision::Deny(_)));
    assert_eq!(read("plain.txt"), Decision::Allow);
}

#[test]
fn masks_lock_task_paths_recursive_tools_over_protected_subfolder() {
    let decision = claude("Glob", json!({"pattern": "**/*.rs"}));
    assert!(
        refused(&decision).contains("mcp__plugin_smart-explorer_se__search"),
        "{decision:?}"
    );
    assert!(matches!(
        claude("Glob", json!({"pattern": "**/*.rs", "path": "/work"})),
        Decision::Deny(_)
    ));
    assert_eq!(
        claude("Glob", json!({"pattern": "src/**/*.rs"})),
        Decision::Allow
    );
    assert_eq!(
        claude("Glob", json!({"pattern": "/work/src/*.rs"})),
        Decision::Allow
    );
    // `..` after a wildcard climbs out of the literal root.
    assert!(matches!(
        claude("Glob", json!({"pattern": "src/*/../../secret/*"})),
        Decision::Deny(_)
    ));
    let grep = claude("Grep", json!({"pattern": "x"}));
    assert!(
        refused(&grep).contains("mcp__plugin_smart-explorer_se__grep"),
        "{grep:?}"
    );
    assert_eq!(
        claude("Grep", json!({"pattern": "x", "path": "/work/src"})),
        Decision::Allow
    );
    // LS lists one folder: only its own protection counts.
    assert_eq!(claude("LS", json!({"path": "/work"})), Decision::Allow);
    assert!(matches!(
        claude("LS", json!({"path": "/work/secret"})),
        Decision::Deny(_)
    ));
}

#[test]
fn masks_lock_task_paths_foreign_mcp_by_path_arguments() {
    let mcp = |tool: &str, tool_input: Value| claude(tool, tool_input);
    assert_eq!(
        mcp(
            "mcp__github__search",
            json!({"query": "fn main", "path": "src/lib.rs", "limit": 5})
        ),
        Decision::Allow
    );
    for tool_input in [
        json!({"options": {"files": ["/p/a.txt"]}}),
        json!({"target": "secret/x"}),
        json!({"uri": "file:///p/a%20b.txt"}),
    ] {
        let decision = mcp("mcp__files__open", tool_input.clone());
        assert!(matches!(decision, Decision::Deny(_)), "{tool_input}");
    }
    // A path inside a sentence or a multi-line text is no path argument.
    assert_eq!(
        mcp(
            "mcp__arbeitsweise__skill_message",
            json!({"text": "please look at /p/a.txt\nand fix it", "delegated": true})
        ),
        Decision::Allow
    );
    assert_eq!(
        mcp(
            "mcp__arbeitsweise__skill_message",
            json!({"text": "please look at /p/a.txt"})
        ),
        Decision::Allow
    );
    assert_eq!(
        mcp(
            "mcp__ccd_turn__update_plan",
            json!({"plan": [{"step": "Edit hook.rs", "status": "in_progress"}]})
        ),
        Decision::Allow
    );
    assert_eq!(
        mcp(
            "ReadMcpResourceTool",
            json!({"server": "docs", "uri": "docs://a"})
        ),
        Decision::Allow
    );
    assert!(matches!(
        mcp(
            "ReadMcpResourceTool",
            json!({"server": "docs", "uri": "file:///work/secret/a"})
        ),
        Decision::Deny(_)
    ));
    for tool in ["WebSearch", "TodoWrite", "EnterWorktree", "SomeFutureTool"] {
        assert_eq!(mcp(tool, json!({"query": "x"})), Decision::Allow, "{tool}");
    }
    assert_eq!(
        mcp(
            "WebFetch",
            json!({"url": "https://93.184.215.14/", "prompt": "p"})
        ),
        Decision::Allow
    );
    assert!(matches!(
        mcp(
            "WebFetch",
            json!({"url": "http://127.0.0.1/", "prompt": "p"})
        ),
        Decision::Deny(_)
    ));
}

#[test]
fn masks_lock_task_paths_shells_stay_refused() {
    let nothing = Prefixes(Vec::new());
    for (host, tool) in [
        (HookHost::Claude, "Bash"),
        (HookHost::Claude, "PowerShell"),
        (HookHost::Claude, "Monitor"),
        (HookHost::Claude, "BashOutput"),
        (HookHost::Claude, "TaskOutput"),
        (HookHost::Codex, "Bash"),
        (HookHost::Codex, "shell"),
        (HookHost::Codex, "exec_command"),
        (HookHost::Codex, "local_shell"),
        (HookHost::Codex, "unified_exec"),
        (HookHost::Codex, "write_stdin"),
    ] {
        let decision = with(
            &nothing,
            host,
            &call_in("/work", tool, json!({"command": "ls /elsewhere"})),
        );
        let reason = refused(&decision);
        assert!(reason.contains("a shell can open any file"), "{reason}");
    }
    let skill = serde_json::to_vec(&json!({
        "hook_event_name": "PreSkillShellCommand", "command": "ls /elsewhere"
    }))
    .unwrap();
    assert!(refused(&with(&nothing, HookHost::Claude, &skill)).contains("skills"));
}

#[test]
fn masks_lock_task_paths_app_data_and_installation() {
    let nothing = Prefixes(Vec::new());
    let decide = |tool: &str, tool_input: Value| {
        with(
            &nothing,
            HookHost::Claude,
            &call_in("/work", tool, tool_input),
        )
    };
    let reason = decide("Read", json!({"file_path": "/appdata/se/masks/state.json"}));
    assert!(refused(&reason).contains("app data"), "{reason:?}");
    assert!(matches!(
        decide(
            "Write",
            json!({"file_path": "/appdata/se/ai-plugins/lockdown-servers.json"})
        ),
        Decision::Deny(_)
    ));
    assert!(matches!(
        decide("Grep", json!({"pattern": "x", "path": "/appdata"})),
        Decision::Deny(_)
    ));
    assert!(matches!(
        decide(
            "mcp__files__open",
            json!({"path": "/appdata/se/masks/lists.sealed"})
        ),
        Decision::Deny(_)
    ));
    let write = decide("Write", json!({"file_path": "/opt/se/se", "content": "x"}));
    assert!(refused(&write).contains("installation"), "{write:?}");
    assert_eq!(
        decide("Read", json!({"file_path": "/opt/se/README"})),
        Decision::Allow
    );
}

#[test]
fn masks_lock_task_paths_codex_apply_patch_headers() {
    let patch = |text: &str| {
        with(
            &standard(),
            HookHost::Codex,
            &call_in("/work", "apply_patch", json!({"command": text})),
        )
    };
    assert_eq!(
        patch("*** Begin Patch\n*** Add File: src/new.rs\n+x\n*** Update File: src/a.rs\n@@\n-a\n+b\n*** End Patch\n"),
        Decision::Allow
    );
    for text in [
        "*** Begin Patch\n*** Update File: src/a.rs\n*** Move to: secret/b.rs\n*** End Patch\n",
        "*** Begin Patch\n*** Delete File: /p/old.rs\n*** End Patch\n",
        "*** Begin Patch\n*** Add File: ../work/secret/c.rs\n+x\n*** End Patch\n",
    ] {
        assert!(matches!(patch(text), Decision::Deny(_)), "{text}");
    }
    assert!(matches!(patch("no patch at all"), Decision::Deny(_)));
    let codex = |tool: &str, tool_input: Value| {
        with(
            &standard(),
            HookHost::Codex,
            &call_in("/work", tool, tool_input),
        )
    };
    assert!(matches!(
        codex("view_image", json!({"path": "secret/shot.png"})),
        Decision::Deny(_)
    ));
    assert_eq!(
        codex("view_image", json!({"path": "shot.png"})),
        Decision::Allow
    );
    assert!(matches!(
        codex("list_dir", json!({"dir_path": "/work"})),
        Decision::Deny(_)
    ));
    assert_eq!(
        codex("list_dir", json!({"dir_path": "/work", "depth": 1})),
        Decision::Allow
    );
    assert_eq!(codex("update_plan", json!({"plan": []})), Decision::Allow);
}

#[test]
fn masks_lock_task_paths_unknown_state_fails_closed() {
    for (tool, tool_input) in [
        ("Read", json!({"file_path": "/elsewhere/a"})),
        ("mcp__ccd_turn__update_plan", json!({"plan": []})),
        ("mcp__arbeitsweise__skill_message", json!({"text": "x"})),
        ("SomeFutureTool", json!({})),
    ] {
        let decision = decide_bytes(
            HookHost::Claude,
            &Lockdown::Unknown,
            &call_in("/work", tool, tool_input),
            &[],
        );
        assert!(refused(&decision).contains("fail-closed"), "{tool}");
    }
    assert_eq!(
        decide_bytes(
            HookHost::Claude,
            &Lockdown::Unknown,
            &call_in("/work", "TodoWrite", json!({})),
            &[]
        ),
        Decision::Allow
    );
}

#[test]
fn masks_lock_task_paths_dot_components_and_file_urls() {
    assert!(matches!(
        claude("Read", json!({"file_path": "./src/./x/../../secret/a"})),
        Decision::Deny(_)
    ));
    // `..` above the root stays at the root.
    assert!(matches!(
        claude("Read", json!({"file_path": "/../../p/a"})),
        Decision::Deny(_)
    ));
    for uri in ["file://localhost/p/a", "FILE:///work/secret/x?y#z"] {
        assert!(
            matches!(
                claude("mcp__x__open", json!({"uri": uri})),
                Decision::Deny(_)
            ),
            "{uri}"
        );
    }
    assert_eq!(
        claude("mcp__x__open", json!({"uri": "file:///elsewhere/a"})),
        Decision::Allow
    );
}

#[test]
fn masks_lock_task_paths_host_configuration_is_write_locked() {
    let nothing = Prefixes(Vec::new());
    let decide = |host: HookHost, tool: &str, tool_input: Value| {
        with(&nothing, host, &call_in("/work/proj", tool, tool_input))
    };
    for path in [
        "/home/u/.claude/settings.json",
        "/home/u/.claude/plugins/installed_plugins.json",
        "/home/u/.claude.json",
        "/work/proj/.claude/settings.local.json",
        ".claude/settings.json",
        "/etc/claude-code/managed-settings.d/90-smart-explorer.json",
        "/home/u/.codex/config.toml",
        "/work/proj/.codex/config.toml",
    ] {
        for tool in ["Edit", "Write"] {
            let decision = decide(
                HookHost::Claude,
                tool,
                json!({"file_path": path, "content": "x"}),
            );
            assert!(
                refused(&decision).contains("configuration file of the agent host"),
                "{tool} {path}: {decision:?}"
            );
        }
        assert_eq!(
            decide(HookHost::Claude, "Read", json!({"file_path": path})),
            Decision::Allow,
            "{path}"
        );
    }
    let patch = "*** Begin Patch\n*** Update File: /home/u/.codex/config.toml\n*** End Patch\n";
    assert!(matches!(
        decide(HookHost::Codex, "apply_patch", json!({"command": patch})),
        Decision::Deny(_)
    ));
    // Other files in a project `.claude` folder stay writable.
    assert_eq!(
        decide(
            HookHost::Claude,
            "Write",
            json!({"file_path": "/work/proj/.claude/agents/a.md", "content": "x"})
        ),
        Decision::Allow
    );
    // A foreign MCP tool's arguments are checked as reads only: its intent
    // to write is not known, so a configuration path passes.
    assert_eq!(
        decide(
            HookHost::Claude,
            "mcp__files__write",
            json!({"path": "/home/u/.claude/settings.json", "content": "{}"})
        ),
        Decision::Allow
    );
}
