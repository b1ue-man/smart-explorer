//! Unit tests for Antigravity (AGY) hook installation, wire format, Mask
//! Lockdown separation, catalog parity, and Stop-hook termination/continuation
//! safety (plan M6, T1-07, T1-11..13, R2-H, R2-J).
use std::path::Path;

use serde_json::{json, Value};

use super::hook_install_agy::{self, AGY_HOOK_NAME};
use super::hook_policy::{self, Decision, HookCall, HookHost};
use super::{decide_bytes, route_call, Lockdown, Route};
use crate::cli::mcp::catalog;
use crate::project::{
    ProjectProtection, ProjectRecord, ProjectStore, Role, SessionMark, WorkFile, WorkState,
};

#[test]
fn project_protect_task_agy_install_uninstall_status_and_disabled_flag() {
    let dir = tempfile::tempdir().unwrap();
    let hooks_path = dir.path().join(".gemini").join("config").join("hooks.json");
    let exe = dir.path().join("se");
    std::fs::write(&exe, b"stub").unwrap();

    // Pre-existing foreign hook MUST survive install, re-install, and uninstall!
    std::fs::create_dir_all(hooks_path.parent().unwrap()).unwrap();
    let foreign = json!({
        "other-tool": {
            "PreToolUse": [{"matcher": "run_command", "hooks": [{"type": "command", "command": "echo hi"}]}]
        }
    });
    std::fs::write(&hooks_path, serde_json::to_vec_pretty(&foreign).unwrap()).unwrap();

    let first = hook_install_agy::install_at(&hooks_path, &exe).unwrap();
    assert_eq!(first["installed"], true);
    assert_eq!(first["changed"], true);

    let st = hook_install_agy::status_at(&hooks_path, &exe);
    assert_eq!(st["state"], "current");
    assert_eq!(st["installed"], true);

    // Idempotent re-install reports changed: false and keeps foreign entry verbatim.
    let second = hook_install_agy::install_at(&hooks_path, &exe).unwrap();
    assert_eq!(second["changed"], false);
    let doc: Value = serde_json::from_slice(&std::fs::read(&hooks_path).unwrap()).unwrap();
    assert_eq!(doc["other-tool"], foreign["other-tool"]);
    assert!(doc[AGY_HOOK_NAME]["PreToolUse"].is_array());
    assert!(doc[AGY_HOOK_NAME]["PostToolUse"].is_array());
    assert!(doc[AGY_HOOK_NAME]["Stop"].is_array());

    // Setting `"enabled": false` MUST be detected as `"disabled"` (not `"current"`!).
    let mut disabled_doc = doc.clone();
    disabled_doc[AGY_HOOK_NAME]["enabled"] = json!(false);
    std::fs::write(
        &hooks_path,
        serde_json::to_vec_pretty(&disabled_doc).unwrap(),
    )
    .unwrap();
    let st_disabled = hook_install_agy::status_at(&hooks_path, &exe);
    assert_eq!(st_disabled["state"], "disabled");
    assert_eq!(st_disabled["installed"], false);

    // Uninstall removes only smart-explorer and preserves foreign hook entry.
    let un = hook_install_agy::uninstall_at(&hooks_path).unwrap();
    assert_eq!(un["removed"], true);
    let after: Value = serde_json::from_slice(&std::fs::read(&hooks_path).unwrap()).unwrap();
    assert!(after.get(AGY_HOOK_NAME).is_none());
    assert_eq!(after["other-tool"], foreign["other-tool"]);

    // Standalone document install & uninstall removes empty file cleanly.
    let solo = dir.path().join("solo.json");
    hook_install_agy::install_at(&solo, &exe).unwrap();
    assert!(solo.exists());
    hook_install_agy::uninstall_at(&solo).unwrap();
    assert!(!solo.exists());

    // Config generator emits valid JSON matching agy_hooks_document.
    let rendered = hook_install_agy::agy_hooks_document(&exe, false);
    assert!(rendered.get(AGY_HOOK_NAME).is_some());
}

