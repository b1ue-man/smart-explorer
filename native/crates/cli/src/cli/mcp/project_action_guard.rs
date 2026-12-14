//! Unified typed action guard for BOTH MCP `project` (`project_tool.rs`) AND
//! MCP `se` CLI (`cli_tool.rs`, plan `docs/plaene/2026-12-14-projektordner-schutz/plan.md`,
//! §2.5(4), R2-E).
//!
//! Ensures complete parity between MCP `project` and `se project ...`, plus
//! local/`project://` target checks for mutating `se` file/shell subcommands.
use super::project_tool::project_tool_args::Action;
use crate::project::{
    check_control_plane, check_direct_access, control_planes, is_project_locator, parse_locator,
    se_admin_refusal, AccessReach, ProjectProtection, ProjectStore, ProtectionSnapshot,
};
use std::path::{Path, PathBuf};

/// Unified classification of project actions from both MCP `project` and
/// `se project ...` CLI arguments.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum GuardedAction {
    ReadOnly,
    SyncFlow,
    AdminDenied(String),
    Create {
        folder: String,
        work_folders: Vec<String>,
    },
    Join {
        hub_folder: String,
        folder: String,
    },
    Leave {
        project: String,
    },
    AddMember {
        project: String,
        member_folder: Option<String>,
    },
    MutateProtected {
        project: String,
        extra_paths: Vec<String>,
    },
    Resolve {
        project: String,
        path: String,
    },
}

/// Checks a parsed MCP `project` tool [`Action`].
pub(super) fn check_project_tool_action(
    store: &ProjectStore,
    snapshot: &ProtectionSnapshot,
    action: &Action,
) -> Result<(), String> {
    let guarded = match action {
        Action::List => GuardedAction::ReadOnly,
        Action::Status { .. }
        | Action::Start { .. }
        | Action::Submit { .. }
        | Action::Wait { .. }
        | Action::Cache { .. }
        | Action::Cleanup => GuardedAction::SyncFlow,
        Action::Create {
            folder,
            work_folders,
            ..
        } => GuardedAction::Create {
            folder: folder.clone(),
            work_folders: work_folders.clone(),
        },
        Action::Join {
            hub_folder, folder, ..
        } => GuardedAction::Join {
            hub_folder: hub_folder.clone(),
            folder: folder.clone(),
        },
        Action::Leave { project } => GuardedAction::Leave {
            project: project.clone(),
        },
        Action::AddMember {
            project,
            member_folder,
            ..
        } => GuardedAction::AddMember {
            project: project.clone(),
            member_folder: member_folder.clone(),
        },
        Action::RemoveMember { project, .. } => GuardedAction::MutateProtected {
            project: project.clone(),
            extra_paths: Vec::new(),
        },
        Action::Folders {
            project,
            work_folders,
        } => GuardedAction::MutateProtected {
            project: project.clone(),
            extra_paths: work_folders.clone(),
        },
        Action::Rules { project, .. } => GuardedAction::MutateProtected {
            project: project.clone(),
            extra_paths: Vec::new(),
        },
        Action::Resolve { project, path, .. } => GuardedAction::Resolve {
            project: project.clone(),
            path: path.clone(),
        },
    };
    check_guarded(store, snapshot, guarded)
}

