//! `exec` with `session`: the command runs in a persistent shell, opened by
//! this server on first use or attached from another process, so cwd,
//! environment and shell state persist between calls. Opening runs on the job
//! thread (a Share peer may need up to a minute). Cancel and timeout end the
//! whole session: the exec stream has no signal path to a single command.
//! The result names the session's shell (`pwsh 7`, `powershell 5.1`, `bash`,
//! `sh`); `shell` may only name the shell the session runs.
use super::exec_tool::ExecRequest;
use super::jobs::{spawn_worker, Job, JobControl, JobEnd, JobKind, JobStatus};
use super::session::Session;
use super::shell_protect::{self, JobScope, PortOrigin};
use super::shell_registry::{Opening, Port, ShellRegistry};
use super::targets::Targets;
use crate::cli::shell_session::TargetSpec;
use crate::cli::shell_session::{
    argv_command, CommandOutcome, CommandRequest, CommandSink, Dialect, OutcomeStatus, StdinMode,
    Stream,
};
use crate::share::{ExecCommand, ExecShell};
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

pub(super) fn start(
    session: &Session,
    request: ExecRequest,
    name: String,
    attachable: bool,
) -> Result<Arc<Job>, String> {
    start_with(session, request, name, attachable, None)
}

/// A session on this device (the `shell` tool): its target and the folder
/// it starts in.
pub(super) struct LocalOpening {
    pub(super) spec: TargetSpec,
    pub(super) cwd: Option<String>,
}

/// `start`; `local` opens the session on this device instead of the
/// request's selector.
pub(super) fn start_with(
    session: &Session,
    request: ExecRequest,
    name: String,
    attachable: bool,
    local: Option<LocalOpening>,
) -> Result<Arc<Job>, String> {
    if request.keep_stdin_open {
        return Err(
            "`keep_stdin_open` is not available with `session`; give the input as `stdin`".into(),
        );
    }
    crate::cli::shell_session::validate_name(&name)?;
    if request.shell == Some(ExecShell::Cmd) {
        return Err(
            "sessions on Windows peers run in PowerShell; `cmd` works only without `session`"
                .into(),
        );
    }
    // Cut when shown (`Job::shown_summary`), after the masking.
    let summary = format!("exec in session {name}: {}", request.command_text());
    let job = session
        .jobs
        .create(JobKind::Exec, summary, &["stdout", "stderr"])?;
    let shells = session.shells.clone();
    let targets = session.targets.clone();
    spawn_worker(job.clone(), move |job| {
        let port = match open_port(&shells, &targets, &request, &name, attachable, local) {
            Ok(port) => port,
            Err(error) => return failed(error),
        };
        if request.elevated && !port.elevated() {
            return failed(format!(
                "session `{name}` runs without elevation; open an elevated session under another name"
            ));
        }
        run(job, &port, request, &name)
    })?;
    Ok(job)
}

/// The session `name`, opened when it does not run yet: on this device
/// (`local`), on the selector as it is, or elevated / in a Share folder.
fn open_port(
    shells: &ShellRegistry,
    targets: &Targets,
    request: &ExecRequest,
    name: &str,
    attachable: bool,
    local: Option<LocalOpening>,
) -> Result<Arc<Port>, String> {
    if let Some(local) = local {
        let opening = Some(Opening::Spec(local.spec));
        return shells.get_or_open_with(name, opening, attachable, local.cwd, targets);
    }
    let selector = Some(request.selector.trim()).filter(|value| !value.is_empty());
    let opening = match selector {
        Some(selector) if request.elevated || request.share_cwd.is_some() => {
            let mut spec = crate::cli::shell_session::resolve_target(Some(selector))?
                .in_share_folder(request.share_cwd.clone());
            if request.elevated {
                spec = spec.elevated();
            }
            Some(Opening::Spec(spec))
        }
        Some(selector) => Some(Opening::Selector(selector)),
        None => None,
    };
    shells.get_or_open_with(name, opening, attachable, None, targets)
}

