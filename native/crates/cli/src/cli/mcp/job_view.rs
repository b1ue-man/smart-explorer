//! What a job-starting call or `job_status` returns: state, progress and one
//! page of every output stream within the answer budget, plus the offsets to
//! continue. Also the `job_input` and `job_cancel` tools.
//!
//! Output pages come from the masked streams (`jobs.rs`); the job's own
//! fields (summary, result, error) are masked here with the active mask
//! lists, so the answer leaves masked exactly once (`response::masked`).
use super::args::Args;
use super::jobs::{Job, JobStatus};
use super::response;
use super::session::Session;
use super::spool::text_page;
use super::wait::{wait_for, Waited};
use rmcp::model::CallToolResult;
use rmcp::service::RequestContext;
use rmcp::RoleServer;
use serde_json::{json, Value};
use std::sync::Arc;

#[derive(Clone, Copy)]
pub(super) struct Options {
    pub(super) wait: Option<u64>,
    pub(super) background: bool,
    budget: usize,
}

impl Options {
    pub(super) fn parse(args: &Args<'_>, task: bool) -> Result<Self, String> {
        let wait = args.opt_u64("wait_seconds")?;
        if std::time::Instant::now()
            .checked_add(super::wait::wait_duration(wait))
            .is_none()
        {
            return Err("wait_seconds exceeds the supported deadline".into());
        }
        Ok(Self {
            wait,
            background: task && args.flag("background")?,
            budget: response::page_budget(args.opt_u64("max_bytes")?),
        })
    }
}

/// Answer of a call that started `job` and waited for it. A call cancelled by
/// the client cancels the job it started: the client never learned its id.
pub(super) async fn started_job_answer(
    job: &Arc<Job>,
    options: Options,
    context: &RequestContext<RoleServer>,
) -> Result<CallToolResult, String> {
    started_job_answer_after(job, options, options.wait, context).await
}

/// [`started_job_answer`] with the wait in seconds given (`None`: the
/// default wait).
pub(super) async fn started_job_answer_after(
    job: &Arc<Job>,
    options: Options,
    wait_seconds: Option<u64>,
    context: &RequestContext<RoleServer>,
) -> Result<CallToolResult, String> {
    let wait = super::wait::wait_duration(wait_seconds);
    let budget = options.budget;
    if wait_for(job, wait, context).await == Waited::ClientCancelled {
        job.cancel();
        return Ok(response::error(
            "the call was cancelled; its job was cancelled too",
        ));
    }
    answer_of(job, budget)
}

/// The answer a call that started `job` gives at its end (the result of a
/// background task, `task_view.rs`).
pub(super) fn final_answer(job: &Job) -> Result<CallToolResult, String> {
    answer_of(job, response::page_budget(None))
}

fn answer_of(job: &Job, budget: usize) -> Result<CallToolResult, String> {
    let value = job_value(job, &Offsets::default(), budget)?;
    // A job that already failed is the failure of this call (a command that
    // ran and exited non-zero completed; that is not a failure).
    Ok(match job.end() {
        Some(end) if end.status == JobStatus::Failed => {
            let message = end
                .error
                .unwrap_or_else(|| format!("job {} failed", job.id));
            response::masked_error_with(mask_text(job, &message)?, value)
        }
        _ => response::masked(value),
    })
}

/// `text` masked with the lists active now (unchanged without lists).
fn mask_text(job: &Job, text: &str) -> Result<String, String> {
    Ok(match job.masks() {
        Some(layer) => super::mask_layer::mask_text(&*layer.set()?, text),
        None => text.to_string(),
    })
}