/// Checks an MCP `se <arguments>` invocation (with optional `stdin`).
pub(super) fn check_se_cli_args(
    store: &ProjectStore,
    snapshot: &ProtectionSnapshot,
    arguments: &[String],
    stdin: Option<&str>,
) -> Result<(), String> {
    let mut words = Vec::with_capacity(arguments.len() + 1);
    words.push("se".to_string());
    words.extend(arguments.iter().cloned());
    if let Some(reason) = se_admin_refusal(&words, snapshot.is_enforcing(), true) {
        return Err(reason);
    }
    if arguments.iter().any(|a| a == "--help" || a == "-h") {
        return Ok(());
    }
    let pos: Vec<&str> = positional_words(arguments);
    let Some(&sub) = pos.first() else {
        return Ok(());
    };
    if sub.eq_ignore_ascii_case("project") {
        let guarded = parse_cli_project_action(arguments, &pos[1..])?;
        check_guarded(store, snapshot, guarded)?;
        check_stdin_if_enforcing(snapshot, stdin)?;
        return Ok(());
    }
    if matches!(sub, "shell" | "exec") {
        if snapshot.unreadable_reason().is_some()
            || snapshot.max_effective_level() >= ProjectProtection::GhostOnly
        {
            return Err(format!(
                "Smart Explorer Projektschutz: `se {sub}` über das `se`-Tool ist bei aktivem Projektschutz verweigert – nutze das dedizierte MCP-Tool `{sub}`."
            ));
        }
        check_stdin_if_enforcing(snapshot, stdin)?;
        return Ok(());
    }
    if matches!(
        sub,
        "cp" | "mv" | "rm" | "mkdir" | "put" | "write" | "edit" | "replace" | "apply-patch"
    ) {
        if let Some(reason) = snapshot.unreadable_reason() {
            return Err(format!(
                "Smart Explorer Projektschutz (fail-closed): {reason} – `se {sub}` verweigert."
            ));
        }
        if snapshot.is_enforcing() {
            let reach = if matches!(sub, "rm" | "mv" | "replace") {
                AccessReach::Tree
            } else {
                AccessReach::Entry
            };
            for arg in &pos[1..] {
                check_cli_target(store, snapshot, arg, reach)?;
            }
            check_stdin_if_enforcing(snapshot, stdin)?;
        }
    }
    Ok(())
}

fn check_guarded(
    store: &ProjectStore,
    snapshot: &ProtectionSnapshot,
    action: GuardedAction,
) -> Result<(), String> {
    match action {
        GuardedAction::ReadOnly | GuardedAction::SyncFlow => Ok(()),
        GuardedAction::AdminDenied(reason) => Err(reason),
        GuardedAction::Create {
            folder,
            work_folders,
        } => {
            if let Some(reason) = snapshot.unreadable_reason() {
                return Err(format!(
                    "Smart Explorer Projektschutz (fail-closed): {reason} – `project create` verweigert."
                ));
            }
            if !snapshot.is_enforcing() {
                return Ok(());
            }
            let root = abs_local(&folder)?;
            check_direct_access(
                snapshot,
                &root,
                AccessReach::Tree,
                ProjectProtection::SeOnly,
                true,
            )?;
            for wf in &work_folders {
                let p = join_relative(&root, wf);
                check_direct_access(
                    snapshot,
                    &p,
                    AccessReach::Tree,
                    ProjectProtection::SeOnly,
                    true,
                )?;
            }
            Ok(())
        }
        GuardedAction::Join { hub_folder, folder } => {
            if let Some(reason) = snapshot.unreadable_reason() {
                return Err(format!(
                    "Smart Explorer Projektschutz (fail-closed): {reason} – `project join` verweigert."
                ));
            }
            if !snapshot.is_enforcing() {
                return Ok(());
            }
            let root = abs_local(&folder)?;
            check_direct_access(
                snapshot,
                &root,
                AccessReach::Tree,
                ProjectProtection::SeOnly,
                true,
            )?;
            if is_local_absolute(&hub_folder) {
                check_control_plane(Path::new(hub_folder.trim()), AccessReach::Tree)?;
            }
            Ok(())
        }
        GuardedAction::Leave { project } => {
            if let Some(reason) = snapshot.unreadable_reason() {
                return Err(format!(
                    "Smart Explorer Projektschutz (fail-closed): {reason} – `project leave` verweigert."
                ));
            }
            let record = store.find(&project)?;
            let effective = snapshot.effective_mode_for_root(Path::new(&record.root));
            if record.protection.is_active() || effective.is_active() {
                return Err(format!(
                    "Smart Explorer Projektschutz: Das geschützte Projekt `{}` ({}) darf nicht über Agenten-MCP verlassen oder aufgelöst werden.",
                    record.name,
                    effective.max(record.protection).label()
                ));
            }
            Ok(())
        }
        GuardedAction::AddMember {
            project,
            member_folder,
        } => {
            if let Some(reason) = snapshot.unreadable_reason() {
                return Err(format!(
                    "Smart Explorer Projektschutz (fail-closed): {reason} – `project add-member` verweigert."
                ));
            }
            if !snapshot.is_enforcing() {
                return Ok(());
            }
            if let Some(folder) = member_folder.as_deref() {
                if is_local_absolute(folder) {
                    check_direct_access(
                        snapshot,
                        Path::new(folder.trim()),
                        AccessReach::Tree,
                        ProjectProtection::SeOnly,
                        true,
                    )?;
                }
            }
            let _ = store.find(&project);
            Ok(())
        }
        GuardedAction::MutateProtected {
            project,
            extra_paths,
        } => {
            if let Some(reason) = snapshot.unreadable_reason() {
                return Err(format!(
                    "Smart Explorer Projektschutz (fail-closed): {reason} – Projektänderung verweigert."
                ));
            }
            let record = store.find(&project)?;
            let root = PathBuf::from(&record.root);
            if snapshot.is_enforcing() {
                for rel in &extra_paths {
                    check_control_plane(&join_relative(&root, rel), AccessReach::Tree)?;
                }
            }
            let effective = snapshot
                .effective_mode_for_root(&root)
                .max(record.protection);
            if effective.requires_view() {
                return Err(format!(
                    "Smart Explorer Projektschutz: Arbeitsordner, Sync-Regeln und Mitglieder des geschützten Projekts `{}` (`{}`) dürfen nicht über Agenten-MCP geändert werden.",
                    record.name,
                    effective.label()
                ));
            }
            Ok(())
        }
        GuardedAction::Resolve { project, path } => {
            if snapshot.is_enforcing() {
                if let Ok(record) = store.find(&project) {
                    check_control_plane(
                        &join_relative(Path::new(&record.root), &path),
                        AccessReach::Entry,
                    )?;
                }
            }
            Ok(())
        }
    }
}

