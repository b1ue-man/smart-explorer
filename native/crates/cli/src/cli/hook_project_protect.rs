//! Project folder protection inside `se hook <claude|codex|agy>` (plan
//! `docs/plaene/2026-12-14-projektordner-schutz/plan.md`, M3).
//!
//! Runs BEFORE classic Project Sync's `guarded`/`no_projects` fast-path and
//! BEFORE Mask Lockdown's `Off` early-exit.
//!
//! Core guarantees:
//! - ALL configured MCP tools (`mcp__*`, AGY `mcp_*`, `call_mcp_tool`,
//!   resource tools) are ALLOWED by default here (zero veto, even in `Strict`
//!   or `Unreadable`/`Broken`; Mask Lockdown and server-side `se mcp` guards
//!   still run unchanged).
//! - Unreadable/broken system registry or local project store fails closed
//!   for host writes, host shells, `PreSkillShell`, `run_workflow`, unverified
//!   host continuations, AND host read/search tools (possible `Strict`).
//! - Normal host shells outside protected projects and control planes remain
//!   usable (no global shell ban).
//! - Unverified non-empty host shell continuations (`send_command_input`,
//!   `manage_task(Action="send_input")`, Codex `write_stdin`) are refused
//!   starting at `SeOnly` (R2-D), while queries (`list`/`status`/`kill`),
//!   empty input, and fresh verifiable shells outside protected projects stay
//!   allowed.
//! - Applies uniformly in all 5 `WorkState`s with NO exception / bypass.
use super::hook_paths::{self, resolve::patch_raw_paths};
use super::hook_policy::{self, EventKind, HookCall, HookHost};
use super::hook_project::places::{host_read_targets, host_write_raw_paths};
use crate::project::{
    check_direct_access, evaluate_shell, AccessKind, AccessReach, ProjectProtection,
    ProtectionSnapshot, ShellDialect, ShellInput,
};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Evaluates `call` against `snapshot` (`None` = no project-protection veto).
pub(super) fn decide_with(snapshot: &ProtectionSnapshot, call: &HookCall<'_>) -> Option<String> {
    if !snapshot.is_enforcing() {
        return None;
    }
    match call.event {
        EventKind::PreSkillShell => decide_skill_shell(snapshot, call),
        EventKind::PreToolUse => decide_pre_tool(snapshot, call),
        _ => None,
    }
}

/// Refusal when stdin could not be read/parsed while project protection is
/// enforcing (`SeOnly`..`Strict` or `Unreadable`/`Broken`).
pub(super) fn unreadable_input_reason(
    snapshot: &ProtectionSnapshot,
    detail: &str,
) -> Option<String> {
    if !snapshot.is_enforcing() {
        return None;
    }
    Some(format!(
        "Smart Explorer Projektschutz: Hook-Eingabe unlesbar ({detail}); Tool-Aufruf sicherheitshalber blockiert."
    ))
}

fn decide_skill_shell(snapshot: &ProtectionSnapshot, call: &HookCall<'_>) -> Option<String> {
    if let Some(reason) = snapshot.unreadable_reason() {
        return Some(format!(
            "Smart Explorer Projektschutz (fail-closed): {reason} – Skill-Shell-Befehl verweigert."
        ));
    }
    let command = first_text(call.tool_input, &["command", "cmd", "CommandLine"])
        .or_else(|| first_text(call.raw, &["command", "cmd", "CommandLine"]));
    let Some(command) = command else {
        return Some(
            "Smart Explorer Projektschutz: `PreSkillShellCommand` ohne Befehl – sicherheitshalber blockiert."
                .into(),
        );
    };
    let cwds = resolved_shell_cwds(
        call,
        first_text(call.tool_input, &["cwd", "Cwd", "workdir"]),
    );
    let (refusal, _) = evaluate_shell(
        snapshot,
        ShellInput::Command {
            text: command,
            dialect: default_dialect(),
        },
        &cwds,
        &BTreeMap::new(),
        ProjectProtection::SeOnly,
        false,
        None,
    );
    refusal
}

