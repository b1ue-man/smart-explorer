//! `project.*`: Project Sync on Android (plan C7 „Android“, M10), the
//! engine's `project` API for the page „Projekte“ of the Sync tab. Short
//! actions answer at once; `start`, `submit`, `resolve` and the `status` of a
//! member (it takes over the hub's answer over Share) run as tasks of kind
//! `project` whose result is the engine's report; the reports keep the
//! engine's field names (snake_case). Every action that changes
//! a project emits `{"type":"projects"}` and `{"type":"jobs"}` (pattern
//! `sync_jobs::notify_jobs`); `list` and `status` emit nothing, because the
//! page reloads both on that event. `status` only reads: an interrupted
//! submit of the hub is reported, „Abgeben“ resumes it (Tor 2 R4-B-02).
//! `submit` and `resolve` hold the storage registration of the project's
//! setups and run as `Runner::Android` (Tor 2 R4-B-03, R4-N-05). `wait`
//! stays an agent step of the MCP tool (plan C7 „Ausnahmen“).
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use serde::Serialize;
use serde_json::{json, Value};

use super::args::{i64_arg, invalid, opt_str, str_arg, string_list};
use crate::mobile::{ApiError, Runtime};
use crate::project::{self, cleanup, members, Env, Keep, ProjectStore, StartWaits};
use crate::syncjobs::Runner;

/// Task kind of the long actions.
const TASK_KIND: &str = "project";

/// The project context: this device's (`Env::load`, the default project
/// list) or a given one (tests).
#[derive(Clone, Default)]
pub(super) struct Ctx {
    given: Option<Env>,
}

impl Ctx {
    #[cfg(test)]
    pub(super) fn given(env: Env) -> Self {
        Self { given: Some(env) }
    }

    fn env(&self) -> Result<Env, ApiError> {
        match &self.given {
            Some(env) => Ok(env.clone()),
            None => Env::load().map_err(failed),
        }
    }

    fn store(&self) -> ProjectStore {
        match &self.given {
            Some(env) => env.store.clone(),
            None => ProjectStore::open_default(),
        }
    }

    /// `submit` as `Runner::Android` (Tor 2 R4-N-05); this device's context
    /// waits as long as the CLI and the MCP tool (engine
    /// `submit::MEMBER_WAIT`), a given one the engine's long wait of the same
    /// length.
    fn submit(&self, name: &str, cancel: &AtomicBool) -> Result<project::SubmitReport, String> {
        match &self.given {
            None => project::submit_as(name, Runner::Android, cancel),
            Some(env) => {
                let env = env.clone().with_runner(Runner::Android);
                project::submit_in(&env, name, project::run_lock::LONG_WAIT, cancel)
            }
        }
    }
}

/// Handles a `project.*` method in this device's context; `None` = not one
/// of them.
pub(super) fn handle(rt: &Runtime, method: &str, args: &Value) -> Option<Result<Value, ApiError>> {
    handle_in(rt, &Ctx::default(), method, args)
}

/// [`handle`] in `ctx`.
pub(super) fn handle_in(
    rt: &Runtime,
    ctx: &Ctx,
    method: &str,
    args: &Value,
) -> Option<Result<Value, ApiError>> {
    Some(match method {
        "project.list" => list(ctx),
        "project.status" => status(rt, ctx, args),
        "project.create" => create(rt, ctx, args),
        "project.join" => join(rt, ctx, args),
        "project.add_member" => add_member(rt, ctx, args),
        "project.remove_member" => remove_member(rt, ctx, args),
        "project.leave" => leave(rt, ctx, args),
        "project.folders" => folders(rt, ctx, args),
        "project.rules" => rules(rt, ctx, args),
        "project.cache" => cache(rt, ctx, args),
        "project.cleanup" => change(rt, ctx, cleanup::cleanup),
        "project.start" => start(rt, ctx, args),
        "project.submit" => submit(rt, ctx, args),
        "project.resolve" => resolve(rt, ctx, args),
        _ => return None,
    })
}

/// Every project of this device (`ProjectSummary` list).
fn list(ctx: &Ctx) -> Result<Value, ApiError> {
    to_json(project::list_in(&ctx.store()).map_err(failed)?)
}