fn run(job: &Arc<Job>, port: &Arc<Port>, request: ExecRequest, name: &str) -> JobEnd {
    let info = port.client.info();
    let dialect = info.dialect;
    let shell = info.shell;
    if let Some(refused) = shell_refusal(request.shell, dialect) {
        return failed(refused);
    }
    let scope = match &port.origin {
        PortOrigin::RemoteOwned { .. } => JobScope::Remote,
        PortOrigin::LocalOwned { .. } | PortOrigin::AttachedExternal => JobScope::LocalPlain,
    };
    job.set_scope(scope);
    let mut exec_state = match port.exec_lock.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    let snapshot = crate::project::load_snapshot();
    let env_taints = match shell_protect::check_port_command_locked(
        &snapshot,
        &port.origin,
        &exec_state,
        dialect,
        &request.command,
        request.cwd.as_deref(),
        &request.env,
        request.stdin.as_deref(),
    ) {
        Ok(taints) => taints,
        Err(reason) => return failed(reason),
    };
    let command = match &request.command {
        ExecCommand::Shell { command } => command.clone(),
        ExecCommand::Argv { program, args } => argv_command(dialect, program, args),
        ExecCommand::Login => {
            return failed("an interactive login shell needs a terminal".into());
        }
    };
    let stdin = match request.stdin.filter(|text| !text.is_empty()) {
        Some(text) => StdinMode::Text(text),
        None => StdinMode::Null,
    };
    let sink = Arc::new(JobSink {
        job: job.clone(),
        state: Mutex::new(SinkState::default()),
        done: Condvar::new(),
    });
    job.set_control(Arc::new(SessionControl(port.clone())));
    if job.cancel_requested() {
        let cancelled = CommandOutcome {
            status: OutcomeStatus::Cancelled,
            exit_code: None,
            cwd: None,
            session_ended: true,
            message: Some("cancelled before the command started".into()),
        };
        shell_protect::update_port_after_command(
            &mut exec_state,
            &cancelled,
            true,
            &std::collections::BTreeMap::new(),
        );
        return job_end(&cancelled, name, false, None, shell.as_deref());
    }
    let applied_env = request.env.clone();
    let submitted = port.client.submit(
        CommandRequest {
            command,
            cwd: request.cwd,
            env: request.env,
            stdin,
        },
        sink.clone(),
    );
    if let Err(error) = submitted {
        exec_state.env_tainted = true;
        exec_state.verified_cwd = None;
        exec_state.verified_env = None;
        return failed(error);
    }
    let timed_out = Arc::new(AtomicBool::new(false));
    if let Some(seconds) = request.timeout_seconds {
        let timer_sink = sink.clone();
        let timer_flag = timed_out.clone();
        let timer_port = port.clone();
        let _ = std::thread::Builder::new()
            .name(format!("se-mcp-{}-timeout", job.id))
            .spawn(move || {
                std::thread::sleep(Duration::from_secs(seconds));
                timer_sink.try_timeout_cancel(&timer_port, &timer_flag);
            });
    }
    let (outcome, spool_error) = sink.wait();
    shell_protect::update_port_after_command(&mut exec_state, &outcome, env_taints, &applied_env);
    drop(exec_state);
    job_end(
        &outcome,
        name,
        timed_out.load(Ordering::SeqCst),
        spool_error,
        shell.as_deref(),
    )
}

/// Why `shell` does not fit a session in `dialect`; a session runs one
/// shell, so `shell` can only confirm it.
fn shell_refusal(shell: Option<ExecShell>, dialect: Dialect) -> Option<String> {
    match (shell, dialect) {
        (None | Some(ExecShell::Standard), _)
        | (Some(ExecShell::PowerShell), Dialect::PowerShell)
        | (Some(ExecShell::Sh), Dialect::Posix) => None,
        (Some(chosen), dialect) => Some(format!(
            "this session runs a {} shell, so `shell: {}` does not apply; omit `shell` or use \
             another session name for another target",
            dialect.label(),
            chosen.as_str()
        )),
    }
}

