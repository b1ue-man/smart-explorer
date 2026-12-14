//! `project`: Project Sync for agents (plan
//! docs/plaene/2026-12-08-project-sync C7, M6): the project list and status,
//! creating, joining and leaving projects, members, work folders, rules and
//! the read cache, the cleanup, and the work order (`start`, `submit`,
//! `resolve`, `wait`). Every answer is the engine's report as JSON.
//!
//! The guide for agents (B3-07) is the tool's description, repeated in the
//! plugin's skill; the server's `INSTRUCTIONS` stay as they are (2 048
//! bytes). The writes of the other se tools are checked by
//! `project_guard.rs`.
//!
//! While a mask list is active, the local folders and files an action
//! names pass the mask lock before the action runs, like the targets of
//! the write tools (review finding R3-N-05, `mask_layer_guard.rs`).
use super::args::Args;
use super::mask_layer::MaskLayer;
use super::mask_layer_guard::{guard_path, Reach};
use super::response;
use crate::masks::MaskSet;
use crate::project::{
    cleanup, list, members, resolve, start, status, submit, wait, Env, ProjectStore,
};
use project_tool_args::Action;
use rmcp::model::CallToolResult;
use serde::Serialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

#[path = "project_tool_args.rs"]
pub(super) mod project_tool_args;
#[cfg(test)]
#[path = "project_tool_tests.rs"]
mod tests;

pub(super) const DESCRIPTION: &str = "\
Project Sync & Projektschutz: `project://<Projekt>/<Pfad>`, list/stat/read vereinen Geräte; Schreiben lokal (bei geschützten Projekten mit `ghost-only`/`strict` nur über geöffnete Ghost-/Agentensicht und `view_merge`, kein direkter Schreibzugriff). \
Je Sitzung: Kopie `view_open`/`view_resume` (Shell relativ, keine Sandbox) oder Linux-Git \
`view_ghost` (neu ohne view_id, sonst fortsetzen). `view_status`, `view_merge` (resolutions), \
`view_close` trennt, `view_list`, `view_discard` verwirft. Kein Ersatz für start/submit. \
Aktionen (`action`): `list`, `status`, `create` (`name`, `folder`, `work_folders`), `join` \
(`hub`, `hub_folder`, `folder`), `add_member` (`contact`, `member_folder`), `remove_member` \
(`device`), `leave`, `folders` (`work_folders`), `rules` (`rules`), `cache` (`minutes`), \
`cleanup`, `start` (`goal`, `reason`), `submit`, `resolve` (`path`, `keep`, `device`), `wait` \
(`question`). `project` (Name/ID) außer bei list, create, join und cleanup. 1. Vor Änderungen im Projekt `start` mit Ziel (`goal`) und Grund \
(`reason`). 2. Während des Auftrags nur in den Arbeitsordnern schreiben; Schreiben anderswo im \
Projekt lehnen die se-Werkzeuge ab. 3. Am Ende `submit`. 4. Offene Konflikte mit `resolve` \
lösen: `keep` ist `this` (Fassung dieses Geräts), `other` (die des anderen Geräts) oder `both`. \
5. Brauchst du den Nutzer: `wait` mit der Frage (`question`), dann seine Antwort abwarten. \
6. Sicherheitsstopps (`blocked`) bestätigt nur der Nutzer im Fenster „Sync-Setups“; umgehe sie \
nie. `start`, `submit` und `resolve` können länger als 60 s dauern; nach einer Zeitüberschreitung \
des Aufrufs erst `status` lesen, nicht wiederholen. Eine Sitzung, die an einem laufenden Auftrag \
schreibt, endet erst nach `submit` oder \
`wait`. Schreiben ohne Auftrag in einen Arbeitsordner wird ausgeführt, trägt aber einen \
Unterbrechungshinweis: ohne Auftrag nur zum Lösen von Konflikten. Lesen ist immer frei; \
geschützte Projekte (`se project protect` / `protect-system`) sperren direkte Host- und lokale Shell-Änderungen außerhalb einer Ghost-Sicht.";

/// What `wait` tells the agent besides the question (C6: the stop hook
/// lets this session stop once).
const WAIT_NOTE: &str = "Stelle dem Nutzer diese Frage und warte auf seine Antwort; der nächste Stopp dieser Sitzung wird einmal durchgelassen.";

pub(super) fn properties() -> Value {
    project_tool_args::properties()
}

/// One call of `project`. `cancel` is set when the client cancels the
/// call; `start`, `submit` and `resolve` end their waits then (C4, C5).
pub(super) fn project(args: &Args<'_>, cancel: &AtomicBool) -> Result<CallToolResult, String> {
    let action = project_tool_args::parse(args)?;
    let store = ProjectStore::open_default();
    let snapshot = crate::project::load_snapshot();
    super::project_action_guard::check_project_tool_action(&store, &snapshot, &action)?;
    if names_local_places(&action) {
        // The active lists read now, as the session's layer reads them.
        let masks = MaskLayer::open().set()?;
        guard_places(&masks, &store, &action)?;
    }
    run(action, cancel).map(response::ok)
}

/// The actions that name a folder or file on this device, or may name one
/// (`hub_folder`, `member_folder` as a local path).
fn names_local_places(action: &Action) -> bool {
    matches!(
        action,
        Action::Create { .. }
            | Action::Join { .. }
            | Action::AddMember {
                member_folder: Some(_),
                ..
            }
            | Action::Folders { .. }
            | Action::Resolve { .. }
    )
}

