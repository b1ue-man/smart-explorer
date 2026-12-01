//! The end of a background `shell` or `exec` job for a host without MCP tasks
//! (D22; user 2026-11-30: the se shell must run in the background like the
//! host's own shell). Claude Code declares the tasks extension only where
//! Anthropic's flag `tengu_glowing_lark` is on; without it a call that leaves
//! its job running answers with the job id, and nothing would tell the model
//! that the job ended.
//!
//! Claude Code sends the id of every tool call in `_meta["claudecode/toolUseId"]`
//! and hands the same id to a `PostToolUse` hook as `tool_use_id`. For such a
//! call the job holds an exclusive lock on `calls/<id>.lock` in the session
//! directory until it ends and then writes `calls/<id>.end`. The plugin's
//! `PostToolUse` hook (`asyncRewake`, `hook_install::claude_hooks`) waits on
//! that lock without polling and wakes the model with the end (exit 2), like
//! the end of a Bash background run. The mark is withdrawn when the call's own
//! answer, a task, `job_status` or `job_cancel` already reported the job.
//!
//! The end file names only the job id, its kind, its status and its exit code,
//! never command text or output, so the notice needs no masking.
use super::jobs::{Job, JobEnd};
use rmcp::service::RequestContext;
use rmcp::RoleServer;
use serde_json::{json, Value};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// `_meta` key of the tool call id in Claude Code's `tools/call`.
const TOOL_USE_KEY: &str = "claudecode/toolUseId";
const CALLS: &str = "calls";

/// The lock a running job holds for the hook of its call.
pub(super) struct CallMark {
    /// Held while the job runs; released at its end. The mark itself stays,
    /// so an answer that carried the end can still withdraw its files.
    lock: Option<File>,
    lock_path: PathBuf,
    end_path: PathBuf,
}

/// Whether `id` can name a mark file: Claude Code ids are `toolu_…`.
pub(in crate::cli) fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// The tool call id Claude Code sent with this call.
pub(super) fn tool_use_id(context: &RequestContext<RoleServer>) -> Option<String> {
    let meta: &rmcp::model::JsonObject = &context.meta.0 .0;
    meta.get(TOOL_USE_KEY)
        .and_then(Value::as_str)
        .filter(|id| valid_id(id))
        .map(str::to_owned)
}

/// Marks the call `id` that started `job`: the job holds the lock until it
/// ends. A mark that cannot be made only costs the hook's notice.
pub(super) fn attach(session_dir: &Path, id: &str, job: &Job) {
    let Ok(mark) = open(session_dir, id, job) else {
        return;
    };
    if let Ok(mut slot) = job.mark.lock() {
        *slot = Some(mark);
    }
    // A job that ended before the mark existed still reports its end.
    if job.end().is_some() {
        job_ended(job);
    }
}

fn open(session_dir: &Path, id: &str, job: &Job) -> Result<CallMark, String> {
    let calls = session_dir.join(CALLS);
    crate::support_dirs::ensure_private_dir(&calls).map_err(|e| e.to_string())?;
    let lock_path = calls.join(format!("{id}.lock"));
    let mut lock = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&lock_path)
        .map_err(|e| e.to_string())?;
    lock.try_lock().map_err(|e| e.to_string())?;
    // The job's identity, for the notice when the server ends without an end.
    lock.write_all(
        json!({"job_id": job.id, "kind": job.kind.label()})
            .to_string()
            .as_bytes(),
    )
    .map_err(|e| e.to_string())?;
    Ok(CallMark {
        lock: Some(lock),
        lock_path,
        end_path: calls.join(format!("{id}.end")),
    })
}

