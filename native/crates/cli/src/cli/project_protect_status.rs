//! Read-only diagnostics for `se project protect-status` (plan
//! `docs/plaene/2026-12-14-projektordner-schutz/plan.md`, M5):
//! reports `local_mode`, `system_mode`, `effective_mode`, `binding_conflict`,
//! `hook_program` trust, and per-host hook coverage (`claude` plugin vs
//! `skill_shell_hook` vs `90-smart-explorer.json`, `codex` user vs
//! `requirements.toml`, `agy` `hooks.json` incl. `enabled: false` and honest
//! note on isolated session homes) without mutating any host config.
#[path = "project_protect_hook_check.rs"]
mod hook_check;

use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{json, Value};

use crate::cli::hook::{hook_install, hook_install_agy, hook_managed};
use crate::cli::plugin;
use crate::project::{
    binding_fingerprint, fold_case, lexical_key, load_snapshot_with, load_system_protection,
    system_protected_path, verify_hook_program_trust, LocalProtection, ProjectProtection,
    ProjectStore, ProtectedProjectEntry, ProtectionSnapshot, SystemProtection,
};

#[derive(Clone, Debug)]
pub(in crate::cli) struct StatusPaths {
    pub executable: PathBuf,
    pub claude_hooks_json: PathBuf,
    pub claude_managed_dropin: PathBuf,
    pub codex_config_toml: Option<PathBuf>,
    pub codex_managed_requirements: PathBuf,
    pub agy_hooks_json: Option<PathBuf>,
    pub system_path: PathBuf,
}