/// `job_status`: one job with output pages, or every job of the session.
pub(super) async fn status_tool(
    session: &Session,
    args: &Args<'_>,
    context: &RequestContext<RoleServer>,
) -> Result<CallToolResult, String> {
    let Some(id) = args
        .opt_string("job_id")?
        .filter(|id| !id.trim().is_empty())
    else {
        let jobs = session
            .jobs
            .list()
            .iter()
            .map(|job| job.summary_value())
            .collect::<Vec<_>>();
        return Ok(response::ok(json!({ "jobs": jobs })));
    };
    let job = find(session, &id)?;
    let options = Options::parse(args, false)?;
    let wait = std::time::Duration::from_secs(options.wait.unwrap_or(0));
    if !wait.is_zero() && wait_for(&job, wait, context).await == Waited::ClientCancelled {
        return Ok(response::error(
            "the call was cancelled; the job keeps running",
        ));
    }
    let offsets = Offsets {
        stdout: args.opt_u64("stdout_offset")?.unwrap_or(0),
        stderr: args.opt_u64("stderr_offset")?.unwrap_or(0),
        hits: args.opt_u64("hits_offset")?.unwrap_or(0),
        changes: args.opt_u64("changes_offset")?,
        previews: args.opt_u64("previews_offset")?,
        renames: args.opt_u64("renames_offset")?,
    };
    let budget = options.budget;
    let value = job_value(&job, &offsets, budget)?;
    // The model read the end itself: the hook of the starting call stays
    // silent (`call_mark.rs`).
    if value["status"] != "running" {
        super::call_mark::withdraw(&job);
    }
    Ok(response::masked(value))
}

pub(super) fn input_tool(session: &Session, args: &Args<'_>) -> Result<CallToolResult, String> {
    let job = find(session, &args.string("job_id")?)?;
    let control = job
        .control()
        .ok_or_else(|| format!("job {} is not ready for input yet", job.id))?;
    if job.end().is_some() {
        return Err(format!("job {} has already ended", job.id));
    }
    let data = args.opt_string("data")?.unwrap_or_default();
    let eof = args.flag("eof")?;
    super::shell_protect::check_job_input(
        &crate::project::load_snapshot(),
        job.scope(),
        session.targets.view.generation_u64(),
        &data,
        eof,
    )?;
    if !data.is_empty() {
        control.stdin(data.as_bytes())?;
    }
    if eof {
        control.eof()?;
    }
    Ok(response::ok(json!({
        "job_id": job.id,
        "written_bytes": data.len(),
        "eof": eof,
    })))
}

pub(super) async fn cancel_tool(
    session: &Session,
    args: &Args<'_>,
    context: &RequestContext<RoleServer>,
) -> Result<CallToolResult, String> {
    let job = find(session, &args.string("job_id")?)?;
    let options = Options::parse(args, false)?;
    super::call_mark::withdraw(&job);
    if job.end().is_none() {
        job.cancel();
        // Give the worker its stop path (an SSH TERM grace ends a remote
        // process within seconds; local work stops at the next block).
        let wait = super::wait::wait_duration(options.wait);
        let _ = wait_for(&job, wait, context).await;
    }
    Ok(response::ok(job.summary_value()))
}

fn find(session: &Session, id: &str) -> Result<Arc<Job>, String> {
    session.jobs.get(id).ok_or_else(|| {
        format!("unknown job `{id}`; call job_status without job_id to list this session's jobs")
    })
}

#[derive(Default)]
pub(super) struct Offsets {
    pub(super) stdout: u64,
    pub(super) stderr: u64,
    pub(super) hits: u64,
    changes: Option<u64>,
    previews: Option<u64>,
    renames: Option<u64>,
}

impl Offsets {
    fn of(&self, stream: &str) -> u64 {
        match stream {
            "stdout" => self.stdout,
            "stderr" => self.stderr,
            "changes" => self.changes.unwrap_or(self.hits),
            "previews" => self.previews.unwrap_or(self.hits),
            "renames" => self.renames.unwrap_or(self.hits),
            _ => self.hits,
        }
    }
}