/// Called once the job ended (`Job::finish`, or `attach` for a job that ended
/// first): writes the end and releases the lock, which wakes the waiting
/// hook. Only the first call writes.
pub(super) fn job_ended(job: &Job) {
    let Some(end) = job.end() else {
        return;
    };
    let Ok(mut slot) = job.mark.lock() else {
        return;
    };
    let Some(mark) = slot.as_mut() else {
        return;
    };
    let Some(lock) = mark.lock.take() else {
        return;
    };
    let record = end_record(job, &end);
    let staged = mark.end_path.with_extension("end.part");
    let written = std::fs::write(&staged, record.to_string())
        .and_then(|()| std::fs::rename(&staged, &mark.end_path));
    if written.is_err() {
        let _ = std::fs::remove_file(&staged);
    }
    drop(lock);
}

/// The call's end was already reported to the model: no hook notice. This
/// holds also when the job ended while its call still waited (the end file
/// then already exists): the hook starts only after the answer.
pub(super) fn withdraw(job: &Job) {
    let Some(mark) = job.mark.lock().ok().and_then(|mut slot| slot.take()) else {
        return;
    };
    // Removed before the lock is released: a hook that wakes finds no mark
    // and stays silent.
    let _ = std::fs::remove_file(&mark.end_path);
    let _ = std::fs::remove_file(&mark.lock_path);
    drop(mark.lock);
}

fn end_record(job: &Job, end: &JobEnd) -> Value {
    let mut record = json!({
        "job_id": job.id,
        "kind": job.kind.label(),
        "status": end.status.label(),
    });
    for key in ["exit_code", "signal"] {
        if let Some(value) = end.result.get(key).filter(|value| !value.is_null()) {
            record[key] = value.clone();
        }
    }
    record
}

/// Hook side: waits until the job of call `id` ends and returns the notice
/// for the model; `None` when no se session marked this call or its end was
/// already reported.
pub(in crate::cli) fn wait_for_end(id: &str) -> Option<String> {
    wait_in(&super::session::sessions_dir(), id)
}

/// [`wait_for_end`] over the session directories in `sessions`.
fn wait_in(sessions: &Path, id: &str) -> Option<String> {
    if !valid_id(id) {
        return None;
    }
    let lock_path = std::fs::read_dir(sessions)
        .ok()?
        .flatten()
        .map(|entry| entry.path().join(CALLS).join(format!("{id}.lock")))
        .find(|path| path.is_file())?;
    let mut lock = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&lock_path)
        .ok()?;
    lock.lock().ok()?;
    // Read through the locked handle only: Windows refuses reads of a range
    // that another handle locked.
    let mut text = Vec::new();
    let identity: Value = lock
        .read_to_end(&mut text)
        .ok()
        .and_then(|_| serde_json::from_slice(&text).ok())
        .unwrap_or(Value::Null);
    let end_path = lock_path.with_extension("end");
    let ended = std::fs::read(&end_path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
    let withdrawn = !lock_path.exists();
    drop(lock);
    let _ = std::fs::remove_file(&end_path);
    let _ = std::fs::remove_file(&lock_path);
    match ended {
        Some(end) => Some(notice(&end)),
        None if withdrawn => None,
        None => identity["job_id"].as_str().map(|job| {
            format!(
                "Smart Explorer: the se MCP server that ran background job {job} ended before the job; its result is lost."
            )
        }),
    }
}

/// The text the model reads when the job ended.
pub(in crate::cli) fn notice(end: &Value) -> String {
    let job = end["job_id"].as_str().unwrap_or("?");
    let kind = end["kind"].as_str().unwrap_or("job");
    let status = end["status"].as_str().unwrap_or("ended");
    let code = match (&end["exit_code"], &end["signal"]) {
        (Value::Number(code), _) => format!(", exit code {code}"),
        (_, Value::String(signal)) => format!(", signal {signal}"),
        (_, Value::Number(signal)) => format!(", signal {signal}"),
        _ => String::new(),
    };
    format!(
        "Smart Explorer: background {kind} job {job} ended: {status}{code}. Read its output with job_status (job_id \"{job}\")."
    )
}

#[cfg(test)]
#[path = "call_mark_tests.rs"]
mod tests;