fn parse_cli_project_action(raw_args: &[String], pos: &[&str]) -> Result<GuardedAction, String> {
    let Some(&verb) = pos.first() else {
        return Ok(GuardedAction::ReadOnly);
    };
    match verb {
        "list" | "protect-status" => Ok(GuardedAction::ReadOnly),
        "protect-system" => match pos.get(1).copied() {
            Some("list") => Ok(GuardedAction::ReadOnly),
            _ => Ok(GuardedAction::AdminDenied(
                "Smart Explorer Projektschutz: `se project protect-system` darf nur direkt vom Nutzer im Terminal geändert werden."
                    .into(),
            )),
        },
        "protect" => Ok(GuardedAction::AdminDenied(
            "Smart Explorer Projektschutz: `se project protect` darf nur direkt vom Nutzer im Terminal geändert werden."
                .into(),
        )),
        "view-run" => Ok(GuardedAction::AdminDenied(
            "Use project view_ghost, then shell in the bound MCP session".into(),
        )),
        "status" | "start" | "submit" | "wait" | "cache" | "cleanup" => {
            Ok(GuardedAction::SyncFlow)
        }
        "create" => {
            if raw_args
                .iter()
                .any(|a| a == "--protect" || a.starts_with("--protect="))
            {
                return Ok(GuardedAction::AdminDenied(
                    "Smart Explorer Projektschutz: `--protect` bei `se project create` darf nicht über Agenten-MCP gesetzt werden."
                        .into(),
                ));
            }
            let folder = pos.get(2).copied().unwrap_or_default().to_string();
            let work_folders = flag_values(raw_args, "--work");
            Ok(GuardedAction::Create {
                folder,
                work_folders,
            })
        }
        "join" => Ok(GuardedAction::Join {
            hub_folder: pos.get(2).copied().unwrap_or_default().to_string(),
            folder: pos.get(3).copied().unwrap_or_default().to_string(),
        }),
        "leave" => Ok(GuardedAction::Leave {
            project: pos.get(1).copied().unwrap_or_default().to_string(),
        }),
        "add-member" => Ok(GuardedAction::AddMember {
            project: pos.get(1).copied().unwrap_or_default().to_string(),
            member_folder: flag_values(raw_args, "--folder").into_iter().next(),
        }),
        "remove-member" => Ok(GuardedAction::MutateProtected {
            project: pos.get(1).copied().unwrap_or_default().to_string(),
            extra_paths: Vec::new(),
        }),
        "folders" => Ok(GuardedAction::MutateProtected {
            project: pos.get(1).copied().unwrap_or_default().to_string(),
            extra_paths: pos.iter().skip(2).map(|s| (*s).to_string()).collect(),
        }),
        "rules" => Ok(GuardedAction::MutateProtected {
            project: pos.get(1).copied().unwrap_or_default().to_string(),
            extra_paths: Vec::new(),
        }),
        "resolve" => Ok(GuardedAction::Resolve {
            project: pos.get(1).copied().unwrap_or_default().to_string(),
            path: pos.get(2).copied().unwrap_or_default().to_string(),
        }),
        other => Err(format!(
            "Smart Explorer Projektschutz: unbekannter `se project`-Unterbefehl `{other}`."
        )),
    }
}

