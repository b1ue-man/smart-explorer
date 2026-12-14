//! Unit tests for Antigravity (AGY) hook installation, real protojson wire
//! format (`toolCall.{id,name,args}`), Mask Lockdown separation, catalog
//! parity, end-to-end `eval_hook` output/exit codes, and Stop-hook safety
//! (plan M6, T1-07, T1-11..13, R2-H, R2-J, Tor 2 T2-15, T2-16).
use serde_json::{json, Value};

use super::hook_install_agy::{self, AGY_HOOK_NAME};
use super::hook_policy::{self, Decision, EventKind, HookCall, HookHost};
use super::{decide_bytes, eval_hook, route_call, Lockdown, Route};
use crate::cli::mcp::catalog;
use crate::project::{
    load_snapshot_with, LocalProtection, ProjectProtection, ProjectRecord, ProjectStore,
    ProtectionSnapshot, Role, SessionMark, SystemProtection, WorkFile, WorkState,
};

const ID_1: &str = "0123456789abcdef0123456789abc001";

fn agy_pre(tool: &str, args: Value, cwd: &str) -> Value {
    json!({
        "hookEventName": "PreToolUse",
        "toolCall": {
            "id": "tc-1",
            "name": tool,
            "args": args
        },
        "cwd": cwd
    })
}

fn parse_agy_pre<'a>(raw: &'a Value, expected_tool: &str) -> HookCall<'a> {
    let call = HookCall::parse(HookHost::Agy, raw);
    assert_eq!(call.event, EventKind::PreToolUse, "raw={raw}");
    assert_eq!(call.tool, Some(expected_tool), "raw={raw}");
    call
}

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
    assert_eq!(static_names, live_names);

    // Mask Lockdown Off allows real AGY protojson `write_file`.
    let write_val = agy_pre(
        "write_file",
        json!({"Path": "/tmp/a.txt", "Content": "x"}),
        "/tmp",
    );
    let _ = parse_agy_pre(&write_val, "write_file");
    let raw_write = serde_json::to_vec(&write_val).unwrap();
    assert_eq!(
        decide_bytes(HookHost::Agy, &Lockdown::Off, &raw_write, &[]),
        Decision::Allow
    );

    // Mask Lockdown Unknown (full lockdown):
    // - AGY safe tools (`ask_question`, `update_steps`) allowed.
    for safe in ["ask_question", "update_steps"] {
        let v = agy_pre(safe, json!({}), "/tmp");
        let _ = parse_agy_pre(&v, safe);
        let payload = serde_json::to_vec(&v).unwrap();
        assert_eq!(
            decide_bytes(HookHost::Agy, &Lockdown::Unknown, &payload, &[]),
            Decision::Allow,
            "expected AGY safe tool `{safe}` allowed in Mask Lockdown"
        );
    }

    // - Single-underscore `mcp_smart_explorer_write` MUST be rejected as foreign in Mask Lockdown!
    let single_val = agy_pre(
        "mcp_smart_explorer_write",
        json!({"target": "/tmp/a.txt"}),
        "/tmp",
    );
    let _ = parse_agy_pre(&single_val, "mcp_smart_explorer_write");
    let single_under = serde_json::to_vec(&single_val).unwrap();
    assert!(matches!(
        decide_bytes(HookHost::Agy, &Lockdown::Unknown, &single_under, &[]),
        Decision::Deny(_)
    ));

    // - `call_mcp_tool` to Smart Explorer allowed ONLY with real tool name & Arguments;
    //   foreign MCP server rejected under Mask Lockdown Unknown!
    let se_lazy_val = agy_pre(
        "call_mcp_tool",
        json!({"ServerName": "smart-explorer", "ToolName": "read", "Arguments": {"target": "/tmp/a.txt"}}),
        "/tmp",
    );
    let _ = parse_agy_pre(&se_lazy_val, "call_mcp_tool");
    let se_lazy = serde_json::to_vec(&se_lazy_val).unwrap();
    assert_eq!(
        decide_bytes(HookHost::Agy, &Lockdown::Unknown, &se_lazy, &[]),
        Decision::Allow
    );

    let foreign_lazy_val = agy_pre(
        "call_mcp_tool",
        json!({"ServerName": "creativehub_gateway", "ToolName": "ch-agent__get_session", "Arguments": {}}),
        "/tmp",
    );
    let _ = parse_agy_pre(&foreign_lazy_val, "call_mcp_tool");
    let foreign_lazy = serde_json::to_vec(&foreign_lazy_val).unwrap();
    assert!(matches!(
        decide_bytes(HookHost::Agy, &Lockdown::Unknown, &foreign_lazy, &[]),
        Decision::Deny(_)
    ));

    // `is_configured_mcp_tool` across all 3 hosts.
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

    // End-to-end `eval_hook` output & exit code checks (Tor 2 T2-16):
    // AGY malformed JSON while enforcing MUST emit `{"decision":"deny",...}` + exit 0!
    let enforcing_snap = ProtectionSnapshot {
        system: SystemProtection::Unreadable("bad mode".into()),
        local: LocalProtection::Empty,
        areas: Vec::new(),
    };
    let broken = b"{broken";
    let agy_broken = eval_hook(
        HookHost::Agy,
        &Ok(broken.len()),
        broken,
        &|| enforcing_snap.clone(),
        &Lockdown::Off,
        &[],
        &|_| None,
        &|_| None,
        &|_| None,
    );
    assert_eq!(agy_broken.code, 0);
    assert_eq!(
        agy_broken.stdout.as_ref().unwrap()["decision"],
        json!("deny")
    );

    // AGY allowed PreToolUse emits `{"decision":"allow"}` + exit 0!
    let empty_snap = ProtectionSnapshot {
        system: SystemProtection::Absent,
        local: LocalProtection::Empty,
        areas: Vec::new(),
    };
    let agy_ok = eval_hook(
        HookHost::Agy,
        &Ok(raw_write.len()),
        &raw_write,
        &|| empty_snap.clone(),
        &Lockdown::Off,
        &[],
        &|_| None,
        &|_| None,
        &|_| None,
    );
    assert_eq!(agy_ok.code, 0);
    assert_eq!(agy_ok.stdout, Some(json!({"decision": "allow"})));

    // Claude `PreSkillShellCommand` deny uses exit 2 + stderr (not stdout JSON)!
    let skill = serde_json::to_vec(&json!({
        "hook_event_name": "PreSkillShellCommand",
        "tool_input": {"command": "echo hi"},
        "cwd": "/tmp"
    }))
    .unwrap();
    let skill_resp = eval_hook(
        HookHost::Claude,
        &Ok(skill.len()),
        &skill,
        &|| enforcing_snap.clone(),
        &Lockdown::Off,
        &[],
        &|_| None,
        &|_| None,
        &|_| None,
    );
    assert_eq!(skill_resp.code, 2);
    assert!(skill_resp.stdout.is_none());
    assert!(skill_resp.stderr.is_some());
}

