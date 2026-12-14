//! Decisions of one agent host tool call shared by lockdown states and hooks
//! (plan 2026-11-28 S1, plan 2026-11-29 D4, plan 2026-12-14 Projektordner-Schutz,
//! `docs/refs/agy-hooks-contract-2026-12-14.md`).
//!
//! Keeps strict separation between:
//! - `is_configured_mcp_tool`: ALL configured MCP tools (never vetoed by
//!   project protection by default), and
//! - `se_call`: unambiguously identified Smart Explorer MCP tools trusted by
//!   Mask Lockdown and Project Sync notes (AGY single-underscore `mcp_...`
//!   names are NOT trusted as SE in Mask Lockdown).
#[path = "hook_call.rs"]
mod hook_call;

pub(super) use hook_call::{Decision, EventKind, HookCall, HookHost, SeCall};

use crate::cli::mcp::catalog::ALL_TOOL_NAMES;
use serde_json::Value;

pub(super) const CLAUDE_SE_PREFIX: &str = "mcp__plugin_smart-explorer_se__";
pub(super) const CODEX_SE_PREFIX: &str = "mcp__smart-explorer__";
const AGY_SE_PREFIX_DASH: &str = "mcp__smart-explorer__";
const AGY_SE_PREFIX_UNDER: &str = "mcp__smart_explorer__";

/// Server names the MCP resource tools of the hosts use for se.
const SE_SERVER_NAMES: [&str; 4] = [
    "plugin:smart-explorer:se",
    "plugin_smart-explorer_se",
    "smart-explorer",
    "smart_explorer",
];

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

/// AGY tools strictly without file, process, or delegation side effects (T1-13).
const AGY_SAFE: [&str; 2] = ["ask_question", "update_steps"];

/// Shell tools of all three hosts and their background output (blocked globally
/// while Mask Lockdown is active; inspected selectively by Project Protection).
const SHELL_TOOLS: [&str; 16] = [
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
    "run_command",
    "send_command_input",
    "command_status",
    "read_terminal",
    "manage_task",
    "run_workflow",
];

pub(super) const CLAUDE_HOST_WRITE: [&str; 4] = ["Write", "Edit", "MultiEdit", "NotebookEdit"];
pub(super) const AGY_HOST_WRITE: [&str; 6] = [
    "write_file",
    "edit_file",
    "write_to_file",
    "replace_file_content",
    "multi_replace_file_content",
    "apply_patch",
];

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
pub(super) const SE_PROJECT_TOOL: &str = "project";

pub(super) fn is_host_write(host: HookHost, tool: &str) -> bool {
    match host {
        HookHost::Claude => CLAUDE_HOST_WRITE.contains(&tool),
        HookHost::Codex => tool == "apply_patch",
        HookHost::Agy => AGY_HOST_WRITE.contains(&tool),
    }
}

/// Whether `tool` is ANY configured MCP tool (eager, lazy, or MCP resource).
/// In Project Protection, all configured MCP tools are allowed by default.
pub(super) fn is_configured_mcp_tool(host: HookHost, tool: &str) -> bool {
    if tool.starts_with("mcp__")
        || matches!(
            tool,
            "ListMcpResourcesTool"
                | "ReadMcpResourceTool"
                | "list_mcp_resources"
                | "list_mcp_resource_templates"
                | "read_mcp_resource"
        )
    {
        return true;
    }
    host == HookHost::Agy
        && (tool.starts_with("mcp_")
            || matches!(tool, "call_mcp_tool" | "list_resources" | "read_resource"))
}

