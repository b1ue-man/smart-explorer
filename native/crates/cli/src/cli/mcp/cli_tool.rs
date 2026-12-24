//! The `se` tool: any other terminal command (`se <args>`) as a child process
//! of the installed `se`, so every present and future CLI function is
//! reachable with exactly its terminal behavior. Output is captured
//! completely; cancellation asks the child to stop like Ctrl+C (Unix SIGINT),
//! then terminates it after 10 seconds. Windows children run without a
//! console window and are terminated directly.
use super::args::Args;
use super::jobs::{spawn_worker, Job, JobControl, JobEnd, JobKind, JobStatus};
use super::session::Session;
use serde_json::json;
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Time a child gets after the stop request before it is terminated.
const STOP_GRACE: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(50);
type InputWriter = std::thread::JoinHandle<Result<(), String>>;
type Captured = (Vec<InputWriter>, Option<InputWriter>);

/// A spawn error drops the pending closure without entering it. Keep a
/// kill-and-reap owner until try_wait confirms that the child ended.
struct PendingChild(crate::mcp_launcher::GenerationChild, bool);
impl Drop for PendingChild {
    fn drop(&mut self) {
        if !self.1 {
            if let Err(error) = self.0.kill() {
                eprintln!("se mcp: cannot stop child: {error}");
            }
            if let Err(error) = self.0.wait() {
                eprintln!("se mcp: cannot reap child: {error}");
            }
        }
    }
}

/// The worker polls the job's cancel flag and stops the child itself.
struct CliControl;

impl JobControl for CliControl {
    fn cancel(&self) {}
}

pub(super) fn start(session: &Session, args: &Args<'_>) -> Result<Arc<Job>, String> {
    let arguments = args
        .opt_strings("args")?
        .filter(|arguments| !arguments.is_empty())
        .ok_or_else(|| "missing `args`, the arguments after `se`".to_string())?;
    if arguments
        .first()
        .is_some_and(|first| first.eq_ignore_ascii_case("mcp"))
    {
        return Err("`se mcp` is this server; it cannot run inside itself".into());
    }
    if let Some(refusal) = crate::cli::share::exec_approvals::mcp_refusal(&arguments) {
        return Err(refusal);
    }
    // The mask lists and se's own data (plan 2026-11-28, S1).
    if let Some(refusal) = super::mask_layer_guard::cli_refusal(&*session.masks.set()?, &arguments)
    {
        return Err(refusal);
    }
    let stdin = args.opt_string("stdin")?;
    super::project_action_guard::check_se_cli_args(
        &crate::project::ProjectStore::open_default(),
        &crate::project::load_snapshot(),
        &arguments,
        stdin.as_deref(),
    )?;
    let pairing = arguments.get(0).is_some_and(|v| v == "share")
        && arguments.get(1).is_some_and(|v| v == "discover")
        && arguments.get(2).is_some_and(|v| v == "pair");
    if pairing {
        if arguments
            .iter()
            .any(|v| v == "--pin" || v.starts_with("--pin="))
        {
            return Err("pairing PINs must use --pin-stdin and the separate stdin field".into());
        }
        if arguments.iter().any(|v| v == "--pin-prompt") {
            return Err(
                "interactive PIN prompts are unavailable in MCP; use --pin-stdin and stdin".into(),
            );
        }
        if !arguments.iter().any(|v| v == "--pin-stdin")
            || stdin.as_ref().is_none_or(String::is_empty)
        {
            return Err(
                "MCP pairing requires --pin-stdin and nonempty stdin; no pairing was started"
                    .into(),
            );
        }
    }
    let mut command = Command::new(&session.executable);
    command
        .args(&arguments)
        .env_remove("COMPLETE")
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    super::os::configure_child(&mut command);
    let job = session.jobs.create(
        JobKind::Command,
        format!("se {}", arguments.join(" ")),
        &["stdout", "stderr"],
    )?;
    job.set_control(Arc::new(CliControl));
    let not_started = |error: String| {
        job.finish(JobEnd {
            status: JobStatus::Failed,
            result: json!({}),
            error: Some(error.clone()),
        });
        error
    };
    let maintenance = crate::mcp_launcher::is_maintenance(&arguments);
    let mut child =
        crate::mcp_launcher::spawn_generation_child(command, stdin.is_some()).map_err(|error| {
            not_started(format!(
                "cannot start {}: {error}",
                session.executable.display()
            ))
        })?;
    if maintenance {
        job.release_operation_after_handoff();
    }
    let (readers, input_writer) = match capture(&job, &mut child, stdin) {
        Ok(result) => result,
        Err(error) => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(not_started(error));
        }
    };
    let pending = PendingChild(child, false);
    spawn_worker(job.clone(), move |job| {
        let mut pending = pending;
        let child = &mut pending.0;
        let mut stop_deadline = None;
        let status = loop {
            if job.cancel_requested() && stop_deadline.is_none() {
                let graceful = child.request_stop();
                stop_deadline =
                    Some(Instant::now() + if graceful { STOP_GRACE } else { Duration::ZERO });
            }
            if stop_deadline.is_some_and(|deadline| Instant::now() >= deadline) {
                let _ = child.kill();
            }
            match child.try_wait() {
                Ok(Some(status)) => break Ok(status),
                Ok(None) => std::thread::sleep(POLL),
                Err(error) => break Err(error),
            }
        };
        pending.1 = status.is_ok();
        drop(pending);
        let mut errors = Vec::new();
        for worker in readers.into_iter().chain(input_writer) {
            match worker.join() {
                Ok(Ok(())) => {}
                Ok(Err(error)) => errors.push(error),
                Err(_) => errors.push("se pipe worker failed".to_string()),
            }
        }
        if !errors.is_empty() {
            if let Err(error) = &status {
                errors.push(format!("cannot wait for the se child: {error}"));
            }
            return JobEnd {
                status: JobStatus::Failed,
                result: json!({"exit_code": status.as_ref().ok().and_then(|s| s.code())}),
                error: Some(errors.join("; ")),
            };
        }
        match status {
            Ok(status) => JobEnd {
                status: if job.cancel_requested() {
                    JobStatus::Cancelled
                } else {
                    JobStatus::Completed
                },
                result: json!({ "exit_code": status.code() }),
                error: None,
            },
            Err(error) => JobEnd {
                status: JobStatus::Failed,
                result: json!({}),
                error: Some(format!("cannot wait for the se child: {error}")),
            },
        }
    })?;
    Ok(job)
}