#[test]
fn project_protect_task_agy_hook_wire_format_and_mask_lockdown_rules() {
    // Catalog parity: ALL_TOOL_NAMES == catalog::tools() (plan R2-H).
    let live_names: Vec<String> = catalog::tools()
        .into_iter()
        .map(|t| t.name.into_owned())
        .collect();
    let static_names: Vec<String> = catalog::ALL_TOOL_NAMES
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    assert_eq!(
        static_names, live_names,
        "catalog::ALL_TOOL_NAMES drifted from catalog::tools()"
    );

    // Mask Lockdown Off allows everything.
    let raw_write = serde_json::to_vec(&json!({
        "hookEventName": "PreToolUse",
        "toolName": "write_file",
        "toolInput": {"Path": "/tmp/a.txt", "Content": "x"},
        "cwd": "/tmp"
    }))
    .unwrap();
    assert_eq!(
        decide_bytes(HookHost::Agy, &Lockdown::Off, &raw_write, &[]),
        Decision::Allow
    );

    // Mask Lockdown Unknown (full lockdown):
    // - AGY safe tools (`ask_question`, `update_steps`) allowed.
    for safe in ["ask_question", "update_steps"] {
        let payload = serde_json::to_vec(&json!({
            "hookEventName": "PreToolUse",
            "toolName": safe,
            "toolInput": {},
        }))
        .unwrap();
        assert_eq!(
            decide_bytes(HookHost::Agy, &Lockdown::Unknown, &payload, &[]),
            Decision::Allow,
            "expected AGY safe tool `{safe}` allowed in Mask Lockdown"
        );
    }

    // - Single-underscore `mcp_smart_explorer_write` MUST be rejected as foreign in Mask Lockdown
    //   (never misclassified as SE's own `mcp__...` tool!).
    let single_under = serde_json::to_vec(&json!({
        "hookEventName": "PreToolUse",
        "toolName": "mcp_smart_explorer_write",
        "toolInput": {"target": "/tmp/a.txt"},
    }))
    .unwrap();
    assert!(matches!(
        decide_bytes(HookHost::Agy, &Lockdown::Unknown, &single_under, &[]),
        Decision::Deny(_)
    ));

    // - `call_mcp_tool` to Smart Explorer allowed ONLY with real tool name & Arguments checked;
    //   foreign MCP server rejected under Mask Lockdown Unknown!
    let se_lazy = serde_json::to_vec(&json!({
        "hookEventName": "PreToolUse",
        "toolName": "call_mcp_tool",
        "toolInput": {
            "ServerName": "smart-explorer",
            "ToolName": "read",
            "Arguments": {"target": "/tmp/a.txt"}
        }
    }))
    .unwrap();
    assert_eq!(
        decide_bytes(HookHost::Agy, &Lockdown::Unknown, &se_lazy, &[]),
        Decision::Allow
    );
    let foreign_lazy = serde_json::to_vec(&json!({
        "hookEventName": "PreToolUse",
        "toolName": "call_mcp_tool",
        "toolInput": {
            "ServerName": "creativehub_gateway",
            "ToolName": "ch-agent__get_session",
            "Arguments": {}
        }
    }))
    .unwrap();
    assert!(matches!(
        decide_bytes(HookHost::Agy, &Lockdown::Unknown, &foreign_lazy, &[]),
        Decision::Deny(_)
    ));

    // - `is_configured_mcp_tool` recognizes all 3 hosts' MCP tools (for project protection allow-by-default).
    assert!(hook_policy::is_configured_mcp_tool(
        HookHost::Agy,
        "mcp_voice_bridge_say"
    ));
    assert!(hook_policy::is_configured_mcp_tool(
        HookHost::Agy,
        "call_mcp_tool"
    ));
    assert!(hook_policy::is_configured_mcp_tool(
        HookHost::Claude,
        "mcp__creativehub_gateway__ch-agent__get_session"
    ));
    assert!(hook_policy::is_configured_mcp_tool(
        HookHost::Codex,
        "mcp__smart_explorer__write"
    ));
    assert!(!hook_policy::is_configured_mcp_tool(
        HookHost::Agy,
        "run_command"
    ));
    assert!(!hook_policy::is_configured_mcp_tool(
        HookHost::Agy,
        "write_file"
    ));

    // Malformed JSON under Mask Lockdown Unknown -> Deny.
    assert!(matches!(
        decide_bytes(HookHost::Agy, &Lockdown::Unknown, b"{broken", &[]),
        Decision::Deny(_)
    ));
}