fn decide_pre_tool(snapshot: &ProtectionSnapshot, call: &HookCall<'_>) -> Option<String> {
    let Some(tool) = call.tool else {
        return Some(
            "Smart Explorer Projektschutz: Tool-Aufruf nennt keinen Werkzeugnamen – blockiert."
                .into(),
        );
    };
    // Direct user requirement: ALL configured MCP tools pass project
    // protection by default without veto (even under Strict/Unreadable/Broken).
    if hook_policy::is_configured_mcp_tool(call.host, tool) {
        return None;
    }
    if hook_policy::is_safe(call.host, tool)
        || matches!(
            tool,
            "BashOutput" | "TaskOutput" | "command_status" | "read_terminal"
        )
    {
        return None;
    }
    if let Some(decision) = decide_host_continuation(snapshot, call, tool) {
        return decision;
    }
    if hook_policy::is_host_write(call.host, tool) {
        return decide_host_write(snapshot, call, tool);
    }
    if is_host_shell_exec(tool) {
        return decide_host_shell(snapshot, call, tool);
    }
    if call.host == HookHost::Agy && tool == "run_workflow" {
        return decide_run_workflow(snapshot, call);
    }
    if let Some(read_targets) = host_read_targets(tool, call.tool_input) {
        return decide_host_read(snapshot, call, tool, read_targets);
    }
    if let Some(reason) = snapshot.unreadable_reason() {
        return Some(format!(
            "Smart Explorer Projektschutz (fail-closed): {reason} – Host-Tool `{tool}` blockiert."
        ));
    }
    None
}

fn decide_host_continuation(
    snapshot: &ProtectionSnapshot,
    call: &HookCall<'_>,
    tool: &str,
) -> Option<Option<String>> {
    match tool {
        "send_command_input" => {
            let input = first_raw_str(
                call.tool_input,
                &["Input", "input", "CommandLine", "command", "chars"],
            );
            Some((!input.is_none_or(str::is_empty)).then(|| continuation_reason(snapshot, tool)))
        }
        "manage_task" => match first_text(call.tool_input, &["Action", "action"]) {
            Some("list" | "status" | "kill") => Some(None),
            Some("send_input") => {
                let input = first_raw_str(call.tool_input, &["Input", "input"]);
                Some(
                    (!input.is_none_or(str::is_empty))
                        .then(|| continuation_reason(snapshot, "manage_task(send_input)")),
                )
            }
            _ => Some(Some(continuation_reason(snapshot, "manage_task"))),
        },
        "write_stdin" => {
            let input = first_raw_str(call.tool_input, &["chars", "input", "data"]);
            Some((!input.is_none_or(str::is_empty)).then(|| continuation_reason(snapshot, tool)))
        }
        _ => None,
    }
}

fn continuation_reason(snapshot: &ProtectionSnapshot, tool: &str) -> String {
    if let Some(reason) = snapshot.unreadable_reason() {
        return format!(
            "Smart Explorer Projektschutz (fail-closed): {reason} – laufende Host-Shell-Eingabe `{tool}` verweigert."
        );
    }
    format!(
        "Smart Explorer Projektschutz: `{tool}` sendet Eingaben an eine laufende Host-Shell ohne prüfbaren Projekt-/Verzeichniskontext und wird verweigert, solange geschützte Projekte auf diesem Gerät aktiv sind. Starte für freie Ordner einen neuen prüfbaren Einzelbefehl oder nutze Smart Explorer MCP-Tools bzw. eine Ghost-Sicht."
    )
}

fn decide_host_write(
    snapshot: &ProtectionSnapshot,
    call: &HookCall<'_>,
    tool: &str,
) -> Option<String> {
    if let Some(reason) = snapshot.unreadable_reason() {
        return Some(format!(
            "Smart Explorer Projektschutz (fail-closed): {reason} – Schreibzugriff durch `{tool}` blockiert."
        ));
    }
    let raw_paths = if tool == "apply_patch" {
        match patch_raw_paths(call.tool_input) {
            Ok(paths) => paths,
            Err(why) => {
                return Some(format!(
                    "Smart Explorer Projektschutz: `{tool}` ({why}) kann nicht geprüft werden – Schreibzugriff blockiert."
                ));
            }
        }
    } else {
        let paths = host_write_raw_paths(tool, call.tool_input);
        if paths.is_empty() {
            return Some(format!(
                "Smart Explorer Projektschutz: `{tool}` nennt keinen Zielpfad – Schreibzugriff blockiert."
            ));
        }
        paths
    };
    check_paths(
        snapshot,
        call,
        tool,
        &raw_paths,
        AccessReach::Entry,
        AccessKind::Write,
        ProjectProtection::SeOnly,
    )
}

