//! Normalized hook payload model shared by all three providers (Claude Code,
//! Codex, and Antigravity / AGY; contract `docs/refs/agy-hooks-contract-2026-12-14.md`).
use serde_json::Value;

/// The agent host whose hook input is decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub(in crate::cli::hook) enum HookHost {
    Claude,
    Codex,
    Agy,
}

/// Normalized lifecycle event across Claude Code, Codex, and AGY.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::cli::hook) enum EventKind {
    PreToolUse,
    PreSkillShell,
    PostToolUse,
    Stop,
    SubagentStop,
    Other,
}

/// Normalized view of one hook payload parsed from stdin JSON.
#[derive(Clone, Debug)]
pub(in crate::cli::hook) struct HookCall<'a> {
    pub(in crate::cli::hook) host: HookHost,
    pub(in crate::cli::hook) event: EventKind,
    pub(in crate::cli::hook) raw_event: Option<&'a str>,
    pub(in crate::cli::hook) tool: Option<&'a str>,
    pub(in crate::cli::hook) tool_input: &'a Value,
    pub(in crate::cli::hook) tool_use_id: Option<&'a str>,
    pub(in crate::cli::hook) session_id: Option<&'a str>,
    pub(in crate::cli::hook) cwd: Option<&'a str>,
    pub(in crate::cli::hook) workspace_paths: Vec<&'a str>,
    pub(in crate::cli::hook) transcript_path: Option<&'a str>,
    pub(in crate::cli::hook) error: Option<&'a str>,
    pub(in crate::cli::hook) termination_reason: Option<&'a str>,
    pub(in crate::cli::hook) continuation_active: bool,
    pub(in crate::cli::hook) raw: &'a Value,
}

impl<'a> HookCall<'a> {
    pub(in crate::cli::hook) fn parse(host: HookHost, input: &'a Value) -> Self {
        let raw_event = match host {
            HookHost::Agy => input.get("hookEventName").and_then(Value::as_str),
            HookHost::Claude | HookHost::Codex => {
                input.get("hook_event_name").and_then(Value::as_str)
            }
        };
        let event = match raw_event {
            Some("PreToolUse") => EventKind::PreToolUse,
            Some("PreSkillShellCommand") => EventKind::PreSkillShell,
            Some("PostToolUse") => EventKind::PostToolUse,
            Some("Stop") => EventKind::Stop,
            Some("SubagentStop") => EventKind::SubagentStop,
            _ => EventKind::Other,
        };
        let (tool, tool_input, tool_use_id, session_id, transcript_path) = match host {
            HookHost::Agy => {
                let tc = input.get("toolCall");
                (
                    tc.and_then(|c| c.get("name")).and_then(Value::as_str),
                    tc.and_then(|c| c.get("args")).unwrap_or(&Value::Null),
                    tc.and_then(|c| c.get("id"))
                        .and_then(Value::as_str)
                        .filter(|s| !s.is_empty()),
                    input
                        .get("conversationId")
                        .and_then(Value::as_str)
                        .filter(|s| !s.is_empty()),
                    input
                        .get("transcriptPath")
                        .and_then(Value::as_str)
                        .filter(|s| !s.is_empty()),
                )
            }
            HookHost::Claude | HookHost::Codex => (
                input.get("tool_name").and_then(Value::as_str),
                input.get("tool_input").unwrap_or(&Value::Null),
                input
                    .get("tool_use_id")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty()),
                input
                    .get("session_id")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty()),
                input
                    .get("transcript_path")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty()),
            ),
        };
        let cwd = input
            .get("cwd")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty());
        let workspace_paths = if host == HookHost::Agy {
            input
                .get("workspacePaths")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(Value::as_str)
                        .filter(|s| !s.trim().is_empty())
                        .collect()
                })
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        let error = (host == HookHost::Agy)
            .then(|| {
                input
                    .get("error")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
            })
            .flatten();
        let termination_reason = (host == HookHost::Agy)
            .then(|| {
                input
                    .get("terminationReason")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
            })
            .flatten();
        let continuation_active = host == HookHost::Agy
            && input
                .get("continuationActive")
                .and_then(Value::as_bool)
                .unwrap_or(false);
        Self {
            host,
            event,
            raw_event,
            tool,
            tool_input,
            tool_use_id,
            session_id,
            cwd,
            workspace_paths,
            transcript_path,
            error,
            termination_reason,
            continuation_active,
            raw: input,
        }
    }
}

/// Unambiguously identified Smart Explorer MCP tool call with its real args.
#[derive(Clone, Copy, Debug)]
pub(in crate::cli::hook) struct SeCall<'a> {
    pub(in crate::cli::hook) name: &'a str,
    pub(in crate::cli::hook) args: &'a Value,
}

/// Outcome of one decision: allow or a refusal with the reason the agent reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::cli::hook) enum Decision {
    Allow,
    Deny(String),
}
