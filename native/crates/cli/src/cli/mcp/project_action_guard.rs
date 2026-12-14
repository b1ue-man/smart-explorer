//! Unified typed action guard for BOTH MCP `project` (`project_tool.rs`) AND
//! MCP `se` CLI (`cli_tool.rs`, plan `docs/plaene/2026-12-14-projektordner-schutz/plan.md`,
//! §2.5(4), R2-E, Tor 2 T2-01 & T2-09).
//!
//! CLI parsing & subcommand routing lives in `project_action_cli.rs`.
#[path = "project_action_cli.rs"]
mod cli;

use super::project_tool::project_tool_args::Action;
use crate::project::{
    check_control_plane, check_direct_access, AccessKind, AccessReach, ProjectProtection,
    ProjectStore, ProtectionSnapshot,
};
pub(super) use cli::check_se_cli_args;
#[cfg(test)]
pub(super) use cli::check_se_cli_args_with;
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

pub(super) fn check_guarded(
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
                AccessKind::Write,
            )?;
            for wf in &work_folders {
                let p = join_relative(&root, wf);
                check_direct_access(
                    snapshot,
                    &p,
                    AccessReach::Tree,
                    ProjectProtection::SeOnly,
                    AccessKind::Write,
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
                AccessKind::Write,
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
                        AccessKind::Write,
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

pub(super) fn abs_local(raw: &str) -> Result<PathBuf, String> {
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

pub(super) fn join_relative(root: &Path, relative: &str) -> PathBuf {
    let trimmed = relative.trim();
    let fold = crate::project::fold_case();
    let parts: Vec<&str> = if fold {
        trimmed.split(['/', '\\']).collect()
    } else {
        trimmed.split('/').collect()
    };
    parts
        .into_iter()
        .filter(|part| !part.is_empty() && *part != ".")
        .fold(root.to_path_buf(), |path, part| path.join(part))
}
