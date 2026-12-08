//! `se hook`: decisions for the input JSON of Claude Code and Codex
//! (docs/refs/agenten-sperre-elevation-2026-11-28.md §1.2, §2.1, §2.2).
use super::hook_paths_tests::{areas, standard};
use super::hook_policy::{Decision, HookHost};
use super::{decide_bytes, deny_output, route, Lockdown, Route};
use serde_json::{json, Value};

/// The lockdown states a check runs in: rules known (`/p` and `/work/secret`
/// protected) and state unreadable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Rules,
    Unknown,
}

fn input(tool: &str, tool_input: Value) -> Vec<u8> {
    serde_json::to_vec(&json!({
        "session_id": "s", "cwd": "/work", "hook_event_name": "PreToolUse",
        "permission_mode": "bypassPermissions", "tool_name": tool,
        "tool_input": tool_input, "tool_use_id": "t1"
    }))
    .unwrap()
}

fn decide(host: HookHost, state: State, bytes: &[u8], allowed: &[&str]) -> Decision {
    let allowed: Vec<String> = allowed.iter().map(|name| name.to_string()).collect();
    let rules = standard();
    let lockdown = match state {
        State::Rules => Lockdown::Rules(areas(&rules)),
        State::Unknown => Lockdown::Unknown,
    };
    decide_bytes(host, &lockdown, bytes, &allowed)
}

fn denied(decision: &Decision) -> &str {
    match decision {
        Decision::Deny(reason) => reason,
        Decision::Allow => panic!("expected a refusal"),
    }
}

#[test]
fn masks_lock_task_hook_off_allows_every_call_and_garbage() {
    for bytes in [
        input("Bash", json!({"command": "cat /secret/x"})),
        input("Read", json!({"file_path": "/secret/x"})),
        b"not json".to_vec(),
    ] {
        for host in [HookHost::Claude, HookHost::Codex] {
            assert_eq!(
                decide_bytes(host, &Lockdown::Off, &bytes, &[]),
                Decision::Allow
            );
        }
    }
}

#[test]
fn masks_lock_task_hook_on_refuses_native_tools_and_names_the_se_tool() {
    let cases = [
        (
            "Read",
            json!({"file_path": "/p/a"}),
            "mcp__plugin_smart-explorer_se__read",
        ),
        (
            "Write",
            json!({"file_path": "/p/a", "content": "x"}),
            "__write",
        ),
        (
            "Edit",
            json!({"file_path": "/p/a", "old_string": "a", "new_string": "b"}),
            "__edit",
        ),
        ("MultiEdit", json!({"file_path": "/p/a"}), "__edit"),
        (
            "NotebookEdit",
            json!({"notebook_path": "/p/n.ipynb"}),
            "__edit",
        ),
        ("Glob", json!({"pattern": "**/*.rs"}), "__search"),
        ("Grep", json!({"pattern": "x"}), "__grep"),
        ("LS", json!({"path": "/p"}), "__list"),
        (
            "LSP",
            json!({"operation": "hover", "filePath": "/p/a.rs"}),
            "__read",
        ),
        ("Bash", json!({"command": "cd /p && ls"}), "__shell"),
        ("PowerShell", json!({"command": "gci"}), "__shell"),
        ("Monitor", json!({"command": "tail -f /p/log"}), "__shell"),
        ("BashOutput", json!({"bash_id": "1"}), "__job_status"),
        ("TaskOutput", json!({"task_id": "1"}), "__job_status"),
    ];
    for (tool, tool_input, expected) in cases {
        for state in [State::Rules, State::Unknown] {
            let decision = decide(
                HookHost::Claude,
                state,
                &input(tool, tool_input.clone()),
                &[],
            );
            let reason = denied(&decision);
            assert!(reason.contains(expected), "{tool}: {reason}");
            if state == State::Unknown {
                assert!(reason.contains("fail-closed"), "{tool}: {reason}");
            }
        }
    }
    // Tools without a protected path run while the rules are known; with an
    // unreadable state every tool outside se and the safe list stays blocked.
    for tool in ["EnterWorktree", "SomeFutureTool"] {
        let bytes = input(tool, json!({}));
        assert_eq!(
            decide(HookHost::Claude, State::Rules, &bytes, &[]),
            Decision::Allow
        );
        assert!(
            denied(&decide(HookHost::Claude, State::Unknown, &bytes, &[]))
                .contains("Smart Explorer agent lockdown")
        );
    }
}