/// State, progress and output pages of `job`; every string is masked (the
/// job's fields here, the pages in their streams).
pub(super) fn job_value(job: &Job, offsets: &Offsets, budget: usize) -> Result<Value, String> {
    // Output a masker held back for a possible value is shown once its
    // stream has been silent (a prompt that waits for input).
    job.release_idle()?;
    let mut value = job.summary_value();
    if let Some(layer) = job.masks() {
        super::mask_layer::mask_value(&*layer.set()?, &mut value);
    }
    let ended = job.end().is_some();
    let names = job.stream_names().collect::<Vec<_>>();
    let share = budget / names.len().max(1);
    let object = value
        .as_object_mut()
        .ok_or_else(|| "job summary is not an object".to_string())?;
    for name in names {
        let Some(spool) = job.stream(name) else {
            continue;
        };
        let offset = offsets.of(name).min(spool.len());
        let bytes = spool
            .read(offset, share)
            .map_err(|error| format!("cannot read job output: {error}"))?;
        let at_end = ended && offset + bytes.len() as u64 >= spool.len();
        let page = if name == "hits" {
            let continuation = offset != 0
                && spool
                    .read(offset - 1, 1)
                    .map_err(|e| e.to_string())?
                    .as_slice()
                    != b"\n";
            hits_page(&bytes, offset, continuation, at_end || bytes.len() >= share)
        } else if name == "matches" {
            lines_page(&bytes, offset, at_end, bytes.len() >= share)
        } else {
            let page = text_page(&bytes, offset, at_end);
            json!({
                "text": page.text,
                "offset": offset,
                "next_offset": page.next_offset,
                "complete": ended && page.next_offset >= spool.len(),
                "lossy": page.lossy,
            })
        };
        object.insert(name.to_string(), page);
    }
    if !ended {
        let next = format!(
            "call job_status with job_id \"{}\" (and wait_seconds) to follow it, job_cancel to stop it",
            job.id
        );
        object.insert("next".into(), json!(mask_text(job, &next)?));
    }
    Ok(value)
}

/// Search hits are JSON lines; a page ends at the last complete line.
fn hits_page(bytes: &[u8], offset: u64, continuation: bool, full: bool) -> Value {
    // A JSON record can exceed even the client's maximum page size. Expose
    // lossless UTF-8 fragments up to its newline, never parse a suffix as a hit.
    if !bytes.is_empty() && (continuation || (full && !bytes.contains(&b'\n'))) {
        let newline = bytes.iter().position(|&b| b == b'\n');
        let part = &bytes[..newline.unwrap_or(bytes.len())];
        let page = text_page(part, offset, newline.is_some());
        return json!({
            "items": [], "offset": offset,
            "fragment": page.text, "fragment_start": !continuation,
            "fragment_end": newline.is_some(),
            "next_offset": page.next_offset + u64::from(newline.is_some()),
        });
    }
    let complete = bytes
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(0, |index| index + 1);
    let hits = bytes[..complete]
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.is_empty())
        .filter_map(|line| serde_json::from_slice::<Value>(line).ok())
        .collect::<Vec<_>>();
    json!({
        "items": hits,
        "offset": offset,
        "next_offset": offset + complete as u64,
    })
}

/// Text lines of `grep` (`rel:line:text`); a page ends at the last complete
/// line, so a line never spans two pages.
/// `window_full`: the page read as much as its budget allows.
fn lines_page(bytes: &[u8], offset: u64, at_end: bool, window_full: bool) -> Value {
    let complete = match bytes.iter().rposition(|byte| *byte == b'\n') {
        Some(index) => index + 1,
        // One line larger than the whole page: shown in parts.
        None if at_end || window_full => bytes.len(),
        None => 0,
    };
    let whole_lines = bytes[..complete].ends_with(b"\n");
    let page = text_page(&bytes[..complete], offset, at_end || whole_lines);
    json!({
        "text": page.text,
        "offset": offset,
        "next_offset": page.next_offset,
        "complete": at_end && complete == bytes.len(),
        "lossy": page.lossy,
    })
}

#[cfg(test)]
mod tests {
    use super::{hits_page, job_value, lines_page, Offsets};
    use crate::cli::mcp::jobs::{JobEnd, JobKind, JobRegistry, JobStatus};
    use serde_json::json;

    #[test]
    fn mcp_task_job_pages_split_the_budget_and_report_offsets() {
        let dir = tempfile::tempdir().unwrap();
        let registry = JobRegistry::new(dir.path());
        let job = registry
            .create(JobKind::Exec, "exec".into(), &["stdout", "stderr"])
            .unwrap();
        job.append("stdout", &[b'a'; 3_000]).unwrap();
        job.append("stderr", b"warn").unwrap();
        let running = job_value(&job, &Offsets::default(), 2_048).unwrap();
        assert_eq!(running["status"], "running");
        assert_eq!(running["stdout"]["next_offset"], 1_024);
        assert_eq!(running["stdout"]["complete"], false);
        assert!(running["next"].as_str().unwrap().contains("j1"));
        job.finish(JobEnd {
            status: JobStatus::Completed,
            result: json!({"exit_code": 0}),
            error: None,
        });
        let offsets = Offsets {
            stdout: 1_024,
            ..Offsets::default()
        };
        let ended = job_value(&job, &offsets, 8_192).unwrap();
        assert_eq!(ended["stdout"]["next_offset"], 3_000);
        assert_eq!(ended["stdout"]["complete"], true);
        assert_eq!(ended["stderr"]["text"], "warn");
        assert_eq!(ended["exit_code"], 0);
    }

