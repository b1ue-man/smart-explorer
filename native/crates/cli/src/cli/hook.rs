//! `se hook <claude|codex>`: the `PreToolUse` (and Claude Code
//! `PreSkillShellCommand`) hook of the agent hosts; in Claude Code also the
//! `PostToolUse` hook of `shell` and `exec` that reports the end of a job the
//! call left running (`post_tool_use`, `mcp/call_mark.rs`). For `PreToolUse`
//! it decides one tool call from stdin within milliseconds: while no active mask list has a protected
//! folder it prints nothing (the host's own permission flow continues); while
//! the rules are known it refuses only file accesses in protected folders,
//! shells as a whole and access to the se app data and installation
//! (`hook_paths.rs`); while the mask state cannot be read it refuses every
//! tool except the se tools and tools without file or process access
//! (`hook_policy::decide_full`). Output formats: Claude Code and Codex read
//! `hookSpecificOutput.permissionDecision = "deny"` with a non-empty reason
//! (docs/refs/agenten-sperre-elevation-2026-11-28.md §1.3, §2.1); exit 2 with
//! the reason on stderr is the fallback when stdout cannot be written.
//!
//! Project Sync (plan 2026-12-08 C4 „Stellen Host-Hooks“, C6) reads the
//! event first: `Stop` goes to `hook_project::stop`; `PostToolUse` of the
//! job tools to the job hook, every other one to
//! `hook_project::post_tool_use`; `PreToolUse` first to
//! `hook_project::pre_tool_use`, before the lockdown's early exit while it is
//! off (U14). `SubagentStop` is never answered. The project part never fails
//! (`hook_project.rs`).
#[path = "hook_elevate.rs"]
mod hook_elevate;
#[path = "hook_harden.rs"]
pub(super) mod hook_harden;
#[path = "hook_install.rs"]
pub(super) mod hook_install;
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
#[path = "hook_servers.rs"]
pub(super) mod hook_servers;
#[cfg(test)]
#[path = "hook_tests.rs"]
mod hook_tests;
#[path = "hook_web.rs"]
mod hook_web;

use hook_policy::{Decision, HookHost};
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

/// Which part answers one hook input (plan 2026-12-08 C4 „Stellen
/// Host-Hooks“).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Route {
    /// `hook_project::stop`.
    Stop,
    /// No answer (`SubagentStop`, B-08).
    Silent,
    /// The job hook of `shell` and `exec` (`post_tool_use`).
    JobPost,
    /// `hook_project::post_tool_use`.
    ProjectPost,
    /// `hook_project::pre_tool_use`, then the lockdown.
    Pre,
    /// Only the lockdown (unchanged).
    Other,
}