#[test]
fn masks_lock_task_hook_on_keeps_se_tools_and_tools_without_file_access() {
    // A fixed `cwd`: without one the hook takes the process's directory, on
    // Windows with its drive, which the drive-less test rules never match.
    let own = json!({"session_id":"s","cwd":"/work","hook_event_name":"PreToolUse",
        "tool_name":"mcp__plugin_smart-explorer_se__read","tool_input":{"target":"a"},
        "mcp_server":{"name":"plugin:smart-explorer:se","source":"plugin"}});
    let bytes = serde_json::to_vec(&own).unwrap();
    for state in [State::Rules, State::Unknown] {
        assert_eq!(
            decide(HookHost::Claude, state, &bytes, &[]),
            Decision::Allow
        );
    }
    let mut own_protected = own.clone();
    own_protected["tool_input"] = json!({"target": "/p/a"});
    let bytes = serde_json::to_vec(&own_protected).unwrap();
    assert_eq!(
        decide(HookHost::Claude, State::Rules, &bytes, &[]),
        Decision::Allow
    );
    // The same name from a user-configured server is not the plugin: it is
    // checked like every foreign tool.
    let mut spoof = own_protected.clone();
    spoof["mcp_server"]["source"] = json!("user");
    let bytes = serde_json::to_vec(&spoof).unwrap();
    for state in [State::Rules, State::Unknown] {
        assert!(matches!(
            decide(HookHost::Claude, state, &bytes, &[]),
            Decision::Deny(_)
        ));
    }
    for tool in [
        "TodoWrite",
        "Agent",
        "Task",
        "AskUserQuestion",
        "WebSearch",
        "ExitPlanMode",
        "Skill",
        "REPL",
    ] {
        for state in [State::Rules, State::Unknown] {
            assert_eq!(
                decide(HookHost::Claude, state, &input(tool, json!({})), &[]),
                Decision::Allow,
                "{tool}"
            );
        }
    }
}

#[test]
fn masks_lock_task_hook_codex_tools_and_allowed_servers() {
    // Full lockdown (state unreadable): only se, safe tools and allowed
    // servers.
    let codex = |tool: &str, allowed: &[&str]| {
        decide(
            HookHost::Codex,
            State::Unknown,
            &input(tool, json!({"command": "x"})),
            allowed,
        )
    };
    for tool in [
        "Bash",
        "apply_patch",
        "view_image",
        "mcp__filesystem__read_file",
    ] {
        let decision = codex(tool, &[]);
        assert!(
            denied(&decision).contains("mcp__smart-explorer__"),
            "{tool}"
        );
    }
    for tool in [
        "mcp__smart-explorer__grep",
        "update_plan",
        "spawn_agent",
        "request_user_input",
    ] {
        assert_eq!(codex(tool, &[]), Decision::Allow, "{tool}");
    }
    assert_eq!(
        codex("mcp__filesystem__read_file", &["filesystem"]),
        Decision::Allow
    );
    assert!(matches!(
        codex("mcp__filesystem2__read_file", &["filesystem"]),
        Decision::Deny(_)
    ));
    let named = json!({"cwd":"/work","hook_event_name":"PreToolUse","tool_name":"mcp__memory__store",
        "tool_input":{"file":"/p/a"},"mcp_server":{"name":"memory","source":"user"}});
    let bytes = serde_json::to_vec(&named).unwrap();
    for state in [State::Rules, State::Unknown] {
        assert_eq!(
            decide(HookHost::Claude, state, &bytes, &["memory"]),
            Decision::Allow
        );
        assert!(matches!(
            decide(HookHost::Claude, state, &bytes, &[]),
            Decision::Deny(_)
        ));
    }
    // Rules known: the Codex shell stays blocked, a foreign tool without a
    // protected path runs.
    let rules = |tool: &str| {
        decide(
            HookHost::Codex,
            State::Rules,
            &input(tool, json!({"command": "x"})),
            &[],
        )
    };
    assert!(denied(&rules("Bash")).contains("mcp__smart-explorer__shell"));
    assert_eq!(rules("mcp__filesystem__read_file"), Decision::Allow);
}

