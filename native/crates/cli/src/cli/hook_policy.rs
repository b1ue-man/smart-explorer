//! Decisions of one agent host tool call shared by both lockdown states
//! (plan 2026-11-28 S1, plan 2026-11-29 D4, docs/refs/agenten-sperre-elevation-2026-11-28.md
//! §1.2, §2.2). While the mask state is known (`hook_paths.rs`) only file
//! accesses in protected folders are refused, and shells as a whole; while it
//! cannot be read (`decide_full`) the se tools and tools without file or
//! process access stay, every native file, shell, notebook and LSP tool, the
//! output of background shells and every foreign MCP tool except the servers
//! the user allowed are refused, web fetches to loopback, private addresses and
//! `file:` in both states. Unknown tools are refused there (fail-closed).
use serde_json::Value;

/// The agent host whose hook input is decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub(super) enum HookHost {
    Claude,
    Codex,
}

/// Outcome of one decision: no output (the host's own permission flow
/// continues) or a refusal with the reason the agent reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Decision {
    Allow,
    Deny(String),
}

/// Claude Code names the plugin's tools `mcp__plugin_<plugin>_<server>__<tool>`
/// (`plugin/claude.rs`, report field `tools`).
pub(super) const CLAUDE_SE_PREFIX: &str = "mcp__plugin_smart-explorer_se__";
/// Codex names them `mcp__<server>__<tool>` with the server key of
/// `plugin/codex.rs` (`[mcp_servers.smart-explorer]`).
pub(super) const CODEX_SE_PREFIX: &str = "mcp__smart-explorer__";
/// Server names the MCP resource tools of both hosts use for se.
const SE_SERVER_NAMES: [&str; 3] = [
    "plugin:smart-explorer:se",
    "plugin_smart-explorer_se",
    "smart-explorer",
];

/// Claude Code tools without file or process access (CC-tools, CC-hooks).
/// `REPL` (Code Mode) only orchestrates calls, each of which reaches this hook
/// under its own name (CC-codemode „Permission checks“).
const CLAUDE_SAFE: [&str; 23] = [
    "Agent",
    "Task",
    "AskUserQuestion",
    "TodoWrite",
    "TaskCreate",
    "TaskUpdate",
    "TaskList",
    "TaskGet",
    "TaskStop",
    "KillShell",
    "KillBash",
    "ExitPlanMode",
    "EnterPlanMode",
    "WebSearch",
    "Skill",
    "ToolSearch",
    "SlashCommand",
    "EndConversation",
    "CronCreate",
    "CronDelete",
    "CronList",
    "SendMessage",
    "REPL",
];

/// Codex local function tools without file or process access (CX-src
/// `core/src/tools/spec_plan.rs`; hosted `web_search` never reaches a hook).
const CODEX_SAFE: [&str; 8] = [
    "update_plan",
    "spawn_agent",
    "Agent",
    "send_input",
    "wait",
    "close_agent",
    "resume_agent",
    "request_user_input",
];

/// Shell tools of both hosts and their background output: a shell can open
/// any file without naming it, so they stay refused while the lockdown is on
/// (plan 2026-11-29 C5).
const SHELL_TOOLS: [&str; 10] = [
    "Bash",
    "PowerShell",
    "Monitor",
    "BashOutput",
    "TaskOutput",
    "shell",
    "exec_command",
    "local_shell",
    "unified_exec",
    "write_stdin",
];

/// Claude Code's own file tools that write (Project Sync, plan 2026-12-08
/// C4 „Stellen Host-Hooks“); Codex writes with `apply_patch`.
pub(super) const CLAUDE_HOST_WRITE: [&str; 4] = ["Write", "Edit", "MultiEdit", "NotebookEdit"];
/// The se tools that write files (plan 2026-12-08 C6 (c)).
pub(super) const SE_WRITE_TOOLS: [&str; 8] = [
    "write",
    "edit",
    "apply_patch",
    "replace",
    "mkdir",
    "remove",
    "copy",
    "move",
];
/// The se tool of Project Sync (plan 2026-12-08 C6 (a)).
pub(super) const SE_PROJECT_TOOL: &str = "project";