impl StatusPaths {
    pub(in crate::cli) fn live(agy_path_override: Option<PathBuf>) -> Self {
        let executable = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("se"));
        let agy_hooks_json =
            agy_path_override.or_else(|| hook_install_agy::default_hooks_path().ok());
        Self {
            executable,
            claude_hooks_json: plugin::claude_hooks_path(),
            claude_managed_dropin: hook_managed::claude_dropin(),
            codex_config_toml: plugin::codex_config_path(),
            codex_managed_requirements: hook_managed::codex_requirements(),
            agy_hooks_json,
            system_path: system_protected_path().unwrap_or_default(),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub(in crate::cli) struct ProjectProtectEntryView {
    pub root: String,
    pub canonical_root: String,
    pub name: String,
    pub local_mode: String,
    pub system_mode: String,
    pub effective_mode: String,
    pub project_id: Option<String>,
    pub system_project_id: Option<String>,
    pub owner_account: Option<String>,
    pub system_owner_account: Option<String>,
    pub binding_conflict: Option<String>,
    pub binding_fingerprint: String,
}

#[derive(Clone, Debug, Serialize)]
pub(in crate::cli) struct HookProgramReport {
    pub path: PathBuf,
    pub exists: bool,
    pub trusted: bool,
    pub reason: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(in crate::cli) struct ProtectStatusReport {
    pub status: String,
    pub ready_for_enforcement: bool,
    pub system_state: String,
    pub system_path: PathBuf,
    pub system_error: Option<String>,
    pub local_state: String,
    pub local_error: Option<String>,
    pub hook_program: HookProgramReport,
    pub projects: Vec<ProjectProtectEntryView>,
    pub hosts: Value,
    pub gaps: Vec<String>,
}

pub(in crate::cli) fn build_status_report(
    store: &ProjectStore,
    system_override: Option<SystemProtection>,
    paths: &StatusPaths,
) -> ProtectStatusReport {
    let system = system_override.unwrap_or_else(load_system_protection);
    build_status_from_snapshot(&load_snapshot_with(store, system), paths)
}

pub(in crate::cli) fn build_status_from_snapshot(
    snapshot: &ProtectionSnapshot,
    paths: &StatusPaths,
) -> ProtectStatusReport {
    let (system_state, system_error, sys_entries) = match &snapshot.system {
        SystemProtection::Absent => ("absent".into(), None, Vec::new()),
        SystemProtection::Active(entries) => ("active".into(), None, entries.clone()),
        SystemProtection::Unreadable(r) => ("unreadable".into(), Some(r.clone()), Vec::new()),
    };
    let (local_state, local_error) = match &snapshot.local {
        LocalProtection::Empty => ("empty".into(), None),
        LocalProtection::Active(_) => ("active".into(), None),
        LocalProtection::Broken(r) => ("broken".into(), Some(r.clone())),
    };
    let projects = collect_project_views(snapshot, &sys_entries);
    let hook_program = inspect_hook_program(&paths.executable);
    let claude = inspect_claude(
        &paths.claude_hooks_json,
        &paths.claude_managed_dropin,
        &hook_program.path,
    );
    let codex = inspect_codex(
        paths.codex_config_toml.as_deref(),
        &paths.codex_managed_requirements,
        &hook_program.path,
    );
    let agy = inspect_agy(paths.agy_hooks_json.as_deref(), &hook_program.path);

    let mut gaps = Vec::new();
    if let Some(reason) = &system_error {
        gaps.push(format!("System-Schutzliste unlesbar: {reason}"));
    }
    if let Some(reason) = &local_error {
        gaps.push(format!("Lokale Projektliste beschädigt: {reason}"));
    }
    if !hook_program.trusted {
        let why = hook_program
            .reason
            .as_deref()
            .unwrap_or("nicht vertrauenswürdig");
        gaps.push(format!(
            "Hook-Programm {} ist nicht einsatzbereit: {why}",
            hook_program.path.display()
        ));
    }
    for entry in &projects {
        if let Some(conflict) = &entry.binding_conflict {
            gaps.push(format!("Bindungskonflikt für `{}`: {conflict}", entry.root));
        }
    }
    if projects.iter().any(|p| p.effective_mode != "off") {
        if claude["profile_hook"]["state"] != "current"
            && claude["managed_hook"]["has_pre_tool_use"] != true
        {
            gaps.push(
                "Claude Code: weder Profil-Plugin-Hook noch verwalteter SE-PreToolUse-Hook aktiv."
                    .into(),
            );
        }
        if claude["skill_shell_hook"]["profile_pre_skill_shell_hook"] != true
            && claude["skill_shell_hook"]["managed_disable_skill_shell_execution"] != true
        {
            gaps.push(
                "Claude Code: weder SE-PreSkillShellCommand-Hook noch disableSkillShellExecution aktiv."
                    .into(),
            );
        }
        if codex["profile_hook"]["state"] != "current"
            && codex["managed_hook"]["state"] != "current"
        {
            gaps.push("Codex: weder vertrauter Benutzer-Hook noch verwalteter requirements.toml-Hook aktiv.".into());
        }
        if agy["profile_hook"]["state"] != "current" {
            let st = agy["profile_hook"]["state"].as_str().unwrap_or("absent");
            gaps.push(format!(
                "Antigravity (AGY): Profil-Hook nicht aktiv (`{st}`) – für isolierte Sitzungs-Homes `se plugin install agy --path <PFAD>` verwenden."
            ));
        }
    }

    let broken = system_error.is_some() || local_error.is_some();
    let status = if broken {
        "broken"
    } else if gaps.is_empty() {
        "ok"
    } else {
        "incomplete"
    }
    .into();

    ProtectStatusReport {
        status,
        ready_for_enforcement: !broken && gaps.is_empty(),
        system_state,
        system_path: paths.system_path.clone(),
        system_error,
        local_state,
        local_error,
        hook_program,
        projects,
        hosts: json!({"claude": claude, "codex": codex, "agy": agy}),
        gaps,
    }
}

fn collect_project_views(
    snapshot: &ProtectionSnapshot,
    sys_entries: &[ProtectedProjectEntry],
) -> Vec<ProjectProtectEntryView> {
    let fold = fold_case();
    let mut out = Vec::new();
    let mut seen_keys = Vec::new();
    for area in &snapshot.areas {
        let key = lexical_key(&area.root, fold);
        if let Some(k) = &key {
            seen_keys.push(k.clone());
        }
        let sys_match = sys_entries
            .iter()
            .find(|e| key.is_some() && lexical_key(&e.root, fold) == key);
        out.push(ProjectProtectEntryView {
            root: area.root.clone(),
            canonical_root: area.canonical_root.clone(),
            name: area.name.clone(),
            local_mode: area.local_mode.label().into(),
            system_mode: area.system_mode.label().into(),
            effective_mode: area.mode.label().into(),
            project_id: area.project_id.clone(),
            system_project_id: area.system_project_id.clone(),
            owner_account: area.owner_account.clone(),
            system_owner_account: area.system_owner_account.clone(),
            binding_conflict: area.binding_conflict.clone(),
            binding_fingerprint: binding_fingerprint(sys_match),
        });
    }
    if let LocalProtection::Active(records) = &snapshot.local {
        for rec in records {
            if rec.protection != ProjectProtection::Off {
                continue;
            }
            if lexical_key(&rec.root, fold)
                .as_ref()
                .is_some_and(|k| seen_keys.contains(k))
            {
                continue;
            }
            out.push(ProjectProtectEntryView {
                root: rec.root.clone(),
                canonical_root: rec.root.clone(),
                name: rec.name.clone(),
                local_mode: "off".into(),
                system_mode: "off".into(),
                effective_mode: "off".into(),
                project_id: Some(rec.id.clone()),
                system_project_id: None,
                owner_account: None,
                system_owner_account: None,
                binding_conflict: None,
                binding_fingerprint: binding_fingerprint(None),
            });
        }
    }
    out.sort_by(|a, b| a.root.to_lowercase().cmp(&b.root.to_lowercase()));
    out
}

fn inspect_hook_program(executable: &Path) -> HookProgramReport {
    let path = hook_install::hook_program(executable);
    let exists = std::fs::metadata(&path).is_ok_and(|m| m.is_file());
    match verify_hook_program_trust(&path) {
        Ok(()) => HookProgramReport {
            path,
            exists: true,
            trusted: true,
            reason: None,
        },
        Err(reason) => HookProgramReport {
            path,
            exists,
            trusted: false,
            reason: Some(reason),
        },
    }
}

fn has_se_claude_group(
    groups: &[Value],
    hook_program: &Path,
    expected_command: Option<&str>,
) -> bool {
    groups.iter().any(|group| {
        if group.get("matcher").and_then(Value::as_str) != Some("*") {
            return false;
        }
        group
            .get("hooks")
            .and_then(Value::as_array)
            .is_some_and(|handlers| {
                handlers.iter().any(|h| {
                    if h.get("type").and_then(Value::as_str) != Some("command") {
                        return false;
                    }
                    let Some(cmd) = h.get("command").and_then(Value::as_str) else {
                        return false;
                    };
                    let shell = match h.get("shell") {
                        None => None,
                        Some(Value::String(s)) => Some(s.as_str()),
                        Some(_) => return false,
                    };
                    hook_check::is_se_claude_handler(cmd, shell, hook_program, expected_command)
                })
            })
    })
}

fn inspect_claude(hooks_json: &Path, managed_dropin: &Path, hook_program: &Path) -> Value {
    let expected = hook_install::claude_hooks(hook_program, cfg!(windows));
    let expected_cmd = hook_install::claude_handler(hook_program, cfg!(windows))
        .get("command")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let (profile_state, has_skill_shell) = match std::fs::read(hooks_json) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => ("absent", false),
        Err(_) => ("unreadable", false),
        Ok(bytes) => match serde_json::from_slice::<Value>(&bytes) {
            Ok(doc) => {
                let hooks = doc.get("hooks");
                let has_skill = hooks
                    .and_then(|h| h.get("PreSkillShellCommand"))
                    .and_then(Value::as_array)
                    .is_some_and(|a| has_se_claude_group(a, hook_program, expected_cmd.as_deref()));
                let state = if hooks == Some(&expected) {
                    "current"
                } else if hooks
                    .and_then(|h| h.get("PreToolUse"))
                    .and_then(Value::as_array)
                    .is_some_and(|a| has_se_claude_group(a, hook_program, expected_cmd.as_deref()))
                {
                    "outdated"
                } else {
                    "absent"
                };
                (state, has_skill)
            }
            Err(_) => ("conflict", false),
        },
    };
    let (managed_state, managed_pre, managed_skill_off) = match std::fs::read(managed_dropin) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => ("absent", false, false),
        Err(_) => ("unreadable", false, false),
        Ok(bytes) => match serde_json::from_slice::<Value>(&bytes) {
            Ok(doc) => {
                let pre = doc
                    .get("hooks")
                    .and_then(|h| h.get("PreToolUse"))
                    .and_then(Value::as_array)
                    .is_some_and(|a| has_se_claude_group(a, hook_program, expected_cmd.as_deref()));
                let skill_off = doc.get("disableSkillShellExecution") == Some(&Value::Bool(true));
                (if pre { "present" } else { "incomplete" }, pre, skill_off)
            }
            Err(_) => ("conflict", false, false),
        },
    };
    json!({
        "profile_hook": {"state": profile_state, "path": hooks_json},
        "skill_shell_hook": {
            "profile_pre_skill_shell_hook": has_skill_shell,
            "managed_disable_skill_shell_execution": managed_skill_off,
        },
        "managed_hook": {
            "state": managed_state,
            "has_pre_tool_use": managed_pre,
            "path": managed_dropin,
        },
    })
}

fn inspect_codex(config_toml: Option<&Path>, managed_req: &Path, hook_program: &Path) -> Value {
    let profile = match config_toml {
        Some(path) => plugin::codex_hook_status_at(path, hook_program),
        None => json!({"present": false, "state": "absent", "error": "CODEX_HOME/HOME fehlt"}),
    };
    let managed_state = match std::fs::read_to_string(managed_req) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => "absent",
        Err(_) => "unreadable",
        Ok(text) => match text.parse::<toml_edit::DocumentMut>() {
            Ok(doc) => {
                let wanted = hook_install::codex_group_fingerprint(&hook_install::codex_group(
                    hook_program,
                    hook_install::CodexEvent::PreToolUse,
                ));
                let groups = doc
                    .get("hooks")
                    .and_then(|h| h.get("PreToolUse"))
                    .and_then(toml_edit::Item::as_array_of_tables);
                match groups.and_then(|g| g.iter().find(|t| hook_install::is_se_codex_group(t))) {
                    Some(g) if hook_install::codex_group_fingerprint(g) == wanted => "current",
                    Some(_) => "outdated",
                    None => "absent",
                }
            }
            Err(_) => "conflict",
        },
    };
    json!({"profile_hook": profile, "managed_hook": {"state": managed_state, "path": managed_req}})
}