/// Feeds the optional standard input and starts the output readers.
fn capture(
    job: &Arc<Job>,
    child: &mut crate::mcp_launcher::GenerationChild,
    stdin: Option<String>,
) -> Result<Captured, String> {
    let stdout = child.stdout.take().ok_or("missing se stdout pipe")?;
    let stderr = child.stderr.take().ok_or("missing se stderr pipe")?;
    let input_writer = match (stdin, child.stdin.take()) {
        (Some(text), Some(mut pipe)) => Some(
            std::thread::Builder::new()
                .name(format!("se-mcp-{}-stdin", job.id))
                .spawn(move || {
                    pipe.write_all(text.as_bytes())
                        .map_err(|_| "cannot complete standard input".to_string())
                })
                .map_err(|error| format!("cannot feed standard input: {error}"))?,
        ),
        (Some(_), None) => {
            return Err("cannot feed standard input: the requested pipe is missing".into())
        }
        (None, _) => None,
    };
    let readers = vec![
        copy_stream(job, "stdout", stdout)?,
        copy_stream(job, "stderr", stderr)?,
    ];
    Ok((readers, input_writer))
}

fn copy_stream(
    job: &Arc<Job>,
    name: &'static str,
    mut pipe: impl Read + Send + 'static,
) -> Result<InputWriter, String> {
    let job = job.clone();
    std::thread::Builder::new()
        .name(format!("se-mcp-{}-{name}", job.id))
        .spawn(move || {
            let mut buffer = [0u8; 64 * 1024];
            let mut failure = None;
            loop {
                match pipe.read(&mut buffer) {
                    Ok(0) => return failure.map_or(Ok(()), Err),
                    Ok(read) => {
                        // Drain even after a spool failure, so the child can exit.
                        if failure.is_none() {
                            if let Err(error) = job.append(name, &buffer[..read]) {
                                failure = Some(format!("cannot store {name}: {error}"));
                                job.cancel();
                            }
                        }
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                    Err(error) => {
                        job.cancel();
                        return Err(format!("cannot read {name}: {error}"));
                    }
                }
            }
        })
        .map_err(|error| format!("cannot capture {name}: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::mcp::jobs::JobRegistry;

    #[test]
    fn m8_cli_pipe_and_append_failures_are_reported() {
        struct Broken;
        impl Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::ErrorKind::BrokenPipe.into())
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let jobs = JobRegistry::new(dir.path());
        let job = jobs.create(JobKind::Exec, "se".into(), &[]).unwrap();
        let reader = copy_stream(&job, "stdout", Broken).unwrap();
        assert!(reader.join().unwrap().unwrap_err().contains("read stdout"));
        let reader = copy_stream(&job, "stderr", &b"x"[..]).unwrap();
        assert!(reader.join().unwrap().unwrap_err().contains("store stderr"));
    }
}
