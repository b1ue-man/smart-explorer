//! Background runs of `shell` and `exec` as MCP tasks (extension
//! `io.modelcontextprotocol/tasks`, SEP-2663; user 2026-11-30: the se shell
//! must run in the background like the host's own shell). Claude Code
//! (2.1.319 and later) moves a call answered with a task to the background
//! at once and tells the model its result when it ends
//! (code.claude.com/docs/en/mcp, „MCP tasks“, checked 2026-11-30).
//!
//! - `background: true`: the call answers with a task right away;
//! - otherwise the call waits `wait_seconds` (default 30) as before and
//!   answers with a task when the command is still running.
//!
//! The task is the call's job: `tasks/get` reports it running or returns the
//! answer the call would have given at the end (masked like every answer),
//! `tasks/cancel` cancels the job. A client without the extension (Codex, and
//! Claude Code while Anthropic's flag `tengu_glowing_lark` is off) gets the
//! job answer as before; with `background: true` at once. Claude Code then
//! learns the end through its `PostToolUse` hook (`call_mark.rs`).
use super::args::Args;
use super::jobs::{Job, JobRegistry};
use super::session::Session;
use super::wait::{wait_for, Waited};
use crate::masks::MaskSet;
use rmcp::model::{
    CallToolResponse, CallToolResult, CreateTaskResult, DetailedTask, GetTaskResult, Task,
    TaskPayload, TaskStatus,
};
use rmcp::service::RequestContext;
use rmcp::RoleServer;
use std::sync::Arc;

/// How often the client should ask for a running task.
const POLL_INTERVAL_MS: u64 = 2_000;

/// Whether the client of this call takes task answers.
pub(super) fn client_takes_tasks(context: &RequestContext<RoleServer>) -> bool {
    context
        .client_capabilities()
        .is_some_and(|capabilities| capabilities.supports_tasks())
}

/// The answer of a `shell` or `exec` call that started `job`.
pub(super) async fn started_job_response(
    session: &Session,
    job: &Arc<Job>,
    args: &Args<'_>,
    context: &RequestContext<RoleServer>,
) -> Result<CallToolResponse, String> {
    let response = respond(session, job, args, context).await;
    // Only an answer that leaves the job running keeps the call's hook mark
    // (`call_mark.rs`); a task's end reaches the host through the task.
    let reported = match &response {
        Ok(CallToolResponse::Complete(answer)) => !still_running(answer),
        _ => true,
    };
    if reported {
        super::call_mark::withdraw(job);
    }
    response
}

async fn respond(
    session: &Session,
    job: &Arc<Job>,
    args: &Args<'_>,
    context: &RequestContext<RoleServer>,
) -> Result<CallToolResponse, String> {
    let background = args.flag("background")?;
    if !client_takes_tasks(context) {
        let wait = if background {
            Some(0)
        } else {
            args.opt_u64("wait_seconds")?
        };
        return super::job_view::started_job_answer_after(job, args, wait, context)
            .await
            .map(CallToolResponse::Complete);
    }
    if !background {
        let wait = super::wait::wait_duration(args.opt_u64("wait_seconds")?);
        if wait_for(job, wait, context).await == Waited::ClientCancelled {
            job.cancel();
            return Ok(CallToolResponse::Complete(super::response::error(
                "the call was cancelled; its job was cancelled too",
            )));
        }
        if job.end().is_some() {
            return super::job_view::started_job_answer_after(job, args, Some(0), context)
                .await
                .map(CallToolResponse::Complete);
        }
    }
    Ok(CallToolResponse::Task(CreateTaskResult::new(task(
        &session_tag(session),
        job,
        TaskStatus::Working,
    ))))
}

/// Whether `answer` shows its job still running.
fn still_running(answer: &CallToolResult) -> bool {
    answer
        .structured_content
        .as_ref()
        .and_then(|value| value.get("status"))
        .and_then(serde_json::Value::as_str)
        == Some("running")
}

/// `tasks/get`: the job's state, or the call's final answer once it ended.
pub(super) fn get(session: &Session, task_id: &str) -> Result<GetTaskResult, String> {
    get_in(
        &session.jobs,
        &session_tag(session),
        &*session.masks.set()?,
        task_id,
    )
}

fn get_in(
    jobs: &JobRegistry,
    tag: &str,
    masks: &MaskSet,
    task_id: &str,
) -> Result<GetTaskResult, String> {
    let job = job_of(jobs, tag, task_id)?;
    if job.end().is_none() {
        let mut seed = task(tag, &job, TaskStatus::Working);
        seed.status_message = Some(job.shown_summary());
        return Ok(GetTaskResult::new(DetailedTask::new(
            seed,
            TaskPayload::Working,
        )));
    }
    // Masked once: the job answer is masked by its job, the layer only takes
    // its private mark off (or masks an unmarked answer).
    let answer = super::mask_layer::finish(masks, super::job_view::final_answer(&job)?);
    Ok(GetTaskResult::new(DetailedTask::new(
        task(tag, &job, TaskStatus::Completed),
        TaskPayload::Completed {
            result: result_object(answer)?,
        },
    )))
}

/// `tasks/cancel`: cancels the job of the task.
pub(super) fn cancel(session: &Session, task_id: &str) -> Result<(), String> {
    let job = job_of(&session.jobs, &session_tag(session), task_id)?;
    if job.end().is_none() {
        job.cancel();
    }
    Ok(())
}

/// The task id of `job`: the session folder's name (unique per server
/// process and start) and the job id, so a later server never answers for
/// an earlier one's task.
fn task_id(tag: &str, job: &Job) -> String {
    format!("{tag}.{}", job.id)
}

fn session_tag(session: &Session) -> String {
    session
        .directory
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
        .chars()
        .filter(|c| c.is_ascii_graphic() && *c != '.')
        .take(64)
        .collect()
}

fn job_of(jobs: &JobRegistry, tag: &str, task_id: &str) -> Result<Arc<Job>, String> {
    task_id
        .strip_prefix(&format!("{tag}."))
        .and_then(|job_id| jobs.get(job_id))
        .ok_or_else(|| format!("unknown task `{task_id}`"))
}

fn task(tag: &str, job: &Job, status: TaskStatus) -> Task {
    let created = timestamp(job.started_ms());
    let now = timestamp(super::jobs::now_ms());
    let mut task = Task::new(task_id(tag, job), status, created, now);
    // The job stays in the session until the server ends.
    task.ttl_ms = None;
    task.poll_interval_ms = Some(POLL_INTERVAL_MS);
    task
}

fn timestamp(ms: i64) -> String {
    chrono::DateTime::<chrono::Utc>::from_timestamp_millis(ms)
        .unwrap_or_default()
        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

fn result_object(answer: CallToolResult) -> Result<rmcp::model::JsonObject, String> {
    match serde_json::to_value(answer).map_err(|error| error.to_string())? {
        serde_json::Value::Object(object) => Ok(object),
        _ => Err("tool answer is no JSON object".into()),
    }
}

#[cfg(test)]
#[path = "task_view_tests.rs"]
mod tests;