/// Whether `tool` is a file tool of `host` itself that writes.
pub(super) fn is_host_write(host: HookHost, tool: &str) -> bool {
    match host {
        HookHost::Claude => CLAUDE_HOST_WRITE.contains(&tool),
        HookHost::Codex => tool == "apply_patch",
    }
}

/// The name of the se tool `tool` of `host` without its prefix; `None` for
/// every other tool. A Claude Code server that only carries the plugin's
/// name is not the plugin (CC-hooks „Match MCP tools“: trust by `source`).
pub(super) fn se_tool<'t>(host: HookHost, tool: &'t str, input: &Value) -> Option<&'t str> {
    match host {
        HookHost::Claude => {
            let source = input
                .get("mcp_server")
                .and_then(|server| server.get("source"))
                .and_then(Value::as_str);
            tool.strip_prefix(CLAUDE_SE_PREFIX)
                .filter(|_| source.is_none_or(|s| s == "plugin"))
        }
        HookHost::Codex => tool.strip_prefix(CODEX_SE_PREFIX),
    }
}

/// Whether the se tool `name` (without prefix) writes files.
pub(super) fn is_se_write(name: &str) -> bool {
    SE_WRITE_TOOLS.contains(&name)
}

/// Whether `tool` of `host` has no file or process access.
pub(super) fn is_safe(host: HookHost, tool: &str) -> bool {
    let safe: &[&str] = match host {
        HookHost::Claude => &CLAUDE_SAFE,
        HookHost::Codex => &CODEX_SAFE,
    };
    safe.contains(&tool)
}

/// Whether `tool` runs or reads a shell.
pub(super) fn is_shell(tool: &str) -> bool {
    SHELL_TOOLS.contains(&tool)
}

/// The se tool an agent uses instead of a refused native tool.
pub(super) fn instead(host: HookHost, tool: &str) -> String {
    let se = |name: &str| match host {
        HookHost::Claude => format!("{CLAUDE_SE_PREFIX}{name}"),
        HookHost::Codex => format!("{CODEX_SE_PREFIX}{name}"),
    };
    let tools: &[&str] = match tool {
        "Read" | "NotebookRead" => &["read"],
        "Write" => &["write"],
        "Edit" | "MultiEdit" | "NotebookEdit" => &["edit", "apply_patch"],
        "apply_patch" => &["apply_patch", "edit"],
        "Glob" | "LS" => &["search", "list"],
        "Grep" => &["grep"],
        "LSP" => &["grep", "read"],
        "Bash" | "PowerShell" | "Monitor" | "exec_command" | "shell" | "local_shell"
        | "unified_exec" | "write_stdin" => &["shell"],
        "BashOutput" | "TaskOutput" => &["job_status"],
        _ => &["list", "read", "grep", "edit", "shell"],
    };
    tools
        .iter()
        .map(|name| se(name))
        .collect::<Vec<_>>()
        .join(", ")
}

fn lockdown_reason(host: HookHost, tool: &str) -> String {
    format!(
        "Smart Explorer agent lockdown: a mask list protects folders on this device, so `{tool}` is blocked for every path. Use the Smart Explorer tools instead ({}); they mask protected values in every answer.",
        instead(host, tool)
    )
}

/// Refusal of a shell tool while the mask rules are known.
pub(super) fn shell_reason(host: HookHost, tool: &str) -> String {
    format!(
        "Smart Explorer agent lockdown: a mask list protects folders on this device, and a shell can open any file without naming it in the command, so `{tool}` is blocked while the lockdown is on. Use the Smart Explorer tools instead ({}); the Smart Explorer `shell` tool masks protected values in its output.",
        instead(host, tool)
    )
}

/// `WebFetch`: only public web addresses (`hook_web.rs`).
pub(super) fn web_fetch(tool_input: &Value) -> Decision {
    match tool_input.get("url").and_then(Value::as_str) {
        Some(url) => match super::hook_web::check_url(url) {
            Ok(()) => Decision::Allow,
            Err(why) => Decision::Deny(format!(
                "Smart Explorer agent lockdown: WebFetch of `{url}` is blocked ({why}); only public web addresses may be fetched while a mask list protects folders."
            )),
        },
        None => Decision::Deny("Smart Explorer agent lockdown: WebFetch without `url` is blocked.".into()),
    }
}

