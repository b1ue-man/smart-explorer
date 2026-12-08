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
use super::args::Args;
use super::response;
use crate::project::{cleanup, list, members, resolve, start, status, submit, wait, Env};
use project_tool_args::Action;
use rmcp::model::CallToolResult;
use serde::Serialize;
use serde_json::{json, Value};
use std::sync::atomic::AtomicBool;

#[path = "project_tool_args.rs"]
mod project_tool_args;
#[cfg(test)]
#[path = "project_tool_tests.rs"]
mod tests;

pub(super) const DESCRIPTION: &str = "\
Project Sync: ein Projekt ist ein Ordner auf mehreren Geräten. `project://<Projekt>/<Pfad>` zeigt \
die Dateien aller Geräte zusammen (auch als `root`); `list`, `stat` und `read` zeigen in einem \
Projektordner ebenso die Dateien aller Geräte. Geschrieben wird nur im Ordner dieses Geräts. \
Aktionen (`action`): `list`, `status`, `create` (`name`, `folder`, `work_folders`), `join` \
(`hub`, `hub_folder`, `folder`), `add_member` (`contact`, `member_folder`), `remove_member` \
(`device`), `leave`, `folders` (`work_folders`), `rules` (`rules`), `cache` (`minutes`), \
`cleanup`, `start` (`goal`, `reason`), `submit`, `resolve` (`path`, `keep`, `device`), `wait` \
(`question`). Außer `list`, `create`, `join` und `cleanup` braucht jede Aktion `project` (Name \
oder ID). Anleitung: 1. Vor Änderungen im Projekt `start` mit Ziel (`goal`) und Grund \
(`reason`). 2. Während des Auftrags nur in den Arbeitsordnern schreiben; Schreiben anderswo im \
Projekt lehnen die se-Werkzeuge ab. 3. Am Ende `submit`. 4. Offene Konflikte mit `resolve` \
lösen: `keep` ist `this` (Fassung dieses Geräts), `other` (die des anderen Geräts) oder `both`. \
5. Brauchst du den Nutzer: `wait` mit der Frage (`question`), dann seine Antwort abwarten. \
6. Sicherheitsstopps (`blocked`) bestätigt nur der Nutzer im Fenster „Sync-Setups“; umgehe sie \
nie. Eine Sitzung, die an einem laufenden Auftrag schreibt, endet erst nach `submit` oder \
`wait`. Schreiben ohne Auftrag in einen Arbeitsordner wird ausgeführt, trägt aber einen \
Unterbrechungshinweis: ohne Auftrag nur zum Lösen von Konflikten. Lesen ist immer frei; \
Shell-Befehle (`shell`, `exec`) prüft Project Sync nicht.";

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
    run(action, cancel).map(response::ok)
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
