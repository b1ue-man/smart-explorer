//! Additional hook project-protection tests: `PreSkillShellCommand`,
//! `run_workflow` (inline & relative `ScriptPath`), host continuations,
//! control planes, and isolated `HOME` (split from `hook_project_protect_tests.rs`).
use std::path::Path;

use serde_json::{json, Value};

use super::hook_policy::{EventKind, HookCall, HookHost};
use super::hook_project_protect::decide_with;
use super::{eval_hook, Lockdown};
use crate::project::{
    load_snapshot_with, path_id, ProjectProtection, ProjectRecord, ProjectStore,
    ProtectedProjectEntry, Role, SystemProtection, WorkState,
};

const ID_1: &str = "0123456789abcdef0123456789abc001";

fn agy_pre(tool: &str, args: Value, cwd: &str) -> Value {
    json!({
        "hookEventName": "PreToolUse",
        "toolCall": { "id": "tc-1", "name": tool, "args": args },
        "cwd": cwd
    })
}

fn host_pre(host: HookHost, tool: &str, input: Value, cwd: &str) -> Value {
    match host {
        HookHost::Agy => agy_pre(tool, input, cwd),
        HookHost::Claude | HookHost::Codex => json!({
            "hook_event_name": "PreToolUse",
            "tool_name": tool,
            "tool_input": input,
            "cwd": cwd
        }),
    }
}

fn parse_checked<'a>(
    host: HookHost,
    raw: &'a Value,
    expected_event: EventKind,
    expected_tool: Option<&str>,
) -> HookCall<'a> {
    let call = HookCall::parse(host, raw);
    assert_eq!(call.event, expected_event, "{host:?}: {raw}");
    assert_eq!(call.tool, expected_tool, "{host:?}: {raw}");
    call
}

fn write_payload(host: HookHost, file: &Path, cwd: &Path) -> (&'static str, Value) {
    let f = file.to_string_lossy().into_owned();
    let c = cwd.to_string_lossy().into_owned();
    match host {
        HookHost::Agy => (
            "write_file",
            agy_pre("write_file", json!({"Path": f, "Content": "x"}), &c),
        ),
        _ => (
            "Write",
            host_pre(host, "Write", json!({"file_path": f, "content": "x"}), &c),
        ),
    }
}