/// Hub: `{"status": …}` at once (local, plan N7-03 Nr. 2). Member:
/// `{"taskId": …}`, a task that reads the hub's answer over Share; its
/// result is the status. Both only read (`status_view_in`): a hub's
/// interrupted submit is `submit_interrupted`, resumed by `project.submit`,
/// a task with cancel and storage registration (Tor 2 R4-B-02).
fn status(rt: &Runtime, ctx: &Ctx, args: &Value) -> Result<Value, ApiError> {
    let name = str_arg(args, "project")?;
    let record = ctx.store().find(name).map_err(failed)?;
    let env = ctx.env()?;
    if record.is_hub() {
        let status = project::status_view_in(&env, &record.id).map_err(failed)?;
        return Ok(json!({ "status": to_json(status)? }));
    }
    let title = format!("Projekt „{}“: Status", record.name);
    let id = record.id;
    Ok(spawn(rt, title, false, move |_| {
        project::status_view_in(&env, &id)
    }))
}

fn create(rt: &Runtime, ctx: &Ctx, args: &Value) -> Result<Value, ApiError> {
    let name = str_arg(args, "name")?;
    let folder = str_arg(args, "folder")?;
    let work_folders = string_list(args, "workFolders")?;
    change(rt, ctx, move |env| {
        members::create(env, name, folder, work_folders)
    })
}

fn join(rt: &Runtime, ctx: &Ctx, args: &Value) -> Result<Value, ApiError> {
    let contact = str_arg(args, "contact")?;
    let hub_folder = str_arg(args, "hubFolder")?;
    let folder = str_arg(args, "folder")?;
    change(rt, ctx, move |env| {
        members::join(env, contact, hub_folder, folder)
    })
}

fn add_member(rt: &Runtime, ctx: &Ctx, args: &Value) -> Result<Value, ApiError> {
    let name = str_arg(args, "project")?;
    let contact = str_arg(args, "contact")?;
    let member_folder = opt_str(args, "memberFolder").filter(|folder| !folder.trim().is_empty());
    change(rt, ctx, move |env| {
        members::add_member(env, name, contact, member_folder)
    })
}

fn remove_member(rt: &Runtime, ctx: &Ctx, args: &Value) -> Result<Value, ApiError> {
    let name = str_arg(args, "project")?;
    let device = str_arg(args, "device")?;
    change(rt, ctx, move |env| {
        members::remove_member(env, name, device)
    })
}

fn leave(rt: &Runtime, ctx: &Ctx, args: &Value) -> Result<Value, ApiError> {
    let name = str_arg(args, "project")?;
    change(rt, ctx, move |env| members::leave(env, name))
}

fn folders(rt: &Runtime, ctx: &Ctx, args: &Value) -> Result<Value, ApiError> {
    let name = str_arg(args, "project")?;
    let folders = string_list(args, "folders")?;
    change(rt, ctx, move |env| {
        members::set_work_folders(env, name, folders)
    })
}

fn rules(rt: &Runtime, ctx: &Ctx, args: &Value) -> Result<Value, ApiError> {
    let name = str_arg(args, "project")?;
    let rules = string_list(args, "rules")?;
    change(rt, ctx, move |env| members::set_rules(env, name, rules))
}

fn cache(rt: &Runtime, ctx: &Ctx, args: &Value) -> Result<Value, ApiError> {
    let name = str_arg(args, "project")?;
    let minutes = u32::try_from(i64_arg(args, "minutes")?)
        .map_err(|_| invalid("Parameter „minutes“ liegt außerhalb des gültigen Bereichs."))?;
    change(rt, ctx, move |env| {
        members::set_cache_minutes(env, name, minutes)
    })
}

/// A work order with goal and reason (plan C4); the task's result is the
/// `StartReport`.
fn start(rt: &Runtime, ctx: &Ctx, args: &Value) -> Result<Value, ApiError> {
    let name = str_arg(args, "project")?.to_owned();
    let goal = str_arg(args, "goal")?.to_owned();
    let reason = str_arg(args, "reason")?.to_owned();
    project::validate_order_text("goal", &goal).map_err(invalid)?;
    project::validate_order_text("reason", &reason).map_err(invalid)?;
    let env = ctx.env()?;
    let title = format!("Projekt „{name}“: Auftrag starten");
    Ok(spawn(rt, title, true, move |cancel| {
        project::start_in(&env, &name, &goal, &reason, StartWaits::default(), cancel)
    }))
}