fn is_host_shell_exec(tool: &str) -> bool {
    matches!(
        tool,
        "Bash"
            | "PowerShell"
            | "Monitor"
            | "shell"
            | "exec_command"
            | "local_shell"
            | "unified_exec"
            | "run_command"
    )
}

fn decide_host_shell(
    snapshot: &ProtectionSnapshot,
    call: &HookCall<'_>,
    tool: &str,
) -> Option<String> {
    if let Some(reason) = snapshot.unreadable_reason() {
        return Some(format!(
            "Smart Explorer Projektschutz (fail-closed): {reason} – Host-Shell `{tool}` blockiert."
        ));
    }
    let explicit_cwd = first_text(call.tool_input, &["Cwd", "cwd", "workdir"]);
    let cwds = resolved_shell_cwds(call, explicit_cwd);
    let dialect = if tool == "PowerShell" {
        ShellDialect::PowerShell
    } else {
        default_dialect()
    };
    let Some(owned) = extract_shell_input(call.tool_input) else {
        return Some(format!(
            "Smart Explorer Projektschutz: `{tool}` nennt keinen prüfbaren Befehl – blockiert."
        ));
    };
    let shell_input = match &owned {
        OwnedShellInput::Script(text) => ShellInput::Command { text, dialect },
        OwnedShellInput::Argv(args) => ShellInput::Argv {
            program: &args[0],
            args: &args[1..],
        },
    };
    let (refusal, _) = evaluate_shell(
        snapshot,
        shell_input,
        &cwds,
        &BTreeMap::new(),
        ProjectProtection::SeOnly,
        false,
        None,
    );
    refusal
}

fn decide_run_workflow(snapshot: &ProtectionSnapshot, call: &HookCall<'_>) -> Option<String> {
    if let Some(reason) = snapshot.unreadable_reason() {
        return Some(format!(
            "Smart Explorer Projektschutz (fail-closed): {reason} – `run_workflow` blockiert."
        ));
    }
    let cwds = resolved_shell_cwds(call, first_text(call.tool_input, &["Cwd", "cwd"]));
    if cwds.is_empty() {
        return Some(
            "Smart Explorer Projektschutz: `run_workflow` ohne prüfbares Arbeitsverzeichnis – blockiert."
                .into(),
        );
    }
    for dir in &cwds {
        if let Err(reason) = check_direct_access(
            snapshot,
            dir,
            AccessReach::Entry,
            ProjectProtection::SeOnly,
            AccessKind::Write,
        ) {
            return Some(reason);
        }
    }
    if let Some(script_path) = first_text(call.tool_input, &["ScriptPath", "script_path"]) {
        if let Some(reason) = check_paths_with_cwds(
            snapshot,
            &cwds,
            "run_workflow",
            &[script_path.to_string()],
            AccessReach::Entry,
            AccessKind::Write,
            ProjectProtection::SeOnly,
        ) {
            return Some(reason);
        }
    }
    if let Some(script) = first_text(call.tool_input, &["Script", "script"]) {
        let script_args = vec!["-c".to_string(), script.to_string()];
        let (refusal, _) = evaluate_shell(
            snapshot,
            ShellInput::Argv {
                program: "python3",
                args: &script_args,
            },
            &cwds,
            &BTreeMap::new(),
            ProjectProtection::SeOnly,
            false,
            None,
        );
        if refusal.is_some() {
            return refusal;
        }
    }
    None
}