/// Cancel ends the session: there is no signal path to one command.
struct SessionControl(Arc<Port>);

impl JobControl for SessionControl {
    fn cancel(&self) {
        self.0.client.cancel();
    }
}

#[derive(Default)]
struct SinkState {
    outcome: Option<CommandOutcome>,
    spool_error: Option<String>,
    /// Permanent completion flag (never cleared by `wait()`), preventing a late
    /// timeout thread from cancelling a subsequent command on the same port (T2-10).
    finished: bool,
}

struct JobSink {
    job: Arc<Job>,
    state: Mutex<SinkState>,
    done: Condvar,
}

impl CommandSink for JobSink {
    fn output(&self, stream: Stream, bytes: &[u8]) {
        let name = match stream {
            Stream::Stdout => "stdout",
            Stream::Stderr => "stderr",
        };
        if let Err(error) = self.job.append(name, bytes) {
            if let Ok(mut state) = self.state.lock() {
                state.spool_error.get_or_insert(error);
            }
        }
    }

    fn finished(&self, outcome: CommandOutcome) {
        if let Ok(mut state) = self.state.lock() {
            state.finished = true;
            state.outcome = Some(outcome);
        }
        self.done.notify_all();
    }
}

#[cfg(test)]
pub(super) fn finished_stays_true_after_wait() -> bool {
    let dir = tempfile::tempdir().unwrap();
    let jobs = super::jobs::JobRegistry::new(dir.path());
    let job = jobs.create(JobKind::Exec, "sink-test".into(), &[]).unwrap();
    let sink = JobSink {
        job,
        state: Mutex::default(),
        done: Condvar::new(),
    };
    sink.finished(CommandOutcome {
        status: OutcomeStatus::Completed,
        exit_code: Some(0),
        cwd: None,
        session_ended: false,
        message: None,
    });
    let _ = sink.wait();
    sink.state.lock().map(|s| s.finished).unwrap_or(false)
}

impl JobSink {
    /// Atomically checks permanent `finished` under `self.state` before calling
    /// `cancel()`, so a late timeout can never cancel a subsequent command
    /// started after `wait()` returned (Tor 2 T2-10).
    fn try_timeout_cancel(&self, port: &Port, timed_out: &AtomicBool) {
        let state = match self.state.lock() {
            Ok(state) => state,
            Err(poisoned) => poisoned.into_inner(),
        };
        if !state.finished {
            timed_out.store(true, Ordering::SeqCst);
            port.client.cancel();
        }
    }

    /// The client finishes every sink, at the latest when the session ends
    /// or its connection is lost.
    fn wait(&self) -> (CommandOutcome, Option<String>) {
        let mut state = match self.state.lock() {
            Ok(state) => state,
            Err(poisoned) => poisoned.into_inner(),
        };
        loop {
            if let Some(outcome) = state.outcome.take() {
                state.finished = true;
                return (outcome, state.spool_error.take());
            }
            state = match self.done.wait(state) {
                Ok(state) => state,
                Err(poisoned) => poisoned.into_inner(),
            };
        }
    }
}

/// `shell`: the session's shell as it named itself at its start.
fn job_end(
    outcome: &CommandOutcome,
    name: &str,
    timed_out: bool,
    spool_error: Option<String>,
    shell: Option<&str>,
) -> JobEnd {
    let status = match outcome.status {
        _ if spool_error.is_some() => JobStatus::Failed,
        OutcomeStatus::Completed => JobStatus::Completed,
        OutcomeStatus::Cancelled if timed_out => JobStatus::TimedOut,
        OutcomeStatus::Cancelled => JobStatus::Cancelled,
        OutcomeStatus::Failed => JobStatus::Failed,
    };
    let cli_exit_code = match status {
        JobStatus::Completed => outcome.exit_code.unwrap_or(125),
        JobStatus::TimedOut => 124,
        JobStatus::Cancelled => 130,
        JobStatus::Failed => 125,
    };
    JobEnd {
        status,
        result: json!({
            "session": name,
            "exit_code": outcome.exit_code,
            "cwd": outcome.cwd,
            "session_ended": outcome.session_ended,
            "message": outcome.message,
            "cli_exit_code": cli_exit_code,
            "shell": shell,
        }),
        error: match spool_error {
            Some(error) => Some(error),
            None if status == JobStatus::Failed => outcome.message.clone(),
            None => None,
        },
    }
}

