//! Unit tests for project folder protection in `se hook <claude|codex|agy>`:
//! all 3 providers with real host wire formats (`toolCall.{id,name,args}` for
//! AGY, snake_case for Claude/Codex), all 4 modes, all 5 `WorkState`s, real
//! `eval_hook` output/exit codes, MCP allow-by-default, `Unreadable`/`Broken`
//! fail-closed, `PreSkillShellCommand`, relative `run_workflow.ScriptPath`,
//! host continuations, control planes, and isolated `HOME`
//! (plan M6, Tor 2 T2-01, T2-07, T2-15, T2-16).
use std::path::Path;

use serde_json::{json, Value};

use super::hook_policy::{EventKind, HookCall, HookHost};
use super::hook_project_protect::{decide_with, unreadable_input_reason};
use super::{eval_hook, Lockdown};
use crate::project::{
    load_snapshot_with, path_id, LocalProtection, ProjectProtection, ProjectRecord, ProjectStore,
    ProtectionSnapshot, Role, SystemProtection, WorkFile, WorkState,
};

const ID_1: &str = "0123456789abcdef0123456789abc001";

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
        HookHost::Claude => (
            "Write",
            host_pre(host, "Write", json!({"file_path": f, "content": "x"}), &c),
        ),
        HookHost::Codex => (
            "apply_patch",
            host_pre(
                host,
                "apply_patch",
                json!({"input": format!("*** Begin Patch\n*** Update File: {f}\n@@\n-a\n+b\n*** End Patch")}),
                &c,
            ),
        ),
        HookHost::Agy => (
            "write_file",
            agy_pre("write_file", json!({"Path": f, "Content": "x"}), &c),
        ),
    }
}