fn inspect_agy(hooks_json: Option<&Path>, hook_program: &Path) -> Value {
    let profile = match hooks_json {
        Some(path) => hook_install_agy::status_at(path, hook_program),
        None => {
            json!({"host": "agy", "state": "absent", "installed": false, "error": "HOME/USERPROFILE fehlt"})
        }
    };
    json!({
        "profile_hook": profile,
        "managed_hook": {
            "supported": false,
            "note": "Antigravity (AGY) hat kein globales System-Drop-in; maßgeblich ist hooks.json im jeweiligen Sitzungs-HOME."
        },
        "isolated_home_note": "Isolierte AGY-Sitzungen mit eigenem $HOME/.gemini/config/hooks.json müssen über `se plugin install agy --path <PFAD>` oder `se plugin config agy-hooks` eingebunden werden."
    })
}

pub(in crate::cli) fn status_lines(report: &ProtectStatusReport) -> Vec<String> {
    let mut lines = vec![
        format!("Projektschutz-Status: {}", report.status),
        format!(
            "System-Schutzliste ({}): {}",
            report.system_path.display(),
            report.system_state
        ),
        format!("Lokale Projektliste: {}", report.local_state),
        format!(
            "Hook-Programm: {} ({})",
            report.hook_program.path.display(),
            if report.hook_program.trusted {
                "vertrauenswürdig"
            } else {
                report
                    .hook_program
                    .reason
                    .as_deref()
                    .unwrap_or("nicht vertrauenswürdig")
            }
        ),
    ];
    if let Some(err) = &report.system_error {
        lines.push(format!("Systemfehler: {err}"));
    }
    if let Some(err) = &report.local_error {
        lines.push(format!("Lokalfehler: {err}"));
    }
    if report.projects.is_empty() {
        lines.push("Geschützte Projekte: keine".into());
    } else {
        for p in &report.projects {
            let mut line = format!(
                "Projekt {}: lokal={}, system={}, effektiv={} ({})",
                p.name, p.local_mode, p.system_mode, p.effective_mode, p.root
            );
            if let Some(c) = &p.binding_conflict {
                line.push_str(&format!(" [BINDUNGSKONFLIKT: {c}]"));
            }
            lines.push(line);
        }
    }
    lines.push(format!(
        "Claude Code: Profil={}, Skill-Shell-Hook={}, Managed={}",
        report.hosts["claude"]["profile_hook"]["state"]
            .as_str()
            .unwrap_or("?"),
        report.hosts["claude"]["skill_shell_hook"]["profile_pre_skill_shell_hook"]
            .as_bool()
            .unwrap_or(false),
        report.hosts["claude"]["managed_hook"]["state"]
            .as_str()
            .unwrap_or("?"),
    ));
    lines.push(format!(
        "Codex: Profil={}, Managed={}",
        report.hosts["codex"]["profile_hook"]["state"]
            .as_str()
            .unwrap_or("?"),
        report.hosts["codex"]["managed_hook"]["state"]
            .as_str()
            .unwrap_or("?"),
    ));
    lines.push(format!(
        "Antigravity (AGY): Profil={}",
        report.hosts["agy"]["profile_hook"]["state"]
            .as_str()
            .unwrap_or("?"),
    ));
    for gap in &report.gaps {
        lines.push(format!("Lücke: {gap}"));
    }
    lines
}