fn route(input: &Value) -> Route {
    match input["hook_event_name"].as_str() {
        Some("Stop") => Route::Stop,
        Some("SubagentStop") => Route::Silent,
        Some("PostToolUse") => {
            if input["tool_name"]
                .as_str()
                .is_some_and(hook_install::is_job_tool)
            {
                Route::JobPost
            } else {
                Route::ProjectPost
            }
        }
        Some("PreToolUse" | "PreSkillShellCommand") => Route::Pre,
        _ => Route::Other,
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
    let answer = value.as_ref().map_or(Route::Other, route);
    let mut project = None;
    if let Some(value) = &value {
        match answer {
            Route::Stop => {
                let reason = hook_project::stop(value);
                return Ok(emit_stop(args.host, reason.as_deref()));
            }
            Route::Silent => return Ok(0),
            Route::JobPost => return Ok(post_tool_use(value)),
            Route::ProjectPost => {
                let reason = hook_project::post_tool_use(args.host, value);
                return Ok(emit_block(reason.as_deref()));
            }
            Route::Pre => project = hook_project::pre_tool_use(args.host, value),
            Route::Other => {}
        }
    }
    let state = crate::masks::lock_state();
    let lockdown = match &state {
        crate::masks::LockState::Off => Lockdown::Off,
        crate::masks::LockState::Rules(rules) => Lockdown::Rules(hook_paths::Areas::current(rules)),
        crate::masks::LockState::Unknown => Lockdown::Unknown,
    };
    let decision = decide_input(args.host, &lockdown, project, &read, &input);
    let event = value
        .as_ref()
        .and_then(|value| value["hook_event_name"].as_str());
    Ok(emit(&decision, event))
}

/// Decision of a tool call: the Project Sync refusal `project` comes first,
/// also while the lockdown is off (plan 2026-12-08 C4, U14); without one the
/// lockdown decides unchanged.
fn decide_input(
    host: HookHost,
    lockdown: &Lockdown<'_>,
    project: Option<String>,
    read: &std::io::Result<usize>,
    input: &[u8],
) -> Decision {
    if let Some(reason) = project {
        return Decision::Deny(reason);
    }
    if matches!(lockdown, Lockdown::Off) {
        return Decision::Allow;
    }
    match read {
        Ok(_) if input.len() as u64 <= MAX_INPUT => {
            decide_bytes(host, lockdown, input, &allowed_servers())
        }
        Ok(_) => Decision::Deny(
            "Smart Explorer agent lockdown: the tool call is too large to check; it is blocked."
                .into(),
        ),
        Err(error) => Decision::Deny(format!(
            "Smart Explorer agent lockdown: the tool call could not be read ({error}); it is blocked."
        )),
    }
}

/// Claude Code `PostToolUse` of `shell` and `exec` (`asyncRewake`, D22): waits
/// for the end of the job the call left running and wakes the model with it
/// (exit 2, notice on stderr); exit 0 when the call left no job running.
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

/// Writes one JSON answer; `false` when stdout cannot be written.
fn print_json(value: &Value) -> bool {
    let mut stdout = std::io::stdout().lock();
    writeln!(stdout, "{value}")
        .and_then(|()| stdout.flush())
        .is_ok()
}

/// `PostToolUse` and `Stop`: `{"decision":"block","reason":…}` (both hosts;
/// exit 2 with the reason on stderr when stdout cannot be written, which
/// both hosts read the same way), nothing without a reason.
fn emit_block(reason: Option<&str>) -> i32 {
    let Some(reason) = reason else {
        return 0;
    };
    if print_json(&hook_project::block_output(reason)) {
        0
    } else {
        eprintln!("{reason}");
        2
    }
}

/// `Stop`: a block, or the answer that lets the session stop (Claude Code:
/// nothing; Codex: `{}`, plan 2026-12-08 C6 „Ausgabe bei Stop erlaubt“).
fn emit_stop(host: HookHost, reason: Option<&str>) -> i32 {
    if reason.is_some() {
        return emit_block(reason);
    }
    if let Some(allowed) = hook_project::stop_allowed_output(host) {
        // An unwritable stdout leaves nothing to do: the stop stays allowed.
        let _ = print_json(&allowed);
    }
    0
}

/// Decision for raw hook input bytes; separate from stdin for the tests.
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
    let decision = match value["hook_event_name"].as_str() {
        Some("PreSkillShellCommand") => Decision::Deny(hook_policy::skill_shell_reason()),
        // Events this hook is not registered for are never decided here.
        Some(event) if event != "PreToolUse" => Decision::Allow,
        _ => match lockdown {
            Lockdown::Rules(areas) => hook_paths::decide(host, &value, areas, allowed_servers),
            _ => hook_policy::decide_full(host, &value, allowed_servers),
        },
    };
    match (decision, lockdown) {
        (Decision::Deny(reason), Lockdown::Unknown) => {
            Decision::Deny(format!("{reason} {}", hook_policy::unknown_state_reason()))
        }
        (decision, _) => decision,
    }
}

/// Writes the decision; returns the exit status.
fn emit(decision: &Decision, event: Option<&str>) -> i32 {
    let Decision::Deny(reason) = decision else {
        return 0;
    };
    // `PreSkillShellCommand` documents only exit 2 as its block.
    if event == Some("PreSkillShellCommand") {
        eprintln!("{reason}");
        return 2;
    }
    if print_json(&deny_output(reason)) {
        0
    } else {
        eprintln!("{reason}");
        2
    }
}

/// The `PreToolUse` refusal both hosts read.
fn deny_output(reason: &str) -> Value {
    json!({"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"deny","permissionDecisionReason":reason}})
}

/// Foreign MCP servers the user allowed (`se masks servers`), readable
/// without the store key.
fn allowed_servers() -> Vec<String> {
    hook_servers::allowed()
}