fn failed(error: String) -> JobEnd {
    JobEnd {
        status: JobStatus::Failed,
        result: json!({ "cli_exit_code": 125 }),
        error: Some(error),
    }
}

#[cfg(test)]
mod tests {
    use super::{job_end, shell_refusal};
    use crate::cli::mcp::jobs::JobStatus;
    use crate::cli::shell_session::{CommandOutcome, Dialect, OutcomeStatus};
    use crate::share::ExecShell;

    #[test]
    fn mcp_task_session_outcomes_map_to_job_states() {
        let done = CommandOutcome {
            status: OutcomeStatus::Completed,
            exit_code: Some(3),
            cwd: Some("/srv".into()),
            session_ended: false,
            message: None,
        };
        let end = job_end(&done, "build", false, None, Some("bash"));
        assert_eq!(end.status, JobStatus::Completed);
        assert_eq!(end.result["cli_exit_code"], 3);
        assert_eq!(end.result["cwd"], "/srv");
        assert_eq!(end.result["session"], "build");
        assert_eq!(end.result["shell"], "bash");
        let cancelled = CommandOutcome {
            status: OutcomeStatus::Cancelled,
            exit_code: None,
            cwd: None,
            session_ended: true,
            message: Some("the session was cancelled by se shell (pid 1)".into()),
        };
        assert_eq!(
            job_end(&cancelled, "b", true, None, None).status,
            JobStatus::TimedOut
        );
        assert_eq!(
            job_end(&cancelled, "b", true, None, None).result["cli_exit_code"],
            124
        );
        assert_eq!(
            job_end(&cancelled, "b", false, None, None).status,
            JobStatus::Cancelled
        );
        let lost = CommandOutcome {
            status: OutcomeStatus::Failed,
            exit_code: None,
            cwd: None,
            session_ended: true,
            message: Some("lost".into()),
        };
        let end = job_end(&lost, "b", false, None, None);
        assert_eq!(end.status, JobStatus::Failed);
        assert_eq!(end.error.as_deref(), Some("lost"));
        let spool = job_end(&done, "b", false, Some("disk full".into()), None);
        assert_eq!(spool.status, JobStatus::Failed);
        assert_eq!(spool.error.as_deref(), Some("disk full"));
    }

    #[test]
    fn exec_shell_task_a_session_names_and_keeps_its_shell() {
        for (shell, dialect) in [
            (None, Dialect::PowerShell),
            (Some(ExecShell::Standard), Dialect::Posix),
            (Some(ExecShell::PowerShell), Dialect::PowerShell),
            (Some(ExecShell::Sh), Dialect::Posix),
        ] {
            assert_eq!(shell_refusal(shell, dialect), None, "{shell:?} {dialect:?}");
        }
        let refused = shell_refusal(Some(ExecShell::Sh), Dialect::PowerShell).unwrap();
        assert!(refused.contains("powershell shell"), "{refused}");
        let refused = shell_refusal(Some(ExecShell::PowerShell), Dialect::Posix).unwrap();
        assert!(refused.contains("posix shell"), "{refused}");
        let ended = job_end(
            &CommandOutcome {
                status: OutcomeStatus::Completed,
                exit_code: Some(0),
                cwd: Some("C:\\".into()),
                session_ended: false,
                message: None,
            },
            "w",
            false,
            None,
            Some("powershell 5.1"),
        );
        assert_eq!(ended.result["shell"], "powershell 5.1");
    }
}