#[test]
fn project_protect_task_agy_stop_hook_termination_and_continuation() {
    let dir = tempfile::tempdir().unwrap();
    let store = ProjectStore::at(dir.path().join("projects"));
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();

    let conv = "conv-agy-42";
    let rec = ProjectRecord {
        id: "p1".into(),
        name: "Demo".into(),
        role: Role::Hub,
        root: root.to_string_lossy().into_owned(),
        hub_device_id: "dev-1".into(),
        members: Vec::new(),
        shared: None,
        protection: ProjectProtection::GhostOnly,
    };
    store.save(&rec).unwrap();
    let work = WorkFile {
        state: WorkState::Active {
            seq: 1,
            goal: "Work".into(),
            reason: "Test".into(),
            since_ms: 1,
        },
        sessions: vec![SessionMark {
            session_id: format!("agy:{conv}"),
            order: 1,
            host: "agy".into(),
            last_ms: 1,
            ..Default::default()
        }],
        ..Default::default()
    };
    store
        .update_work(&rec.id, |w| {
            *w = work;
            Ok(())
        })
        .unwrap();

    // 1. AGY `terminationReason = "USER_CANCELED"` MUST pass immediately WITHOUT consuming marks!
    let cancel_ev = json!({
        "hookEventName": "Stop",
        "conversationId": conv,
        "terminationReason": "USER_CANCELED",
        "continuationActive": false,
    });
    let call_cancel = HookCall::parse(HookHost::Agy, &cancel_ev);
    assert_eq!(route_call(&call_cancel), Route::Stop);
    assert_eq!(
        super::hook_project::stop::stop_in_call(&store, &call_cancel).unwrap(),
        None
    );

    // 2. AGY `continuationActive = true` MUST pass immediately WITHOUT consuming marks!
    let cont_ev = json!({
        "hookEventName": "Stop",
        "conversationId": conv,
        "terminationReason": "STOP",
        "continuationActive": true,
    });
    let call_cont = HookCall::parse(HookHost::Agy, &cont_ev);
    assert_eq!(
        super::hook_project::stop::stop_in_call(&store, &call_cont).unwrap(),
        None
    );

    // 3. Normal AGY Stop (not terminal, not continuation) STILL blocks because mark was preserved!
    let normal_ev = json!({
        "hookEventName": "Stop",
        "conversationId": conv,
        "terminationReason": "NORMAL",
        "continuationActive": false,
    });
    let call_normal = HookCall::parse(HookHost::Agy, &normal_ev);
    assert!(
        super::hook_project::stop::stop_in_call(&store, &call_normal)
            .unwrap()
            .is_some(),
        "normal AGY stop during active work order must still block"
    );

    // 4. Claude/Codex regressions: SubagentStop is Silent, Claude job tool is JobPost, Codex `{}` stop allow.
    let subagent = json!({"hook_event_name": "SubagentStop", "session_id": "s1"});
    assert_eq!(
        route_call(&HookCall::parse(HookHost::Claude, &subagent)),
        Route::Silent
    );
    let claude_job = json!({
        "hook_event_name": "PostToolUse",
        "tool_name": "mcp__plugin_smart-explorer_se__shell",
        "tool_use_id": "u1"
    });
    assert_eq!(
        route_call(&HookCall::parse(HookHost::Claude, &claude_job)),
        Route::JobPost
    );
    assert_eq!(
        super::hook_project::stop_allowed_output(HookHost::Codex),
        Some(json!({}))
    );
    assert_eq!(
        super::hook_project::stop_allowed_output(HookHost::Claude),
        None
    );
    let _ = Path::new(".");
}
