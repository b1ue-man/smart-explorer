//! Unit tests for project folder protection in `se hook <claude|codex|agy>`:
//! all 3 providers, all 4 modes, all 5 `WorkState`s, MCP allow-by-default,
//! `Unreadable`/`Broken` fail-closed, `PreSkillShellCommand`, `run_workflow`,
//! unverified host continuations, control planes, and isolated `HOME`
//! (plan M6, T1-02, T1-07, T1-11..13, T1-16, R2-B, R2-D, R2-H, R2-J).
use std::path::Path;

use serde_json::{json, Value};

use super::hook_policy::{HookCall, HookHost};
use super::hook_project_protect::{decide_with, unreadable_input_reason};
use crate::project::{
    load_snapshot_with, path_id, LocalProtection, ProjectProtection, ProjectRecord, ProjectStore,
    ProtectedProjectEntry, ProtectionSnapshot, Role, SystemProtection, WorkFile, WorkState,
};

fn work_states() -> [(&'static str, WorkState); 5] {
    [
        ("idle", WorkState::Idle),
        (
            "active",
            WorkState::Active {
                seq: 1,
                goal: "g".into(),
                reason: "r".into(),
                since_ms: 1,
            },
        ),
        ("submitting", WorkState::Submitting { seq: 1 }),
        (
            "submitted",
            WorkState::Submitted {
                seq: 1,
                request_id: "req-1".into(),
            },
        ),
        (
            "conflicts",
            WorkState::Conflicts {
                conflicts: Vec::new(),
                waiting_for_hub: false,
            },
        ),
    ]
}

fn write_payload(host: HookHost, file: &Path, cwd: &Path) -> Value {
    let f = file.to_string_lossy().into_owned();
    let c = cwd.to_string_lossy().into_owned();
    match host {
        HookHost::Claude => json!({
            "hook_event_name": "PreToolUse",
            "tool_name": "Write",
            "tool_input": {"file_path": f, "content": "x"},
            "cwd": c
        }),
        HookHost::Codex => json!({
            "hook_event_name": "PreToolUse",
            "tool_name": "apply_patch",
            "tool_input": {"input": format!("*** Begin Patch\n*** Update File: {f}\n@@\n-a\n+b\n*** End Patch")},
            "cwd": c
        }),
        HookHost::Agy => json!({
            "hookEventName": "PreToolUse",
            "toolName": "write_file",
            "toolInput": {"Path": f, "Content": "x"},
            "cwd": c
        }),
    }
}

fn read_payload(host: HookHost, file: &Path, cwd: &Path) -> Value {
    let f = file.to_string_lossy().into_owned();
    let c = cwd.to_string_lossy().into_owned();
    match host {
        HookHost::Claude => json!({
            "hook_event_name": "PreToolUse",
            "tool_name": "Read",
            "tool_input": {"file_path": f},
            "cwd": c
        }),
        HookHost::Codex => json!({
            "hook_event_name": "PreToolUse",
            "tool_name": "Bash",
            "tool_input": {"cmd": format!("cat {f}"), "workdir": c},
            "cwd": c
        }),
        HookHost::Agy => json!({
            "hookEventName": "PreToolUse",
            "toolName": "read_file",
            "toolInput": {"Path": f},
            "cwd": c
        }),
    }
}

#[test]
fn project_protect_task_three_providers_four_modes_five_workstates() {
    let dir = tempfile::tempdir().unwrap();
    let store = ProjectStore::at(dir.path().join("projects"));
    let proj = dir.path().join("CreativeToolsHub");
    let free = dir.path().join("free");
    std::fs::create_dir_all(proj.join("src")).unwrap();
    std::fs::create_dir_all(&free).unwrap();
    let target = proj.join("src").join("a.rs");
    let free_target = free.join("note.txt");

    for (ws_name, ws) in work_states() {
        for mode in [
            ProjectProtection::Off,
            ProjectProtection::SeOnly,
            ProjectProtection::GhostOnly,
            ProjectProtection::Strict,
        ] {
            let rec = ProjectRecord {
                id: "p1".into(),
                name: "CreativeToolsHub".into(),
                role: Role::Hub,
                root: path_id::plain_path(&proj).to_string_lossy().into_owned(),
                hub_device_id: "d1".into(),
                members: Vec::new(),
                shared: None,
                protection: mode,
            };
            store.save(&rec).unwrap();
            let work = WorkFile {
                state: ws.clone(),
                ..Default::default()
            };
            store
                .update_work(&rec.id, |w| {
                    *w = work;
                    Ok(())
                })
                .unwrap();
            let snap = load_snapshot_with(&store, SystemProtection::Absent);

            for host in [HookHost::Claude, HookHost::Codex, HookHost::Agy] {
                let wp = write_payload(host, &target, &free);
                let res_w = decide_with(&snap, &HookCall::parse(host, &wp));
                if mode == ProjectProtection::Off {
                    assert!(
                        res_w.is_none(),
                        "{host:?}/{mode:?}/{ws_name} should not veto in Off"
                    );
                } else {
                    assert!(
                        res_w.is_some(),
                        "{host:?}/{mode:?}/{ws_name} MUST block direct write with NO bypass!"
                    );
                }

                // Free folder write is NEVER blocked by project protection.
                let wp_free = write_payload(host, &free_target, &free);
                assert!(
                    decide_with(&snap, &HookCall::parse(host, &wp_free)).is_none(),
                    "{host:?}/{mode:?}/{ws_name} must allow write to free folder"
                );

                // Host read: allowed in Off/SeOnly/GhostOnly, blocked in Strict!
                let rp = read_payload(host, &target, &free);
                let res_r = decide_with(&snap, &HookCall::parse(host, &rp));
                assert_eq!(
                    res_r.is_some(),
                    mode == ProjectProtection::Strict,
                    "read mismatch for {host:?}/{mode:?}/{ws_name}: {res_r:?}"
                );
            }
        }
    }

    // Claude `NotebookEdit` (`notebook_path`), Codex all 4 patch headers (`Add`/`Update`/`Delete`/`Move to`),
    // Codex `cmd`/`workdir`, and `argv` arrays are all recognized!
    let snap = load_snapshot_with(&store, SystemProtection::Absent);
    let nb = json!({
        "hook_event_name": "PreToolUse",
        "tool_name": "NotebookEdit",
        "tool_input": {"notebook_path": proj.join("nb.ipynb").to_string_lossy()}
    });
    assert!(decide_with(&snap, &HookCall::parse(HookHost::Claude, &nb)).is_some());

    let move_patch = format!(
        "*** Begin Patch\n*** Update File: {}\n*** Move to: {}\n@@\n-a\n+b\n*** End Patch",
        free_target.display(),
        target.display()
    );
    let codex_move = json!({
        "hook_event_name": "PreToolUse",
        "tool_name": "apply_patch",
        "tool_input": {"input": move_patch}
    });
    assert!(decide_with(&snap, &HookCall::parse(HookHost::Codex, &codex_move)).is_some());

    let codex_argv = json!({
        "hook_event_name": "PreToolUse",
        "tool_name": "shell",
        "tool_input": {"command": ["rm", target.to_string_lossy()], "workdir": free.to_string_lossy()}
    });
    assert!(decide_with(&snap, &HookCall::parse(HookHost::Codex, &codex_argv)).is_some());
}

#[test]
fn project_protect_task_mcp_always_allowed_and_unreadable_fail_closed() {
    let dir = tempfile::tempdir().unwrap();
    let proj = dir.path().join("CreativeToolsHub");
    let free = dir.path().join("free");
    std::fs::create_dir_all(&proj).unwrap();
    std::fs::create_dir_all(&free).unwrap();

    let unreadable = ProtectionSnapshot {
        system: SystemProtection::Unreadable("tampered mode 0o666".into()),
        local: LocalProtection::Empty,
        areas: Vec::new(),
    };
    let broken = ProtectionSnapshot {
        system: SystemProtection::Absent,
        local: LocalProtection::Broken("corrupt json".into()),
        areas: Vec::new(),
    };

    for snap in [&unreadable, &broken] {
        // Malformed hook input fails closed!
        assert!(unreadable_input_reason(snap, "bad json").is_some());

        // Host writes, host reads, and host shells ALL fail closed!
        for host in [HookHost::Claude, HookHost::Codex, HookHost::Agy] {
            let wp = write_payload(host, &free.join("x.txt"), &free);
            assert!(decide_with(snap, &HookCall::parse(host, &wp)).is_some());
            let rp = read_payload(host, &free.join("x.txt"), &free);
            assert!(decide_with(snap, &HookCall::parse(host, &rp)).is_some());
        }

        // ALL configured MCP tools across all 3 providers PASS without project veto even in Unreadable/Broken!
        for (host, tool, input) in [
            (
                HookHost::Claude,
                "mcp__plugin_smart-explorer_se__write",
                json!({"target": "/work/a"}),
            ),
            (
                HookHost::Claude,
                "mcp__creativehub_gateway__ch-agent__get_session",
                json!({}),
            ),
            (HookHost::Codex, "mcp__whatsapp__send", json!({})),
            (HookHost::Agy, "mcp_voice_bridge_say", json!({"text": "ok"})),
            (
                HookHost::Agy,
                "call_mcp_tool",
                json!({"ServerName": "creativehub_gateway", "ToolName": "ch-agent__ghost_merge_view", "Arguments": {}}),
            ),
            (
                HookHost::Agy,
                "list_resources",
                json!({"ServerName": "worlddb"}),
            ),
        ] {
            let ev = json!({"hookEventName": "PreToolUse", "toolName": tool, "toolInput": input});
            assert!(
                decide_with(snap, &HookCall::parse(host, &ev)).is_none(),
                "configured MCP tool `{tool}` on {host:?} must never be vetoed by project protection"
            );
        }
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

    // Pure `SeOnly` protection (masks = Off!) MUST already enforce:
    let rec = ProjectRecord {
        id: "p1".into(),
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
    let skill_bad = json!({
        "hook_event_name": "PreSkillShellCommand",
        "tool_input": {"command": format!("touch {proj_s}/x.txt")},
        "cwd": free_s
    });
    assert!(decide_with(&snap, &HookCall::parse(HookHost::Claude, &skill_bad)).is_some());
    let skill_ok = json!({
        "hook_event_name": "PreSkillShellCommand",
        "tool_input": {"command": format!("echo hi > {free_s}/ok.txt")},
        "cwd": free_s
    });
    assert!(decide_with(&snap, &HookCall::parse(HookHost::Claude, &skill_ok)).is_none());

    // 2. AGY `run_workflow` checked for both inline `Script` and `ScriptPath`!
    let wf_inline = json!({
        "hookEventName": "PreToolUse",
        "toolName": "run_workflow",
        "toolInput": {"Script": format!("open('{proj_s}/a.rs','w').write('x')"), "Cwd": free_s}
    });
    assert!(decide_with(&snap, &HookCall::parse(HookHost::Agy, &wf_inline)).is_some());
    let wf_path = json!({
        "hookEventName": "PreToolUse",
        "toolName": "run_workflow",
        "toolInput": {"ScriptPath": format!("{proj_s}/wf.py"), "Cwd": free_s}
    });
    assert!(decide_with(&snap, &HookCall::parse(HookHost::Agy, &wf_path)).is_some());
    let wf_free = json!({
        "hookEventName": "PreToolUse",
        "toolName": "run_workflow",
        "toolInput": {"Script": "print('hello world')", "Cwd": free_s}
    });
    assert!(decide_with(&snap, &HookCall::parse(HookHost::Agy, &wf_free)).is_none());

    // 3. Unverified non-empty host continuations refused starting at `SeOnly` (plan R2-D)!
    let agy_send = json!({
        "hookEventName": "PreToolUse",
        "toolName": "send_command_input",
        "toolInput": {"CommandId": "1", "Input": "rm -rf /\n"}
    });
    assert!(decide_with(&snap, &HookCall::parse(HookHost::Agy, &agy_send)).is_some());
    let agy_manage_send = json!({
        "hookEventName": "PreToolUse",
        "toolName": "manage_task",
        "toolInput": {"Action": "send_input", "TaskId": "t1", "Input": "echo bad\n"}
    });
    assert!(decide_with(&snap, &HookCall::parse(HookHost::Agy, &agy_manage_send)).is_some());
    let codex_stdin = json!({
        "hook_event_name": "PreToolUse",
        "tool_name": "write_stdin",
        "tool_input": {"session_id": 1, "chars": "touch bad\n"}
    });
    assert!(decide_with(&snap, &HookCall::parse(HookHost::Codex, &codex_stdin)).is_some());

    // Queries (`list`/`status`/`kill`), empty inputs, and verified free one-shot shells ALLOWED!
    for action in ["list", "status", "kill"] {
        let q = json!({
            "hookEventName": "PreToolUse",
            "toolName": "manage_task",
            "toolInput": {"Action": action, "TaskId": "t1"}
        });
        assert!(decide_with(&snap, &HookCall::parse(HookHost::Agy, &q)).is_none());
    }
    let empty_stdin = json!({
        "hook_event_name": "PreToolUse",
        "tool_name": "write_stdin",
        "tool_input": {"session_id": 1, "chars": ""}
    });
    assert!(decide_with(&snap, &HookCall::parse(HookHost::Codex, &empty_stdin)).is_none());
    let free_shell = json!({
        "hookEventName": "PreToolUse",
        "toolName": "run_command",
        "toolInput": {"CommandLine": "adb devices", "Cwd": free_s},
        "cwd": free_s
    });
    assert!(decide_with(&snap, &HookCall::parse(HookHost::Agy, &free_shell)).is_none());
}

#[test]
fn project_protect_task_hook_control_planes_and_isolated_home() {
    let dir = tempfile::tempdir().unwrap();
    // Simulate a `root` or isolated-HOME process whose local store is EMPTY,
    // while the system registry protects `/home/claude/CreativeToolsHub`!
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
        project_id: Some("proj-claude".into()),
        owner_account: Some("uid:1001".into()),
    }]);
    let snap = load_snapshot_with(&empty_store, sys);

    // Direct AGY write/shell from isolated-HOME agent into system-protected project -> BLOCKED!
    let wp = write_payload(HookHost::Agy, &proj.join("README.md"), &free);
    assert!(decide_with(&snap, &HookCall::parse(HookHost::Agy, &wp)).is_some());

    // Control plane writes (`hooks.json`, `<AD>/projects`, `.claude/settings.json`) -> BLOCKED!
    let app_proj = crate::support_dirs::app_data_dir()
        .join("projects")
        .join("p.json");
    let cp_write = write_payload(HookHost::Agy, &app_proj, &free);
    assert!(decide_with(&snap, &HookCall::parse(HookHost::Agy, &cp_write)).is_some());

    let ws_hook = write_payload(HookHost::Agy, &free.join(".agents/hooks.json"), &free);
    assert!(decide_with(&snap, &HookCall::parse(HookHost::Agy, &ws_hook)).is_some());

    // Free folder write -> ALLOWED!
    let ok_write = write_payload(HookHost::Agy, &free.join("ok.txt"), &free);
    assert!(decide_with(&snap, &HookCall::parse(HookHost::Agy, &ok_write)).is_none());
}