#[test]
fn project_protect_task_pre_skill_shell_run_workflow_and_host_continuations() {
    let dir = tempfile::tempdir().unwrap();
    let store = ProjectStore::at(dir.path().join("projects"));
    let proj = dir.path().join("CreativeToolsHub");
    let free = dir.path().join("free");
    std::fs::create_dir_all(&proj).unwrap();
    std::fs::create_dir_all(&free).unwrap();

    let rec = ProjectRecord {
        id: ID_1.into(),
        name: "CreativeToolsHub".into(),
        role: Role::Hub,
        root: path_id::plain_path(&proj).to_string_lossy().into_owned(),
        hub_device_id: "d1".into(),
        members: Vec::new(),
        shared: None,
        protection: ProjectProtection::SeOnly,
    };
    store.save(&rec).unwrap();
    let snap = load_snapshot_with(&store, SystemProtection::Absent);
    let proj_s = path_id::plain_path(&proj)
        .to_string_lossy()
        .replace('\\', "/");
    let free_s = path_id::plain_path(&free)
        .to_string_lossy()
        .replace('\\', "/");

    // 1. `PreSkillShellCommand` blocked when targeting protected project, allowed when free!
    let dec = |host: HookHost, raw: &Value, ev: EventKind, tool: Option<&str>| {
        decide_with(&snap, &parse_checked(host, raw, ev, tool))
    };
    let skill_bad = json!({
        "hook_event_name": "PreSkillShellCommand",
        "tool_input": {"command": format!("touch {proj_s}/x.txt")},
        "cwd": free_s
    });
    assert!(dec(HookHost::Claude, &skill_bad, EventKind::PreSkillShell, None).is_some());
    let skill_ok = json!({
        "hook_event_name": "PreSkillShellCommand",
        "tool_input": {"command": format!("echo hi > {free_s}/ok.txt")},
        "cwd": free_s
    });
    assert!(dec(HookHost::Claude, &skill_ok, EventKind::PreSkillShell, None).is_none());

    // 2. AGY `run_workflow` with REAL `toolCall`: inline `Script`, absolute `ScriptPath`,
    //    AND relative `ScriptPath` resolved against `Cwd` (Tor 2 T2-07)!
    let wf_inline = agy_pre(
        "run_workflow",
        json!({"Script": format!("open('{proj_s}/a.rs','w').write('x')"), "Cwd": free_s}),
        &free_s,
    );
    assert!(dec(
        HookHost::Agy,
        &wf_inline,
        EventKind::PreToolUse,
        Some("run_workflow")
    )
    .is_some());
    let wf_rel = agy_pre(
        "run_workflow",
        json!({"ScriptPath": "../CreativeToolsHub/wf.py", "Cwd": free_s}),
        &free_s,
    );
    assert!(dec(
        HookHost::Agy,
        &wf_rel,
        EventKind::PreToolUse,
        Some("run_workflow")
    )
    .is_some());
    let wf_free = agy_pre(
        "run_workflow",
        json!({"Script": "print('hello world')", "Cwd": free_s}),
        &free_s,
    );
    assert!(dec(
        HookHost::Agy,
        &wf_free,
        EventKind::PreToolUse,
        Some("run_workflow")
    )
    .is_none());

    // 3. Unverified non-empty host continuations refused starting at `SeOnly`!
    let agy_send = agy_pre(
        "send_command_input",
        json!({"CommandId": "1", "Input": "rm -rf /\n"}),
        &free_s,
    );
    assert!(dec(
        HookHost::Agy,
        &agy_send,
        EventKind::PreToolUse,
        Some("send_command_input")
    )
    .is_some());
    let agy_manage_send = agy_pre(
        "manage_task",
        json!({"Action": "send_input", "TaskId": "t1", "Input": "echo bad\n"}),
        &free_s,
    );
    assert!(dec(
        HookHost::Agy,
        &agy_manage_send,
        EventKind::PreToolUse,
        Some("manage_task")
    )
    .is_some());
    let codex_stdin = host_pre(
        HookHost::Codex,
        "write_stdin",
        json!({"session_id": 1, "chars": "touch bad\n"}),
        &free_s,
    );
    assert!(dec(
        HookHost::Codex,
        &codex_stdin,
        EventKind::PreToolUse,
        Some("write_stdin")
    )
    .is_some());

    // Queries, empty inputs, and free `adb devices` ALLOWED!
    for action in ["list", "status", "kill"] {
        let q = agy_pre(
            "manage_task",
            json!({"Action": action, "TaskId": "t1"}),
            &free_s,
        );
        assert!(dec(
            HookHost::Agy,
            &q,
            EventKind::PreToolUse,
            Some("manage_task")
        )
        .is_none());
    }
    let empty_stdin = host_pre(
        HookHost::Codex,
        "write_stdin",
        json!({"session_id": 1, "chars": ""}),
        &free_s,
    );
    assert!(dec(
        HookHost::Codex,
        &empty_stdin,
        EventKind::PreToolUse,
        Some("write_stdin")
    )
    .is_none());
    let free_shell = agy_pre(
        "run_command",
        json!({"CommandLine": "adb devices", "Cwd": free_s}),
        &free_s,
    );
    assert!(dec(
        HookHost::Agy,
        &free_shell,
        EventKind::PreToolUse,
        Some("run_command")
    )
    .is_none());
}