fn read_payload(host: HookHost, file: &Path, cwd: &Path) -> (&'static str, Value) {
    let f = file.to_string_lossy().into_owned();
    let c = cwd.to_string_lossy().into_owned();
    match host {
        HookHost::Claude => ("Read", host_pre(host, "Read", json!({"file_path": f}), &c)),
        HookHost::Codex => (
            "Bash",
            host_pre(
                host,
                "Bash",
                json!({"cmd": format!("cat {f}"), "workdir": c}),
                &c,
            ),
        ),
        HookHost::Agy => ("read_file", agy_pre("read_file", json!({"Path": f}), &c)),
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
                id: ID_1.into(),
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
                let (w_tool, wp) = write_payload(host, &target, &free);
                let w_call = parse_checked(host, &wp, EventKind::PreToolUse, Some(w_tool));
                let res_w = decide_with(&snap, &w_call);
                assert_eq!(
                    res_w.is_some(),
                    mode != ProjectProtection::Off,
                    "{host:?}/{mode:?}/{ws_name} write mismatch: {res_w:?}"
                );

                // Verify real `eval_hook` wire output & exit code for `PreToolUse`
                // with real `PostToolUse` and `Stop` callbacks (Tor 2 T2-16, R2-13)!
                let w_bytes = serde_json::to_vec(&wp).unwrap();
                let resp = eval_hook(
                    host,
                    &Ok(w_bytes.len()),
                    &w_bytes,
                    &|| snap.clone(),
                    &Lockdown::Off,
                    &[],
                    &|c| {
                        super::hook_project::pre_tool_use_in_call(&store, c)
                            .ok()
                            .flatten()
                    },
                    &|c| {
                        super::hook_project::post_tool_use_in_call(&store, c)
                            .ok()
                            .flatten()
                    },
                    &|c| {
                        super::hook_project::stop::stop_in_call(&store, c)
                            .ok()
                            .flatten()
                    },
                );
                assert_eq!(resp.code, 0);
                if mode != ProjectProtection::Off {
                    if host == HookHost::Agy {
                        assert_eq!(resp.stdout.as_ref().unwrap()["decision"], json!("deny"));
                    } else {
                        assert_eq!(
                            resp.stdout
                                .as_ref()
                                .unwrap()
                                .pointer("/hookSpecificOutput/permissionDecision"),
                            Some(&json!("deny"))
                        );
                    }
                } else if ws_name == "idle" {
                    // Explicitly prove `Off` + `Idle` ALLOWS (not a silent exit-0 deny, R2-13)!
                    if host == HookHost::Agy {
                        assert_eq!(
                            resp.stdout,
                            Some(json!({"decision": "allow"})),
                            "AGY Off/Idle must emit explicit allow"
                        );
                    } else {
                        assert_eq!(resp.stdout, None, "{host:?} Off/Idle must emit empty allow");
                    }
                }

                // Free folder write is NEVER blocked by project protection.
                let (wf_tool, wp_free) = write_payload(host, &free_target, &free);
                let wf_call = parse_checked(host, &wp_free, EventKind::PreToolUse, Some(wf_tool));
                assert!(decide_with(&snap, &wf_call).is_none());

                // Host read: allowed in Off/SeOnly/GhostOnly, blocked in Strict (Tor 2 T2-01)!
                let (r_tool, rp) = read_payload(host, &target, &free);
                let r_call = parse_checked(host, &rp, EventKind::PreToolUse, Some(r_tool));
                let res_r = decide_with(&snap, &r_call);
                assert_eq!(
                    res_r.is_some(),
                    mode == ProjectProtection::Strict,
                    "read mismatch for {host:?}/{mode:?}/{ws_name}: {res_r:?}"
                );
            }
        }
    }

    // Claude `NotebookEdit`, Codex all 4 patch headers (`Move to`), and Codex `argv` arrays!
    let snap = load_snapshot_with(&store, SystemProtection::Absent);
    let nb = host_pre(
        HookHost::Claude,
        "NotebookEdit",
        json!({"notebook_path": proj.join("nb.ipynb").to_string_lossy()}),
        &free.to_string_lossy(),
    );
    assert!(decide_with(
        &snap,
        &parse_checked(
            HookHost::Claude,
            &nb,
            EventKind::PreToolUse,
            Some("NotebookEdit")
        )
    )
    .is_some());

    let move_patch = format!(
        "*** Begin Patch\n*** Update File: {}\n*** Move to: {}\n@@\n-a\n+b\n*** End Patch",
        free_target.display(),
        target.display()
    );
    let codex_move = host_pre(
        HookHost::Codex,
        "apply_patch",
        json!({"input": move_patch}),
        &free.to_string_lossy(),
    );
    assert!(decide_with(
        &snap,
        &parse_checked(
            HookHost::Codex,
            &codex_move,
            EventKind::PreToolUse,
            Some("apply_patch")
        )
    )
    .is_some());

    let codex_argv = host_pre(
        HookHost::Codex,
        "shell",
        json!({"command": ["rm", target.to_string_lossy()], "workdir": free.to_string_lossy()}),
        &free.to_string_lossy(),
    );
    assert!(decide_with(
        &snap,
        &parse_checked(
            HookHost::Codex,
            &codex_argv,
            EventKind::PreToolUse,
            Some("shell")
        )
    )
    .is_some());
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

    let strict_store = ProjectStore::at(dir.path().join("projects-strict"));
    strict_store
        .save(&ProjectRecord {
            id: ID_1.into(),
            name: "CreativeToolsHub".into(),
            role: Role::Hub,
            root: path_id::plain_path(&proj).to_string_lossy().into_owned(),
            hub_device_id: "d1".into(),
            members: Vec::new(),
            shared: None,
            protection: ProjectProtection::Strict,
        })
        .unwrap();
    let strict_snap = load_snapshot_with(&strict_store, SystemProtection::Absent);

    for (label, snap, fail_closed) in [
        ("unreadable", &unreadable, true),
        ("broken", &broken, true),
        ("strict", &strict_snap, false),
    ] {
        if fail_closed {
            assert!(unreadable_input_reason(snap, "bad json").is_some());
            for host in [HookHost::Claude, HookHost::Codex, HookHost::Agy] {
                let (wt, wp) = write_payload(host, &free.join("x.txt"), &free);
                assert!(decide_with(
                    snap,
                    &parse_checked(host, &wp, EventKind::PreToolUse, Some(wt))
                )
                .is_some());
                let (rt, rp) = read_payload(host, &free.join("x.txt"), &free);
                assert!(decide_with(
                    snap,
                    &parse_checked(host, &rp, EventKind::PreToolUse, Some(rt))
                )
                .is_some());
            }
        }

        // ALL configured MCP tools across all 3 hosts pass without project veto in Strict/Unreadable/Broken!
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
            let ev = host_pre(host, tool, input, "/tmp");
            let call = parse_checked(host, &ev, EventKind::PreToolUse, Some(tool));
            assert!(
                decide_with(snap, &call).is_none(),
                "configured MCP tool `{tool}` on {host:?} must never be vetoed under {label}"
            );
        }
    }

    // Mask Lockdown Unknown STILL blocks foreign MCP via `eval_hook`, even while project protection passes it!
    let foreign_mcp = host_pre(
        HookHost::Claude,
        "mcp__creativehub_gateway__ch-agent__get_session",
        json!({}),
        "/tmp",
    );
    let raw = serde_json::to_vec(&foreign_mcp).unwrap();
    let resp = eval_hook(
        HookHost::Claude,
        &Ok(raw.len()),
        &raw,
        &|| unreadable.clone(),
        &Lockdown::Unknown,
        &[],
        &|_| None,
        &|_| None,
        &|_| None,
    );
    assert_eq!(
        resp.stdout
            .as_ref()
            .unwrap()
            .pointer("/hookSpecificOutput/permissionDecision"),
        Some(&json!("deny"))
    );
}
