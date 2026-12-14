//! `se hook <claude|codex|agy>`: lifecycle hook entrypoint for Claude Code,
//! Codex, and Antigravity (AGY).
//!
//! Two-stage Pre pipeline (plan `docs/plaene/2026-12-14-projektordner-schutz/plan.md`):
//! 1. Project folder protection runs BEFORE Project Sync's `guarded`/
//!    `no_projects` fast-path and BEFORE Mask Lockdown's `Off` early-exit.
//!    Configured MCP tools are never vetoed by project protection.
//! 2. Classic Project Sync (`hook_project`) and Mask Lockdown (`hook_paths` /
//!    `hook_policy`) run unchanged afterwards.
//!
//! Host-specific output contracts:
//! - Claude Code & Codex: `hookSpecificOutput.permissionDecision = "deny"` on
//!   `PreToolUse` (stderr + exit 2 on `PreSkillShellCommand` or unwritable
//!   stdout); `{"decision":"block","reason":...}` on `PostToolUse`/`Stop`;
//!   empty on Claude allow, `{}` on Codex `Stop` allow.
//! - AGY (strict camelCase protojson, `docs/refs/agy-hooks-contract-2026-12-14.md`):
//!   `PreToolUse` always exits 0 with `{"decision":"allow"}` or
//!   `{"decision":"deny","reason":...}` (including fail-closed malformed input,
//!   because non-zero exit fails open on AGY user/workspace hooks!);
//!   `PostToolUse` emits `{}` + exit 0; `Stop` emits `{"decision":"allow"}` or
//!   `{"decision":"continue","reason":...}` + exit 0; other events emit `{}`.
#[cfg(test)]
#[path = "hook_agy_tests.rs"]
mod hook_agy_tests;
#[path = "hook_elevate.rs"]
pub(in crate::cli) mod hook_elevate;
#[path = "hook_harden.rs"]
pub(super) mod hook_harden;
#[path = "hook_install.rs"]
pub(super) mod hook_install;
#[path = "hook_install_agy.rs"]
pub(in crate::cli) mod hook_install_agy;
#[path = "hook_managed.rs"]
pub(super) mod hook_managed;
#[cfg(test)]
#[path = "hook_managed_tests.rs"]
mod hook_managed_tests;
#[path = "hook_paths.rs"]
mod hook_paths;
#[cfg(test)]
#[path = "hook_paths_tests.rs"]
mod hook_paths_tests;
#[path = "hook_policy.rs"]
mod hook_policy;
#[path = "hook_project.rs"]
mod hook_project;
#[path = "hook_project_protect.rs"]
mod hook_project_protect;
#[cfg(test)]
#[path = "hook_project_protect_extra_tests.rs"]
mod hook_project_protect_extra_tests;
#[cfg(test)]
#[path = "hook_project_protect_tests.rs"]
mod hook_project_protect_tests;
#[path = "hook_servers.rs"]
pub(super) mod hook_servers;
#[cfg(test)]
#[path = "hook_tests.rs"]
mod hook_tests;
#[path = "hook_web.rs"]
mod hook_web;

use hook_policy::{Decision, EventKind, HookCall, HookHost};
use serde_json::{json, Value};
use std::io::{Read, Write};

/// Largest hook input read (a `Write` call carries the whole file content).
const MAX_INPUT: u64 = 256 * 1024 * 1024;

#[derive(clap::Args)]
pub(super) struct HookArgs {
    /// Host whose hook input arrives on stdin.
    #[arg(value_enum)]
    host: HookHost,
}

/// Lockdown as the hook sees it (from `crate::masks`, no key needed).
enum Lockdown<'a> {
    Off,
    /// Rules known: refuse only accesses to protected areas.
    Rules(hook_paths::Areas<'a>),
    /// State unreadable: refuse every tool except se's (fail-closed).
    Unknown,
}

/// Which part answers one hook input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Route {
    Stop,
    Silent,
    JobPost,
    ProjectPost,
    Pre,
    Other,
}

#[cfg(test)]
fn route(input: &Value) -> Route {
    route_call(&HookCall::parse(HookHost::Claude, input))
}

fn route_call(call: &HookCall<'_>) -> Route {
    match call.event {
        EventKind::Stop => Route::Stop,
        EventKind::SubagentStop => Route::Silent,
        EventKind::PostToolUse => {
            if call.host == HookHost::Claude && call.tool.is_some_and(hook_install::is_job_tool) {
                Route::JobPost
            } else {
                Route::ProjectPost
            }
        }
        EventKind::PreToolUse | EventKind::PreSkillShell => Route::Pre,
        EventKind::Other => Route::Other,
    }
}

/// Rendered response of one hook invocation (`exit_code`, optional JSON for
/// stdout, optional stderr message). Shared by [`run`] and unit tests so tests
/// verify the real hook entrypoint, wire output and exit code (Tor 2 T2-16).
#[derive(Debug, PartialEq, Eq)]
pub(super) struct HookResponse {
    pub(super) code: i32,
    pub(super) stdout: Option<Value>,
    pub(super) stderr: Option<String>,
}