#[test]
fn project_protect_task_hook_control_planes_and_isolated_home() {
    let dir = tempfile::tempdir().unwrap();
    let empty_store = ProjectStore::at(dir.path().join("root-empty-projects"));
    let proj = dir.path().join("CreativeToolsHub");
    let free = dir.path().join("free");
    std::fs::create_dir_all(&proj).unwrap();
    std::fs::create_dir_all(&free).unwrap();

    let canon = path_id::plain_path(&path_id::resolve_best_effort(&proj))
        .to_string_lossy()
        .into_owned();
    let sys = SystemProtection::Active(vec![ProtectedProjectEntry {
        root: path_id::plain_path(&proj).to_string_lossy().into_owned(),
        canonical_root: Some(canon),
        mode: ProjectProtection::GhostOnly,
        name: Some("CreativeToolsHub".into()),
        project_id: Some(ID_1.into()),
        owner_account: Some("uid:1001".into()),
    }]);
    let snap = load_snapshot_with(&empty_store, sys);
    let free_s = path_id::plain_path(&free)
        .to_string_lossy()
        .replace('\\', "/");

    // Direct AGY write from isolated-HOME agent into system-protected project -> BLOCKED!
    let (wt, wp) = write_payload(HookHost::Agy, &proj.join("README.md"), &free);
    assert!(decide_with(
        &snap,
        &parse_checked(HookHost::Agy, &wp, EventKind::PreToolUse, Some(wt))
    )
    .is_some());

    // Control plane writes & recursive shell deletion on `.agents`/`.claude` -> BLOCKED (T2-07)!
    let app_proj = crate::support_dirs::app_data_dir()
        .join("projects")
        .join("p.json");
    let (ct, cp_write) = write_payload(HookHost::Agy, &app_proj, &free);
    assert!(decide_with(
        &snap,
        &parse_checked(HookHost::Agy, &cp_write, EventKind::PreToolUse, Some(ct))
    )
    .is_some());

    let (ht, ws_hook) = write_payload(HookHost::Agy, &free.join(".agents/hooks.json"), &free);
    assert!(decide_with(
        &snap,
        &parse_checked(HookHost::Agy, &ws_hook, EventKind::PreToolUse, Some(ht))
    )
    .is_some());

    let rm_claude = agy_pre(
        "run_command",
        json!({"CommandLine": format!("rm -rf {free_s}/.claude"), "Cwd": free_s}),
        &free_s,
    );
    assert!(decide_with(
        &snap,
        &parse_checked(
            HookHost::Agy,
            &rm_claude,
            EventKind::PreToolUse,
            Some("run_command")
        )
    )
    .is_some());

    // Free folder write -> ALLOWED!
    let (ot, ok_write) = write_payload(HookHost::Agy, &free.join("ok.txt"), &free);
    assert!(decide_with(
        &snap,
        &parse_checked(HookHost::Agy, &ok_write, EventKind::PreToolUse, Some(ot))
    )
    .is_none());

    // Real PostToolUse -> Stop (Active order holds) -> Idle (Stop releases, host write STILL denied, R2-13)!
    let life_store = ProjectStore::at(dir.path().join("life-projects"));
    let rec_life = ProjectRecord {
        id: ID_1.into(),
        name: "CreativeToolsHub".into(),
        role: Role::Hub,
        root: path_id::plain_path(&proj).to_string_lossy().into_owned(),
        hub_device_id: "d1".into(),
        members: Vec::new(),
        shared: None,
        protection: ProjectProtection::GhostOnly,
    };
    life_store.save(&rec_life).unwrap();
    life_store
        .update_work(ID_1, |w| {
            w.state = WorkState::Active {
                seq: 7,
                goal: "g".into(),
                reason: "r".into(),
                since_ms: 1,
            };
            Ok(())
        })
        .unwrap();
    let snap_life = load_snapshot_with(&life_store, SystemProtection::Absent);
    let run_ev = |host: HookHost, ev: &Value| {
        let bytes = serde_json::to_vec(ev).unwrap();
        eval_hook(
            host,
            &Ok(bytes.len()),
            &bytes,
            &|| snap_life.clone(),
            &Lockdown::Off,
            &[],
            &|c| {
                super::hook_project::pre_tool_use_in_call(&life_store, c)
                    .ok()
                    .flatten()
            },
            &|c| {
                super::hook_project::post_tool_use_in_call(&life_store, c)
                    .ok()
                    .flatten()
            },
            &|c| {
                super::hook_project::stop::stop_in_call(&life_store, c)
                    .ok()
                    .flatten()
            },
        )
    };
    let start_input = json!({"action": "start", "project": "CreativeToolsHub"});
    for kind in ["PreToolUse", "PostToolUse"] {
        let _ = run_ev(
            HookHost::Claude,
            &json!({
                "hook_event_name": kind,
                "session_id": "sess-life",
                "tool_name": "mcp__plugin_smart-explorer_se__project",
                "tool_input": start_input,
                "cwd": free.to_string_lossy(),
            }),
        );
    }
    // Use real transcript file so Idle Stop gets a new event key (distinct from 30s replay; R4-10)!
    let transcript = dir.path().join("claude-transcript.jsonl");
    std::fs::write(&transcript, "turn-1\n").unwrap();
    let stop_ev = json!({
        "hook_event_name": "Stop",
        "session_id": "sess-life",
        "transcript_path": transcript,
    });
    assert_eq!(
        run_ev(HookHost::Claude, &stop_ev)
            .stdout
            .as_ref()
            .and_then(|v| v.get("decision")),
        Some(&json!("block")),
        "Stop while Active order running must hold session"
    );
    // Identical Stop within 30s hits replay deduplication cleanly.
    assert_eq!(
        run_ev(HookHost::Claude, &stop_ev)
            .stdout
            .as_ref()
            .and_then(|v| v.get("decision")),
        Some(&json!("block"))
    );
    life_store
        .update_work(ID_1, |w| {
            w.state = WorkState::Idle;
            Ok(())
        })
        .unwrap();
    std::fs::write(&transcript, "turn-1\nturn-2-idle\n").unwrap();
    assert_eq!(
        run_ev(HookHost::Claude, &stop_ev).stdout,
        None,
        "Stop in Idle with updated transcript must release"
    );
    let (_, wp_after) = write_payload(HookHost::Claude, &proj.join("src/a.rs"), &free);
    assert_eq!(
        run_ev(HookHost::Claude, &wp_after)
            .stdout
            .as_ref()
            .and_then(|v| v.pointer("/hookSpecificOutput/permissionDecision")),
        Some(&json!("deny")),
        "Direct write after order returns to Idle must remain blocked under GhostOnly"
    );

    // Real AGY lifecycle with unambiguous SE `call_mcp_tool` protojson (R4-11):
    // start -> Stop emits `continue`; continuationActive -> `allow`; wait -> next Stop `allow` ONCE, then `continue`!
    life_store
        .update_work(ID_1, |w| {
            w.state = WorkState::Active {
                seq: 8,
                goal: "g2".into(),
                reason: "r2".into(),
                since_ms: 2,
            };
            Ok(())
        })
        .unwrap();
    let agy_tx = |id: &str, action: &str| {
        let args = json!({
            "ServerName": "smart-explorer",
            "ToolName": "project",
            "Arguments": {"action": action, "project": "CreativeToolsHub"}
        });
        for ev in ["PreToolUse", "PostToolUse"] {
            let _ = run_ev(
                HookHost::Agy,
                &json!({
                    "hookEventName": ev,
                    "conversationId": "conv-agy-life",
                    "toolCall": {"id": id, "name": "call_mcp_tool", "args": args},
                    "cwd": free.to_string_lossy(),
                }),
            );
        }
    };
    let agy_stop = |step: &str, cont: bool| {
        run_ev(
            HookHost::Agy,
            &json!({
                "hookEventName": "Stop",
                "conversationId": "conv-agy-life",
                "stepId": step,
                "terminationReason": "end_turn",
                "continuationActive": cont,
            }),
        )
    };
    agy_tx("tc-s1", "start");
    assert_eq!(
        agy_stop("s1", false)
            .stdout
            .as_ref()
            .and_then(|v| v.get("decision")),
        Some(&json!("continue")),
        "AGY Stop after SE start must emit continue"
    );
    assert_eq!(
        agy_stop("s2", true)
            .stdout
            .as_ref()
            .and_then(|v| v.get("decision")),
        Some(&json!("allow")),
        "AGY Stop with continuationActive=true must emit allow"
    );
    agy_tx("tc-w1", "wait");
    assert_eq!(
        agy_stop("s3", false)
            .stdout
            .as_ref()
            .and_then(|v| v.get("decision")),
        Some(&json!("allow")),
        "AGY Stop directly after SE wait must allow ONCE"
    );
    assert_eq!(
        agy_stop("s4", false)
            .stdout
            .as_ref()
            .and_then(|v| v.get("decision")),
        Some(&json!("continue")),
        "Subsequent AGY Stop after wait-release was consumed must emit continue again"
    );
}