#[test]
fn masks_lock_task_hook_web_fetch_only_public_addresses() {
    let fetch = |url: &str| {
        decide(
            HookHost::Claude,
            State::Rules,
            &input("WebFetch", json!({"url": url, "prompt": "p"})),
            &[],
        )
    };
    for url in [
        "http://127.0.0.1:8080/x",
        "http://user@127.0.0.1/",
        "https://[::1]/",
        "http://[::ffff:10.0.0.1]/",
        "http://10.1.2.3/",
        "http://172.16.0.9/",
        "http://192.168.1.1/",
        "http://169.254.169.254/latest/meta-data",
        "http://100.64.0.1/",
        "http://0.0.0.0/",
        "http://[fd00::1]/",
        "http://[fe80::1]/",
        "http://localhost/",
        "http://printer.local/",
        "http://intranet/",
        "file:///etc/passwd",
        "ftp://example.org/",
        "not a url",
    ] {
        assert!(matches!(fetch(url), Decision::Deny(_)), "{url}");
    }
    // Literal public addresses need no name resolution.
    for url in [
        "https://93.184.215.14/",
        "http://[2606:2800:21f:cb07:6820:80da:af6b:8b2c]:8443/a",
    ] {
        assert_eq!(fetch(url), Decision::Allow, "{url}");
    }
    assert_eq!(
        super::hook_web::host_and_port("https://u:p@Example.ORG.:8443/a?b#c").unwrap(),
        ("example.org".to_string(), 8443)
    );
    assert!(matches!(
        decide(
            HookHost::Claude,
            State::Rules,
            &input("WebFetch", json!({})),
            &[]
        ),
        Decision::Deny(_)
    ));
}

#[test]
fn masks_lock_task_hook_events_resources_and_output_shape() {
    let skill = json!({"hook_event_name":"PreSkillShellCommand","command":"cat /p/a"});
    let bytes = serde_json::to_vec(&skill).unwrap();
    assert!(denied(&decide(HookHost::Claude, State::Rules, &bytes, &[])).contains("skills"));
    let other = serde_json::to_vec(&json!({"hook_event_name":"SessionStart"})).unwrap();
    assert_eq!(
        decide(HookHost::Claude, State::Rules, &other, &[]),
        Decision::Allow
    );
    assert!(matches!(
        decide(HookHost::Codex, State::Rules, b"{", &[]),
        Decision::Deny(_)
    ));
    let no_tool = serde_json::to_vec(&json!({"hook_event_name":"PreToolUse"})).unwrap();
    assert!(matches!(
        decide(HookHost::Codex, State::Rules, &no_tool, &[]),
        Decision::Deny(_)
    ));
    // Full lockdown: resources of foreign servers only when allowed.
    let resources = |server: Value, allowed: &[&str]| {
        decide(
            HookHost::Claude,
            State::Unknown,
            &input("ReadMcpResourceTool", json!({"server": server, "uri": "x"})),
            allowed,
        )
    };
    assert_eq!(
        resources(json!("plugin:smart-explorer:se"), &[]),
        Decision::Allow
    );
    assert_eq!(resources(json!("docs"), &["docs"]), Decision::Allow);
    assert!(matches!(resources(json!("docs"), &[]), Decision::Deny(_)));
    assert!(matches!(resources(Value::Null, &[]), Decision::Deny(_)));
    assert_eq!(
        deny_output("why"),
        json!({"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"deny","permissionDecisionReason":"why"}})
    );
}

/// Project Sync order of `se hook` (plan 2026-12-08 C4 „Stellen
/// Host-Hooks“): `Stop` first, `PostToolUse` of `shell`/`exec` to the job
/// hook and every other one to the project part, `SubagentStop` unanswered.
#[test]
fn project_sync_task_hook_routes_events() {
    let event = |name: &str, tool: &str| {
        route(
            &json!({"session_id": "s", "hook_event_name": name, "tool_name": tool,
            "tool_input": {}, "tool_response": {}, "tool_use_id": "toolu_1"}),
        )
    };
    let se = "mcp__plugin_smart-explorer_se__";
    assert_eq!(event("Stop", ""), Route::Stop);
    assert_eq!(event("SubagentStop", ""), Route::Silent);
    for tool in ["shell", "exec"] {
        assert_eq!(event("PostToolUse", &format!("{se}{tool}")), Route::JobPost);
    }
    for tool in [
        "Write".to_string(),
        "MultiEdit".to_string(),
        "apply_patch".to_string(),
        format!("{se}write"),
        format!("{se}move"),
    ] {
        assert_eq!(event("PostToolUse", &tool), Route::ProjectPost, "{tool}");
    }
    assert_eq!(event("PreToolUse", "Write"), Route::Pre);
    assert_eq!(event("PreSkillShellCommand", ""), Route::Pre);
    assert_eq!(event("SessionStart", ""), Route::Other);
    assert_eq!(route(&json!({})), Route::Other);
}