/// Unambiguously resolves a Smart Explorer MCP call (name + real arguments).
/// For AGY (R2-H / T1-13), ONLY `call_mcp_tool` with exact SE server name,
/// known `ALL_TOOL_NAMES` entry and object `Arguments`, or double-underscore
/// `mcp__smart-explorer__<tool>` / `mcp__smart_explorer__<tool>` are trusted;
/// every single-underscore `mcp_...` name returns `None`.
pub(super) fn se_call<'a>(call: &HookCall<'a>) -> Option<SeCall<'a>> {
    let tool = call.tool?;
    match call.host {
        HookHost::Claude => {
            let source = call
                .raw
                .get("mcp_server")
                .and_then(|s| s.get("source"))
                .and_then(Value::as_str);
            tool.strip_prefix(CLAUDE_SE_PREFIX)
                .filter(|_| source.is_none_or(|s| s == "plugin"))
                .map(|name| SeCall {
                    name,
                    args: call.tool_input,
                })
        }
        HookHost::Codex => tool.strip_prefix(CODEX_SE_PREFIX).map(|name| SeCall {
            name,
            args: call.tool_input,
        }),
        HookHost::Agy => {
            if tool == "call_mcp_tool" {
                let server = call.tool_input.get("ServerName").and_then(Value::as_str)?;
                if !matches!(server, "smart-explorer" | "smart_explorer") {
                    return None;
                }
                let name = call.tool_input.get("ToolName").and_then(Value::as_str)?;
                if !ALL_TOOL_NAMES.contains(&name) {
                    return None;
                }
                let args = call.tool_input.get("Arguments").filter(|v| v.is_object())?;
                return Some(SeCall { name, args });
            }
            tool.strip_prefix(AGY_SE_PREFIX_DASH)
                .or_else(|| tool.strip_prefix(AGY_SE_PREFIX_UNDER))
                .filter(|name| ALL_TOOL_NAMES.contains(name))
                .map(|name| SeCall {
                    name,
                    args: call.tool_input,
                })
        }
    }
}

pub(super) fn is_se_write(name: &str) -> bool {
    SE_WRITE_TOOLS.contains(&name)
}

pub(super) fn is_safe(host: HookHost, tool: &str) -> bool {
    let safe: &[&str] = match host {
        HookHost::Claude => &CLAUDE_SAFE,
        HookHost::Codex => &CODEX_SAFE,
        HookHost::Agy => &AGY_SAFE,
    };
    safe.contains(&tool)
}

pub(super) fn is_shell(tool: &str) -> bool {
    SHELL_TOOLS.contains(&tool)
}

pub(super) fn is_mcp_call(host: HookHost, tool: &str) -> bool {
    tool.starts_with("mcp__")
        || (host == HookHost::Agy && (tool.starts_with("mcp_") || tool == "call_mcp_tool"))
}