#[test]
fn project_protect_task_agy_stop_hook_termination_and_continuation() {
    let dir = tempfile::tempdir().unwrap();
    let store = ProjectStore::at(dir.path().join("projects"));
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();

    let conv = "conv-agy-42";
    let rec = ProjectRecord {
        id: ID_1.into(),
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
    let snap = load_snapshot_with(&store, SystemProtection::Absent);
    let stop_fn = |c: &HookCall<'_>| {
        super::hook_project::stop::stop_in_call(&store, c)
            .ok()
            .flatten()
    };

    // 1. AGY `terminationReason = "USER_CANCELED"` -> `{"decision":"allow"}` + exit 0, mark preserved!
    let cancel_bytes = serde_json::to_vec(&json!({
        "hookEventName": "Stop",
        "conversationId": conv,
        "terminationReason": "USER_CANCELED",
        "continuationActive": false,
    }))
    .unwrap();
    let r_cancel = eval_hook(
        HookHost::Agy,
        &Ok(cancel_bytes.len()),
        &cancel_bytes,
        &|| snap.clone(),
        &Lockdown::Off,
        &[],
        &|_| None,
        &|_| None,
        &stop_fn,
    );
    assert_eq!(r_cancel.code, 0);
    assert_eq!(r_cancel.stdout, Some(json!({"decision": "allow"})));

    // 2. AGY `continuationActive = true` -> `{"decision":"allow"}` + exit 0, mark preserved!
    let cont_bytes = serde_json::to_vec(&json!({
        "hookEventName": "Stop",
        "conversationId": conv,
        "terminationReason": "STOP",
        "continuationActive": true,
    }))
    .unwrap();
    let r_cont = eval_hook(
        HookHost::Agy,
        &Ok(cont_bytes.len()),
        &cont_bytes,
        &|| snap.clone(),
        &Lockdown::Off,
        &[],
        &|_| None,
        &|_| None,
        &stop_fn,
    );
    assert_eq!(r_cont.code, 0);
    assert_eq!(r_cont.stdout, Some(json!({"decision": "allow"})));

    // 3. Normal AGY Stop -> `{"decision":"continue","reason":...}` + exit 0 (mark was preserved)!
    let normal_bytes = serde_json::to_vec(&json!({
        "hookEventName": "Stop",
        "conversationId": conv,
        "terminationReason": "NORMAL",
        "continuationActive": false,
    }))
    .unwrap();
    let r_normal = eval_hook(
        HookHost::Agy,
        &Ok(normal_bytes.len()),
        &normal_bytes,
        &|| snap.clone(),
        &Lockdown::Off,
        &[],
        &|_| None,
        &|_| None,
        &stop_fn,
    );
    assert_eq!(r_normal.code, 0);
    assert_eq!(
        r_normal.stdout.as_ref().unwrap()["decision"],
        json!("continue")
    );

    // 4. AGY `PostToolUse` emits `{}` + exit 0; Claude/Codex regressions intact!
    let post_bytes = serde_json::to_vec(&json!({
        "hookEventName": "PostToolUse",
        "toolCall": {"id": "tc1", "name": "write_file", "args": {"Path": "/tmp/x"}},
        "cwd": "/tmp"
    }))
    .unwrap();
    let r_post = eval_hook(
        HookHost::Agy,
        &Ok(post_bytes.len()),
        &post_bytes,
        &|| snap.clone(),
        &Lockdown::Off,
        &[],
        &|_| None,
        &|_| None,
        &stop_fn,
    );
    assert_eq!(r_post.code, 0);
    assert_eq!(r_post.stdout, Some(json!({})));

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
}