/// The mask lock at the local places `action` names, while `masks` is
/// active: the project folder of `create` and `join` with everything below
/// it, the work folders below this device's project folder (`create`,
/// `folders`) with everything below them, and the file of `resolve`.
/// Folders inside the project folder are checked on their own because a
/// link there can lead to a guarded place. `hub_folder` and
/// `member_folder` name another device's folder; given as a local absolute
/// path the engine takes it as such (A-38, A-39), so it is checked too: the
/// member's folder as a tree the hub's setups write into, the hub's folder
/// as a tree this device reads (Tor 2 R32-N-04). As a Share locator they
/// stay with the rule of non-local targets. A project that is not found
/// fails here with the text the action would give.
fn guard_places(masks: &MaskSet, store: &ProjectStore, action: &Action) -> Result<(), String> {
    if masks.is_empty() {
        return Ok(());
    }
    match action {
        Action::Create {
            folder,
            work_folders,
            ..
        } => {
            let root = guard_root(masks, folder)?;
            guard_work_folders(masks, &root, work_folders)
        }
        Action::Join {
            hub_folder, folder, ..
        } => {
            guard_root(masks, folder)?;
            guard_other_device(masks, hub_folder, Reach::LookTree)
        }
        Action::AddMember {
            member_folder: Some(folder),
            ..
        } => guard_other_device(masks, folder, Reach::Tree),
        Action::Folders {
            project,
            work_folders,
        } => {
            let root = PathBuf::from(store.find(project)?.root);
            guard_work_folders(masks, &root, work_folders)
        }
        Action::Resolve { project, path, .. } => {
            let root = PathBuf::from(store.find(project)?.root);
            guard_below(masks, &root, path, Reach::Entry)
        }
        _ => Ok(()),
    }
}

/// The project folder as the engine takes it (trimmed), with everything
/// below it.
fn guard_root(masks: &MaskSet, folder: &str) -> Result<PathBuf, String> {
    let folder = folder.trim();
    guard_path(masks, folder, Path::new(folder), Reach::Tree)?;
    Ok(PathBuf::from(folder))
}

/// Another device's folder as `join` and `add_member` take it: only a local
/// absolute path is checked, the way the engine tells it from a Share
/// locator (`members_place.rs` `spot`: no `://`, absolute).
fn guard_other_device(masks: &MaskSet, place: &str, reach: Reach) -> Result<(), String> {
    let place = place.trim();
    let path = Path::new(place);
    if place.contains("://") || !path.is_absolute() {
        return Ok(());
    }
    guard_path(masks, place, path, reach)
}

fn guard_work_folders(masks: &MaskSet, root: &Path, folders: &[String]) -> Result<(), String> {
    folders
        .iter()
        .try_for_each(|folder| guard_below(masks, root, folder, Reach::Tree))
}

/// `relative` below `root` with `/` and `\` as separators, as the engine
/// reads project paths.
fn guard_below(masks: &MaskSet, root: &Path, relative: &str, reach: Reach) -> Result<(), String> {
    let path = relative
        .trim()
        .split(['/', '\\'])
        .filter(|part| !part.is_empty() && *part != ".")
        .fold(root.to_path_buf(), |path, part| path.join(part));
    guard_path(masks, &path.to_string_lossy(), &path, reach)
}

fn run(action: Action, cancel: &AtomicBool) -> Result<Value, String> {
    let env = Env::load;
    match action {
        Action::List => Ok(json!({ "projects": report(list()?)? })),
        Action::Status { project } => report(status(&project)?),
        Action::Create {
            name,
            folder,
            work_folders,
        } => report(members::create(&env()?, &name, &folder, work_folders)?),
        Action::Join {
            hub,
            hub_folder,
            folder,
        } => report(members::join(&env()?, &hub, &hub_folder, &folder)?),
        Action::AddMember {
            project,
            contact,
            member_folder,
        } => {
            let folder = member_folder.as_deref();
            report(members::add_member(&env()?, &project, &contact, folder)?)
        }
        Action::RemoveMember { project, device } => {
            report(members::remove_member(&env()?, &project, &device)?)
        }
        Action::Leave { project } => report(members::leave(&env()?, &project)?),
        Action::Folders {
            project,
            work_folders,
        } => report(members::set_work_folders(&env()?, &project, work_folders)?),
        Action::Rules { project, rules } => report(members::set_rules(&env()?, &project, rules)?),
        Action::Cache { project, minutes } => {
            report(members::set_cache_minutes(&env()?, &project, minutes)?)
        }
        Action::Cleanup => report(cleanup::cleanup(&env()?)?),
        Action::Start {
            project,
            goal,
            reason,
        } => report(start(&project, &goal, &reason, cancel)?),
        Action::Submit { project } => report(submit(&project, cancel)?),
        Action::Resolve {
            project,
            path,
            keep,
            device,
        } => report(resolve(&project, &path, keep, device.as_deref(), cancel)?),
        Action::Wait { project, question } => {
            let question = wait(&project, &question)?;
            Ok(json!({ "project": project, "question": question, "note": WAIT_NOTE }))
        }
    }
}

/// An engine report as the answer's JSON.
fn report(value: impl Serialize) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|error| format!("Bericht nicht lesbar: {error}"))
}