impl HookResponse {
    fn emit(self) -> i32 {
        if let Some(value) = &self.stdout {
            if !print_json(value) {
                if let Some(reason) = value
                    .get("reason")
                    .or_else(|| value.pointer("/hookSpecificOutput/permissionDecisionReason"))
                    .and_then(Value::as_str)
                {
                    eprintln!("{reason}");
                    return 2;
                }
            }
        }
        if let Some(msg) = &self.stderr {
            eprintln!("{msg}");
        }
        self.code
    }
}

pub(super) fn run(args: HookArgs) -> Result<i32, String> {
    let mut input = Vec::new();
    let read = std::io::stdin()
        .lock()
        .take(MAX_INPUT + 1)
        .read_to_end(&mut input);
    let value = match &read {
        Ok(_) if input.len() as u64 <= MAX_INPUT => serde_json::from_slice::<Value>(&input).ok(),
        _ => None,
    };
    if let Some(v) = &value {
        let call = HookCall::parse(args.host, v);
        if route_call(&call) == Route::JobPost {
            return Ok(post_tool_use(call.raw));
        }
    }
    let state = crate::masks::lock_state();
    let lockdown = match &state {
        crate::masks::LockState::Off => Lockdown::Off,
        crate::masks::LockState::Rules(rules) => Lockdown::Rules(hook_paths::Areas::current(rules)),
        crate::masks::LockState::Unknown => Lockdown::Unknown,
    };
    let resp = eval_hook(
        args.host,
        &read,
        &input,
        &crate::project::load_snapshot,
        &lockdown,
        &allowed_servers(),
        &hook_project::pre_tool_use_call,
        &hook_project::post_tool_use_call,
        &hook_project::stop_call,
    );
    Ok(resp.emit())
}