/// Decides one `PreToolUse` input of `host` while the mask state cannot be
/// read (full lockdown, fail-closed). `allowed_servers` are the foreign MCP
/// servers the user allowed (names as configured in the host).
pub(super) fn decide_full(host: HookHost, input: &Value, allowed_servers: &[String]) -> Decision {
    let Some(tool) = input.get("tool_name").and_then(Value::as_str) else {
        return Decision::Deny(
            "Smart Explorer agent lockdown: the tool call names no tool; it is blocked.".into(),
        );
    };
    let tool_input = input.get("tool_input").unwrap_or(&Value::Null);
    if tool.starts_with("mcp__") {
        return decide_mcp(host, tool, input, allowed_servers);
    }
    if is_safe(host, tool) {
        return Decision::Allow;
    }
    match tool {
        "WebFetch" => web_fetch(tool_input),
        "ListMcpResourcesTool"
        | "ReadMcpResourceTool"
        | "list_mcp_resources"
        | "list_mcp_resource_templates"
        | "read_mcp_resource" => {
            let server = tool_input.get("server").and_then(Value::as_str);
            match server {
                Some(server) if is_se_server(server) || server_allowed(server, allowed_servers) => {
                    Decision::Allow
                }
                _ => Decision::Deny(format!(
                    "Smart Explorer agent lockdown: MCP resources of server `{}` are blocked; only Smart Explorer and the servers the user allowed (`se masks servers`) are reachable.",
                    server.unwrap_or("(all servers)")
                )),
            }
        }
        _ => Decision::Deny(lockdown_reason(host, tool)),
    }
}

fn decide_mcp(host: HookHost, tool: &str, input: &Value, allowed_servers: &[String]) -> Decision {
    if mcp_trusted(host, tool, input, allowed_servers) {
        return Decision::Allow;
    }
    Decision::Deny(format!(
        "Smart Explorer agent lockdown: the MCP tool `{tool}` of another server is blocked while the mask list state cannot be read; the user can allow a server with `se masks servers allow <name>`. Use the Smart Explorer tools instead ({}).",
        instead(host, tool)
    ))
}

/// Whether the MCP tool `tool` is an se tool or one of a server the user
/// allowed.
pub(super) fn mcp_trusted(
    host: HookHost,
    tool: &str,
    input: &Value,
    allowed_servers: &[String],
) -> bool {
    let rest = tool.strip_prefix("mcp__").unwrap_or(tool);
    if se_tool(host, tool, input).is_some() {
        return true;
    }
    let server = input
        .get("mcp_server")
        .and_then(|server| server.get("name"))
        .and_then(Value::as_str);
    let by_name = rest
        .split_once("__")
        .map(|(server, _)| server)
        .unwrap_or(rest);
    server.is_some_and(|name| server_allowed(name, allowed_servers))
        || server_allowed(by_name, allowed_servers)
}

fn is_se_server(name: &str) -> bool {
    SE_SERVER_NAMES.contains(&name)
}

/// Whether `name` is one of the names under which the hosts know se.
pub(super) fn is_se_server_name(name: &str) -> bool {
    is_se_server(name)
}

fn server_allowed(name: &str, allowed: &[String]) -> bool {
    allowed.iter().any(|entry| entry == name)
}

/// Reason for a refused skill shell command (`PreSkillShellCommand`).
pub(super) fn skill_shell_reason() -> String {
    "Smart Explorer agent lockdown: shell commands embedded in skills are blocked while a mask list protects folders; run commands through the Smart Explorer `shell` tool.".into()
}

/// Reason while the mask state cannot be read (fail-closed).
pub(super) fn unknown_state_reason() -> String {
    "Smart Explorer agent lockdown: the mask list state cannot be read, so every tool except the Smart Explorer tools is blocked until it can (fail-closed).".into()
}