/// The submit (plan C5), also the resumption of an interrupted one; the
/// task's result is the `SubmitReport`. The storage registration of the
/// project's setups lives as long as the submit (Tor 2 R4-B-03).
fn submit(rt: &Runtime, ctx: &Ctx, args: &Value) -> Result<Value, ApiError> {
    let name = str_arg(args, "project")?.to_owned();
    let env = ctx.env()?;
    let title = format!("Projekt „{name}“: abgeben");
    let ctx = ctx.clone();
    Ok(spawn(rt, title, true, move |cancel| {
        let _storage = project::hold_storage(&env, &name, cancel)?;
        ctx.submit(&name, cancel)
    }))
}

/// One conflict (plan C5 „Lösen“): `path` relative to the project folder,
/// `keep` `this`/`other`/`both`, `device` (hub only) the other device's ID
/// or name; the task's result is the `ResolveReport`. The hub's run carries
/// `Runner::Android` (Tor 2 R4-N-05); the storage registration of the
/// project's setups lives as long as the resolution (Tor 2 R4-B-03).
fn resolve(rt: &Runtime, ctx: &Ctx, args: &Value) -> Result<Value, ApiError> {
    let name = str_arg(args, "project")?.to_owned();
    let path = str_arg(args, "path")?.to_owned();
    let keep = Keep::parse(str_arg(args, "keep")?).map_err(invalid)?;
    let device = opt_str(args, "device")
        .filter(|device| !device.trim().is_empty())
        .map(str::to_owned);
    let env = ctx.env()?.with_runner(Runner::Android);
    let title = format!("Projekt „{name}“: Konflikt lösen");
    Ok(spawn(rt, title, true, move |cancel| {
        let _storage = project::hold_storage(&env, &name, cancel)?;
        let wait = project::run_lock::LONG_WAIT;
        project::resolve_in(&env, &name, &path, keep, device.as_deref(), wait, cancel)
    }))
}

/// A short change in `ctx`'s context; `projects` and `jobs` follow, also
/// after a failure (a step before it may have changed the project).
fn change<T, F>(rt: &Runtime, ctx: &Ctx, action: F) -> Result<Value, ApiError>
where
    T: Serialize,
    F: FnOnce(&Env) -> Result<T, String>,
{
    let env = ctx.env()?;
    let outcome = action(&env);
    notify(rt);
    to_json(outcome.map_err(failed)?)
}

/// Starts `work` as a task of kind `project` and answers `{"taskId": …}`;
/// the task's result is the report. `work` gets the task's cancel flag (an
/// `Arc` for `project::hold_storage`). `changes`: `projects` and `jobs`
/// follow the end, also after a failure or a cancel.
fn spawn<T, F>(rt: &Runtime, title: String, changes: bool, work: F) -> Value
where
    T: Serialize,
    F: FnOnce(&Arc<AtomicBool>) -> Result<T, String> + Send + 'static,
{
    let events = rt.clone();
    let task = rt.spawn_task(TASK_KIND, title, move |ctx| {
        let cancel = ctx.cancel_flag();
        let outcome = work(&cancel);
        if changes {
            notify(&events);
        }
        to_json(outcome.map_err(failed)?)
    });
    json!({ "taskId": task })
}

/// `{"type":"projects"}`: the page reloads its list and an open status.
/// `{"type":"jobs"}`: the Sync tab, the real-time watcher and the service
/// reload the setups, which an action may have written, removed or run
/// (Tor 2 R4-B-05). Pooled project views (`project://`) close: devices,
/// rules and cache time are those of the record they opened with; the next
/// access reopens them.
fn notify(rt: &Runtime) {
    rt.drop_backends(&|key| crate::project::is_project_locator(key));
    rt.emit(json!({ "type": "projects" }));
    super::sync_jobs::notify_jobs(rt);
}

/// A failure of the engine: its German text.
fn failed(message: String) -> ApiError {
    ApiError::new("project_failed", message)
}

fn to_json<T: Serialize>(value: T) -> Result<Value, ApiError> {
    serde_json::to_value(value)
        .map_err(|error| ApiError::internal(format!("Projektbericht: {error}")))
}

#[cfg(test)]
#[path = "project_tests.rs"]
mod tests;