#[allow(clippy::too_many_arguments)]
fn eval_hook(
    host: HookHost,
    read: &std::io::Result<usize>,
    input: &[u8],
    load_snapshot: &dyn Fn() -> crate::project::ProtectionSnapshot,
    lockdown: &Lockdown<'_>,
    allowed: &[String],
    project_pre: &dyn Fn(&HookCall<'_>) -> Option<String>,
    project_post: &dyn Fn(&HookCall<'_>) -> Option<String>,
    project_stop: &dyn Fn(&HookCall<'_>) -> Option<String>,
) -> HookResponse {
    let value = match read {
        Ok(_) if input.len() as u64 <= MAX_INPUT => serde_json::from_slice::<Value>(input).ok(),
        _ => None,
    };
    let call = value.as_ref().map(|v| HookCall::parse(host, v));
    let answer = call.as_ref().map_or(Route::Other, route_call);
    let mut project = None;
    if let Some(call) = &call {
        match answer {
            Route::Stop => return render_stop(host, project_stop(call).as_deref()),
            Route::Silent => return render_silent(host),
            Route::JobPost => return render_silent(host),
            Route::ProjectPost => return render_post(host, project_post(call).as_deref()),
            Route::Pre => {
                // Stage 1: Project folder protection BEFORE classic Project Sync
                // `guarded`/`no_projects` and BEFORE Mask Lockdown's `Off` exit.
                let snapshot = load_snapshot();
                if let Some(reason) = hook_project_protect::decide_with(&snapshot, call) {
                    return render_for_host(host, &Decision::Deny(reason), Some(call.event));
                }
                project = project_pre(call);
            }
            Route::Other => {
                if host == HookHost::Agy && call.raw_event.is_some() {
                    return render_silent(host);
                }
            }
        }
    } else {
        let detail = match read {
            Ok(_) if input.len() as u64 > MAX_INPUT => "Eingabe zu groß".to_string(),
            Ok(_) => "kein gültiges JSON".to_string(),
            Err(error) => error.to_string(),
        };
        let snapshot = load_snapshot();
        if let Some(reason) = hook_project_protect::unreadable_input_reason(&snapshot, &detail) {
            return render_for_host(host, &Decision::Deny(reason), None);
        }
    }
    let decision = decide_input_with(host, lockdown, project, read, input, allowed);
    let event = call.as_ref().map(|c| c.event);
    render_for_host(host, &decision, event)
}

/// Decision of a tool call: project refusal `project` comes first (also while
/// mask lockdown is off); without one the lockdown decides unchanged.
#[cfg(test)]
fn decide_input(
    host: HookHost,
    lockdown: &Lockdown<'_>,
    project: Option<String>,
    read: &std::io::Result<usize>,
    input: &[u8],
) -> Decision {
    decide_input_with(host, lockdown, project, read, input, &allowed_servers())
}

fn decide_input_with(
    host: HookHost,
    lockdown: &Lockdown<'_>,
    project: Option<String>,
    read: &std::io::Result<usize>,
    input: &[u8],
    allowed: &[String],
) -> Decision {
    if let Some(reason) = project {
        return Decision::Deny(reason);
    }
    if matches!(lockdown, Lockdown::Off) {
        return Decision::Allow;
    }
    match read {
        Ok(_) if input.len() as u64 <= MAX_INPUT => decide_bytes(host, lockdown, input, allowed),
        Ok(_) => Decision::Deny(
            "Smart Explorer agent lockdown: the tool call is too large to check; it is blocked."
                .into(),
        ),
        Err(error) => Decision::Deny(format!(
            "Smart Explorer agent lockdown: the tool call could not be read ({error}); it is blocked."
        )),
    }
}

/// Claude Code `PostToolUse` of `shell` and `exec` (`asyncRewake`, D22).
fn post_tool_use(input: &Value) -> i32 {
    let notice = input["tool_use_id"]
        .as_str()
        .and_then(super::mcp::call_mark::wait_for_end);
    match notice {
        Some(notice) => {
            eprintln!("{notice}");
            2
        }
        None => 0,
    }
}

fn print_json(value: &Value) -> bool {
    let mut stdout = std::io::stdout().lock();
    writeln!(stdout, "{value}")
        .and_then(|()| stdout.flush())
        .is_ok()
}

fn render_silent(host: HookHost) -> HookResponse {
    HookResponse {
        code: 0,
        stdout: (host == HookHost::Agy).then(|| json!({})),
        stderr: None,
    }
}

fn render_post(host: HookHost, reason: Option<&str>) -> HookResponse {
    if host == HookHost::Agy {
        return HookResponse {
            code: 0,
            stdout: Some(json!({})),
            stderr: None,
        };
    }
    render_block(reason)
}

fn render_block(reason: Option<&str>) -> HookResponse {
    HookResponse {
        code: 0,
        stdout: reason.map(hook_project::block_output),
        stderr: None,
    }
}

fn render_stop(host: HookHost, reason: Option<&str>) -> HookResponse {
    if host == HookHost::Agy {
        let payload = match reason {
            Some(reason) => json!({"decision": "continue", "reason": reason}),
            None => json!({"decision": "allow"}),
        };
        return HookResponse {
            code: 0,
            stdout: Some(payload),
            stderr: None,
        };
    }
    if reason.is_some() {
        return render_block(reason);
    }
    HookResponse {
        code: 0,
        stdout: hook_project::stop_allowed_output(host),
        stderr: None,
    }
}

/// Decision for raw hook input bytes; separate from stdin for tests.
fn decide_bytes(
    host: HookHost,
    lockdown: &Lockdown<'_>,
    input: &[u8],
    allowed_servers: &[String],
) -> Decision {
    if matches!(lockdown, Lockdown::Off) {
        return Decision::Allow;
    }
    let Ok(value) = serde_json::from_slice::<Value>(input) else {
        return Decision::Deny(
            "Smart Explorer agent lockdown: the hook input is not JSON; the tool call is blocked."
                .into(),
        );
    };
    let call = HookCall::parse(host, &value);
    let decision = match call.event {
        EventKind::PreSkillShell => Decision::Deny(hook_policy::skill_shell_reason()),
        EventKind::Other if call.raw_event.is_some() => Decision::Allow,
        EventKind::PostToolUse | EventKind::Stop | EventKind::SubagentStop => Decision::Allow,
        EventKind::PreToolUse | EventKind::Other => match lockdown {
            Lockdown::Rules(areas) => hook_paths::decide_call(&call, areas, allowed_servers),
            _ => hook_policy::decide_full_call(&call, allowed_servers),
        },
    };
    match (decision, lockdown) {
        (Decision::Deny(reason), Lockdown::Unknown) => {
            Decision::Deny(format!("{reason} {}", hook_policy::unknown_state_reason()))
        }
        (decision, _) => decision,
    }
}

/// Host-aware PreToolUse/PreSkillShell renderer.
fn render_for_host(host: HookHost, decision: &Decision, event: Option<EventKind>) -> HookResponse {
    if host == HookHost::Agy {
        let payload = match decision {
            Decision::Allow => {
                if matches!(event, Some(EventKind::PreToolUse) | None) {
                    json!({"decision": "allow"})
                } else {
                    json!({})
                }
            }
            Decision::Deny(reason) => json!({"decision": "deny", "reason": reason}),
        };
        return HookResponse {
            code: 0,
            stdout: Some(payload),
            stderr: None,
        };
    }
    let Decision::Deny(reason) = decision else {
        return HookResponse {
            code: 0,
            stdout: None,
            stderr: None,
        };
    };
    if event == Some(EventKind::PreSkillShell) {
        return HookResponse {
            code: 2,
            stdout: None,
            stderr: Some(reason.clone()),
        };
    }
    HookResponse {
        code: 0,
        stdout: Some(deny_output(reason)),
        stderr: None,
    }
}

/// The `PreToolUse` refusal Claude Code and Codex read.
fn deny_output(reason: &str) -> Value {
    json!({"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"deny","permissionDecisionReason":reason}})
}

fn allowed_servers() -> Vec<String> {
    hook_servers::allowed()
}