fn decide_host_read(
    snapshot: &ProtectionSnapshot,
    call: &HookCall<'_>,
    tool: &str,
    targets: Result<(Vec<String>, AccessReach), String>,
) -> Option<String> {
    if let Some(reason) = snapshot.unreadable_reason() {
        return Some(format!(
            "Smart Explorer Projektschutz (fail-closed): {reason} – Lesezugriff durch `{tool}` blockiert (möglicher `strict`-Schutz)."
        ));
    }
    if !snapshot.blocks_host_reads() {
        return None;
    }
    let (raw_paths, reach) = match targets {
        Ok(pair) => pair,
        Err(reason) => return Some(reason),
    };
    if raw_paths.is_empty() {
        return Some(format!(
            "Smart Explorer Projektschutz (`strict`): `{tool}` nennt keinen Zielpfad – Lesezugriff blockiert."
        ));
    }
    check_paths(
        snapshot,
        call,
        tool,
        &raw_paths,
        reach,
        AccessKind::Read,
        ProjectProtection::Strict,
    )
}

fn check_paths(
    snapshot: &ProtectionSnapshot,
    call: &HookCall<'_>,
    tool: &str,
    raw_paths: &[String],
    reach: AccessReach,
    access: AccessKind,
    min_mode: ProjectProtection,
) -> Option<String> {
    let cwds = hook_paths::call_cwds(call);
    check_paths_with_cwds(snapshot, &cwds, tool, raw_paths, reach, access, min_mode)
}

fn check_paths_with_cwds(
    snapshot: &ProtectionSnapshot,
    cwds: &[PathBuf],
    tool: &str,
    raw_paths: &[String],
    reach: AccessReach,
    access: AccessKind,
    min_mode: ProjectProtection,
) -> Option<String> {
    for raw in raw_paths {
        let expanded = crate::project::path_id::expand_tilde(raw);
        let candidates: Vec<PathBuf> = if expanded.is_absolute() {
            vec![expanded]
        } else if cwds.is_empty() {
            return Some(format!(
                "Smart Explorer Projektschutz: `{tool}` nennt relativen Pfad `{raw}` ohne Arbeitsverzeichnis – blockiert."
            ));
        } else {
            cwds.iter().map(|cwd| cwd.join(&expanded)).collect()
        };
        for candidate in candidates {
            if let Err(reason) = check_direct_access(snapshot, &candidate, reach, min_mode, access)
            {
                return Some(reason);
            }
        }
    }
    None
}

fn resolved_shell_cwds(call: &HookCall<'_>, explicit_cwd: Option<&str>) -> Vec<PathBuf> {
    let base_cwds = hook_paths::call_cwds(call);
    match explicit_cwd {
        None => base_cwds,
        Some(raw) => {
            let expanded = crate::project::path_id::expand_tilde(raw);
            if expanded.is_absolute() {
                vec![expanded]
            } else {
                base_cwds.into_iter().map(|b| b.join(&expanded)).collect()
            }
        }
    }
}

enum OwnedShellInput {
    Script(String),
    Argv(Vec<String>),
}

fn extract_shell_input(input: &Value) -> Option<OwnedShellInput> {
    for key in ["CommandLine", "command", "cmd"] {
        match input.get(key) {
            Some(Value::String(s)) if !s.trim().is_empty() => {
                return Some(OwnedShellInput::Script(s.clone()));
            }
            Some(Value::Array(items)) if !items.is_empty() => {
                let args: Option<Vec<String>> = items
                    .iter()
                    .map(|v| v.as_str().map(str::to_owned))
                    .collect();
                if let Some(args) = args {
                    return Some(OwnedShellInput::Argv(args));
                }
            }
            _ => {}
        }
    }
    None
}

fn default_dialect() -> ShellDialect {
    if cfg!(windows) {
        ShellDialect::PowerShell
    } else {
        ShellDialect::Posix
    }
}

fn first_text<'v>(input: &'v Value, keys: &[&str]) -> Option<&'v str> {
    keys.iter()
        .find_map(|key| input.get(*key).and_then(Value::as_str))
        .filter(|s| !s.trim().is_empty())
}

fn first_raw_str<'v>(input: &'v Value, keys: &[&str]) -> Option<&'v str> {
    keys.iter()
        .find_map(|key| input.get(*key).and_then(Value::as_str))
}