fn check_cli_target(
    store: &ProjectStore,
    snapshot: &ProtectionSnapshot,
    raw: &str,
    reach: AccessReach,
) -> Result<(), String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    if is_project_locator(trimmed) {
        let loc = parse_locator(trimmed)?;
        let record = store.find(&loc.project)?;
        let path = join_relative(Path::new(&record.root), &loc.path);
        return check_direct_access(snapshot, &path, reach, ProjectProtection::GhostOnly, true);
    }
    if trimmed.starts_with('@') || trimmed.contains("://") {
        return Ok(());
    }
    let path = abs_local(trimmed)?;
    check_direct_access(snapshot, &path, reach, ProjectProtection::GhostOnly, true)
}

fn check_stdin_if_enforcing(
    snapshot: &ProtectionSnapshot,
    stdin: Option<&str>,
) -> Result<(), String> {
    let Some(text) = stdin.filter(|s| !s.is_empty()) else {
        return Ok(());
    };
    if !snapshot.is_enforcing() {
        return Ok(());
    }
    if let Some(hit) = crate::masks::refers_to_any_path(text, &control_planes()) {
        return Err(format!(
            "Smart Explorer Projektschutz: `stdin` verweist auf geschützte Steuerdatei `{}`.",
            hit.display()
        ));
    }
    Ok(())
}

fn abs_local(raw: &str) -> Result<PathBuf, String> {
    let expanded = crate::project::path_id::expand_tilde(raw.trim());
    if expanded.is_absolute() {
        Ok(expanded)
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(expanded))
            .map_err(|e| format!("Aktueller Ordner nicht lesbar: {e}"))
    }
}

fn is_local_absolute(place: &str) -> bool {
    let trimmed = place.trim();
    !trimmed.contains("://") && Path::new(trimmed).is_absolute()
}

fn join_relative(root: &Path, relative: &str) -> PathBuf {
    relative
        .trim()
        .split(['/', '\\'])
        .filter(|part| !part.is_empty() && *part != ".")
        .fold(root.to_path_buf(), |path, part| path.join(part))
}

fn positional_words(args: &[String]) -> Vec<&str> {
    let mut out = Vec::new();
    let mut skip_next = false;
    for arg in args {
        if skip_next {
            skip_next = false;
            continue;
        }
        if matches!(
            arg.as_str(),
            "--work" | "--folder" | "--goal" | "--reason" | "--keep" | "--device" | "--protect"
        ) {
            skip_next = true;
            continue;
        }
        if arg.starts_with('-') {
            continue;
        }
        out.push(arg.as_str());
    }
    out
}

fn flag_values(args: &[String], flag: &str) -> Vec<String> {
    let prefix = format!("{flag}=");
    let mut values = Vec::new();
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if arg == flag {
            if let Some(v) = iter.next() {
                values.push(v.clone());
            }
        } else if let Some(rest) = arg.strip_prefix(&prefix) {
            values.push(rest.to_string());
        }
    }
    values
}