pub(super) fn instead(host: HookHost, tool: &str) -> String {
    let se = |name: &str| match host {
        HookHost::Claude => format!("{CLAUDE_SE_PREFIX}{name}"),
        HookHost::Codex => format!("{CODEX_SE_PREFIX}{name}"),
        HookHost::Agy => format!("call_mcp_tool(smart-explorer, {name})"),
    };
    let tools: &[&str] = match tool {
        "Read" | "NotebookRead" | "read_file" | "view_file" | "view_file_outline"
        | "view_code_item" | "view_image" => &["read"],
        "Write" | "write_file" | "write_to_file" => &["write"],
        "Edit"
        | "MultiEdit"
        | "NotebookEdit"
        | "edit_file"
        | "replace_file_content"
        | "multi_replace_file_content" => &["edit", "apply_patch"],
        "apply_patch" => &["apply_patch", "edit"],
        "Glob" | "LS" | "find_by_name" | "list_dir" => &["search", "list"],
        "Grep" | "grep_files" | "grep_search" => &["grep"],
        "LSP" => &["grep", "read"],
        "Bash" | "PowerShell" | "Monitor" | "exec_command" | "shell" | "local_shell"
        | "unified_exec" | "write_stdin" | "run_command" | "send_command_input"
        | "manage_task" | "run_workflow" => &["shell"],
        "BashOutput" | "TaskOutput" | "command_status" | "read_terminal" => &["job_status"],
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

pub(super) fn shell_reason(host: HookHost, tool: &str) -> String {
    format!(
        "Smart Explorer agent lockdown: a mask list protects folders on this device, and a shell can open any file without naming it in the command, so `{tool}` is blocked while the lockdown is on. Use the Smart Explorer tools instead ({}); the Smart Explorer `shell` tool masks protected values in its output.",
        instead(host, tool)
    )
}

pub(super) fn web_fetch(tool_input: &Value) -> Decision {
    let url = tool_input
        .get("url")
        .or_else(|| tool_input.get("Url"))
        .and_then(Value::as_str);
    match url {
        Some(url) => match super::hook_web::check_url(url) {
            Ok(()) => Decision::Allow,
            Err(why) => Decision::Deny(format!(
                "Smart Explorer agent lockdown: WebFetch of `{url}` is blocked ({why}); only public web addresses may be fetched while a mask list protects folders."
            )),
        },
        None => Decision::Deny(
            "Smart Explorer agent lockdown: WebFetch without `url` is blocked.".into(),
        ),
    }
}

pub(super) fn decide_full_call(call: &HookCall<'_>, allowed_servers: &[String]) -> Decision {
    let Some(tool) = call.tool else {
        return Decision::Deny(
            "Smart Explorer agent lockdown: the tool call names no tool; it is blocked.".into(),
        );
    };
    if is_mcp_call(call.host, tool) {
        return decide_mcp(call, tool, allowed_servers);
    }
    if is_safe(call.host, tool) {
        return Decision::Allow;
    }
    match tool {
        "WebFetch" | "read_url_content" => web_fetch(call.tool_input),
        "ListMcpResourcesTool"
        | "ReadMcpResourceTool"
        | "list_mcp_resources"
        | "list_mcp_resource_templates"
        | "read_mcp_resource"
        | "list_resources"
        | "read_resource" => {
            let server = call
                .tool_input
                .get("server")
                .or_else(|| call.tool_input.get("ServerName"))
                .and_then(Value::as_str);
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
        _ => Decision::Deny(lockdown_reason(call.host, tool)),
    }
}

fn decide_mcp(call: &HookCall<'_>, tool: &str, allowed_servers: &[String]) -> Decision {
    if mcp_trusted_call(call, allowed_servers) {
        return Decision::Allow;
    }
    Decision::Deny(format!(
        "Smart Explorer agent lockdown: the MCP tool `{tool}` of another server is blocked while the mask list state cannot be read; the user can allow a server with `se masks servers allow <name>`. Use the Smart Explorer tools instead ({}).",
        instead(call.host, tool)
    ))
}

/// Whether the MCP tool call is an unambiguous se tool or one of a server the
/// user allowed. AGY single-underscore `mcp_...` names are never auto-trusted.
pub(super) fn mcp_trusted_call(call: &HookCall<'_>, allowed_servers: &[String]) -> bool {
    let Some(tool) = call.tool else {
        return false;
    };
    if se_call(call).is_some() {
        return true;
    }
    if call.host == HookHost::Agy && tool == "call_mcp_tool" {
        return call
            .tool_input
            .get("ServerName")
            .and_then(Value::as_str)
            .is_some_and(|name| server_allowed(name, allowed_servers));
    }
    if let Some(rest) = tool.strip_prefix("mcp__") {
        let server = call
            .raw
            .get("mcp_server")
            .and_then(|s| s.get("name"))
            .and_then(Value::as_str);
        let by_name = rest
            .split_once("__")
            .map(|(server, _)| server)
            .unwrap_or(rest);
        return server.is_some_and(|name| server_allowed(name, allowed_servers))
            || server_allowed(by_name, allowed_servers);
    }
    false
}

fn is_se_server(name: &str) -> bool {
    SE_SERVER_NAMES.contains(&name)
}

pub(super) fn is_se_server_name(name: &str) -> bool {
    is_se_server(name)
}

fn server_allowed(name: &str, allowed: &[String]) -> bool {
    allowed.iter().any(|entry| entry == name)
}

pub(super) fn skill_shell_reason() -> String {
    "Smart Explorer agent lockdown: shell commands embedded in skills are blocked while a mask list protects folders; run commands through the Smart Explorer `shell` tool.".into()
}

pub(super) fn unknown_state_reason() -> String {
    "Smart Explorer agent lockdown: the mask list state cannot be read, so every tool except the Smart Explorer tools is blocked until it can (fail-closed).".into()
}