    #[test]
    fn mcp_task_hit_pages_end_at_complete_lines() {
        let bytes = b"{\"path\":\"a\"}\n{\"path\":\"b\"}\n{\"pa";
        let page = hits_page(bytes, 10, false, false);
        assert_eq!(page["items"].as_array().unwrap().len(), 2);
        assert_eq!(page["next_offset"], 10 + 26);
        // The text lines of grep end at complete lines, too.
        let page = lines_page(b"a.rs:1:x\nb.rs:2:y\nc.r", 5, false, false);
        assert_eq!(page["text"], "a.rs:1:x\nb.rs:2:y\n");
        assert_eq!(page["next_offset"], 5 + 18);
        assert_eq!(page["complete"], false);
        let last = lines_page(b"c.rs:3:z", 23, true, false);
        assert_eq!(last["text"], "c.rs:3:z");
        assert_eq!(last["complete"], true);
    }
}

#[cfg(test)]
mod m8_tests {
    use super::*;
    use crate::cli::mcp::jobs::{JobEnd, JobKind, JobRegistry};

    #[test]
    fn m8_job_options_reject_bad_start_and_cancel_parameters() {
        for value in [
            json!({"wait_seconds":-1}),
            json!({"max_bytes":"20"}),
            json!({"wait_seconds":u64::MAX}),
        ] {
            let args = Args::new(value.as_object());
            assert!(Options::parse(&args, false).is_err());
            assert!(Options::parse(&args, true).is_err());
        }
        let value = json!({"background": "false"});
        assert!(Options::parse(&Args::new(value.as_object()), true).is_err());
    }

    #[test]
    fn m8_terminal_utf8_and_replace_offsets_are_independent() {
        let dir = tempfile::tempdir().unwrap();
        let jobs = JobRegistry::new(dir.path());
        let job = jobs
            .create(
                JobKind::Exec,
                "test".into(),
                &["changes", "previews", "renames"],
            )
            .unwrap();
        job.append("changes", "abc💬d".as_bytes()).unwrap();
        job.append("previews", b"01234").unwrap();
        job.append("renames", b"01234").unwrap();
        job.finish(JobEnd {
            status: JobStatus::Completed,
            result: json!({}),
            error: None,
        });
        let first = job_value(&job, &Offsets::default(), 15).unwrap();
        assert_eq!(first["changes"]["text"], "abc");
        assert_eq!(first["changes"]["next_offset"], 3);
        assert_eq!(first["changes"]["lossy"], false);
        let offsets = Offsets {
            changes: Some(3),
            previews: Some(4),
            hits: 2,
            ..Default::default()
        };
        let last = job_value(&job, &offsets, 15).unwrap();
        assert_eq!(last["changes"]["text"], "💬d");
        assert_eq!(last["previews"]["text"], "4");
        assert_eq!(last["renames"]["text"], "234");
    }

    #[test]
    fn m8_oversize_hit_fragments_advance_through_following_record() {
        let dir = tempfile::tempdir().unwrap();
        let jobs = JobRegistry::new(dir.path());
        let job = jobs
            .create(JobKind::Search, "test".into(), &["hits"])
            .unwrap();
        let hit = json!({"path":"ü".repeat(3000)});
        let text = format!("{hit}\n{{\"ok\":true}}\n");
        job.append("hits", text.as_bytes()).unwrap();
        let mut offsets = Offsets::default();
        let mut reconstructed = String::new();
        let mut following = Vec::new();
        while offsets.hits < text.len() as u64 {
            let page = job_value(&job, &offsets, 1024).unwrap();
            let hits = &page["hits"];
            let next = hits["next_offset"].as_u64().unwrap();
            assert!(next > offsets.hits);
            offsets.hits = next;
            reconstructed.push_str(hits["fragment"].as_str().unwrap_or_default());
            following.extend(hits["items"].as_array().unwrap().iter().cloned());
        }
        assert_eq!(serde_json::from_str::<Value>(&reconstructed).unwrap(), hit);
        assert_eq!(following, vec![json!({"ok":true})]);
    }
}
