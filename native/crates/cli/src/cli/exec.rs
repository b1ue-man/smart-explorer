use clap::Args;
use clap_complete::ArgValueCandidates;
use std::collections::BTreeMap;
use std::io::{Read, Write};

const EXEC_HELP: &str = "\
Run a command on a Share peer that allowed this device commands; it runs as
the account and with the rights that peer chose. File access does not imply
Exec access.

The target may be omitted when exactly one ready peer exists. Otherwise the
command prints every valid target and an immediately usable example.

--shell runs one command string: on a Windows peer in PowerShell (PowerShell 7
when installed, else Windows PowerShell 5.1, which has no && and ||: use ; and
if ($?) { ... }), on a Linux or Android peer in the login shell. --shell-kind
cmd runs it in cmd.exe on a Windows peer instead. --verbose names the shell
that ran.

A saved SFTP remote (`@label`, `@label:/dir`, or its saved sftp:// endpoint)
runs the command over that connection's SSH login through the remote user's
login shell, like `ssh host 'command'`; a path in the selector becomes the
working directory. --cwd, --env and the argv form need a POSIX shell there;
use --shell with the target shell's own syntax for Windows OpenSSH servers.

Examples:
  se exec Laptop -- uname -a
  se exec share://direct/peer-id -- powershell -NoProfile -Command Get-Date
  se exec Laptop --shell 'printf \"%s\\n\" \"$HOME\"'
  se exec WinPC --shell 'Get-ChildItem C:\\Users; if ($?) { whoami }'
  se exec WinPC --shell-kind cmd --shell 'dir C:\\Users && whoami'
  se exec Laptop --cwd /srv --env MODE=production -- ./deploy --force
  se exec @prod:/srv/app -- git status --short

There is no default runtime or output limit. Use --timeout or --max-output only
when you explicitly want one. Ctrl+C cancels the contained remote process tree;
on SSH remotes it sends TERM, then KILL after 10 seconds, to the command's
process group.

When the peer asks its user to confirm the command first, a status line on
stderr says so (with --json the event {\"event\":\"approval_pending\",...});
Ctrl+C withdraws the request. --verbose names the account the command runs
as on the peer.";

#[path = "exec_status.rs"]
mod status;
use status::{peer_name, StatusReport};

#[derive(Args)]
#[command(long_about = EXEC_HELP)]
pub(super) struct ExecArgs {
    #[arg(
        help = "Optional peer selector, share:// endpoint, or saved SFTP remote (@label[:/dir]); omit when exactly one peer is ready",
        add = ArgValueCandidates::new(crate::cli::completions::exec_target_candidates)
    )]
    pub(super) target: Option<String>,
    #[arg(
        long,
        help = "Remote working directory; defaults to the remote user's home"
    )]
    pub(super) cwd: Option<String>,
    #[arg(
        long,
        default_value_t = 0,
        help = "Remote timeout in seconds; 0 means unlimited"
    )]
    pub(super) timeout: u64,
    #[arg(
        long,
        default_value_t = 0,
        help = "Maximum combined stdout/stderr bytes; 0 means unlimited"
    )]
    pub(super) max_output: u64,
    #[arg(
        long = "env",
        value_name = "NAME=VALUE",
        help = "Set one remote environment value; repeatable"
    )]
    pub(super) env: Vec<String>,
    #[arg(
        long,
        conflicts_with = "argv",
        help = "Run the exact string through the remote shell (PowerShell on Windows peers, the login shell elsewhere)"
    )]
    pub(super) shell: Option<String>,
    #[arg(
        long = "shell-kind",
        value_name = "KIND",
        requires = "shell",
        value_parser = ["powershell", "cmd", "sh"],
        help = "Shell for --shell: powershell or cmd on Windows peers, sh on Linux/Android peers and SSH remotes"
    )]
    pub(super) shell_kind: Option<String>,
    #[arg(
        last = true,
        num_args = 1..,
        allow_hyphen_values = true,
        help = "Program and literal arguments after --"
    )]
    pub(super) argv: Vec<String>,
    #[arg(
        long,
        help = "Print the account the command runs as on the Share peer (stderr)"
    )]
    pub(super) verbose: bool,
    #[arg(
        long,
        help = "Print status events such as approval_pending as JSON lines on stderr; stdout stays the command's output"
    )]
    pub(super) json: bool,
    #[arg(
        long,
        help = "Run with administrator or root rights: a Share peer's user confirms in UAC or polkit there; an SSH remote runs it through sudo (a needed password is asked here in a dialog and never stored)"
    )]
    pub(super) elevated: bool,
}

pub(super) fn run(args: ExecArgs) -> Result<i32, String> {
    let ssh_target = match args.target.as_deref() {
        Some(selector) => super::exec_ssh::ssh_target(selector)?,
        None => None,
    };
    // Share peers keep their original order: the peer is selected (and listed
    // on failure) before the command is checked.
    let peer = if ssh_target.is_some() {
        None
    } else {
        Some(select_target(args.target.as_deref())?)
    };
    let shell = shell_choice(args.shell_kind.as_deref(), args.shell.is_some())?;
    let command = match (args.shell, args.argv.split_first()) {
        (Some(command), None) if !command.trim().is_empty() => {
            crate::share::ExecCommand::Shell { command }
        }
        (None, Some((program, arguments))) => crate::share::ExecCommand::Argv {
            program: program.clone(),
            args: arguments.to_vec(),
        },
        (Some(_), Some(_)) => return Err("use either --shell or argv after --, not both".into()),
        _ => {
            return Err(
                "missing command; use `se exec TARGET -- PROGRAM ...` or `se exec TARGET --shell COMMAND`"
                    .into(),
            )
        }
    };
    if let Some(target) = ssh_target {
        super::exec_ssh::check_shell(shell)?;
        return super::exec_ssh::run(super::exec_ssh::SshRun {
            target,
            command,
            cwd: args.cwd,
            env: parse_environment(args.env)?,
            timeout_seconds: args.timeout,
            max_output: args.max_output,
            elevated: args.elevated,
        });
    }
    let target = peer.ok_or_else(|| "no Exec peer was selected".to_string())?;
    let start = crate::share::ExecStart {
        exec_id: crate::share::ExecId::generate().map_err(|error| error.to_string())?,
        command,
        cwd: args.cwd,
        env: parse_environment(args.env)?,
        timeout_ms: (args.timeout > 0).then(|| args.timeout.saturating_mul(1_000)),
        max_output_bytes: (args.max_output > 0).then_some(args.max_output),
        terminal: None,
        shell,
        share_cwd: None,
        elevated: args.elevated,
    };
    start.validate().map_err(|error| error.to_string())?;
    let report = StatusReport {
        verbose: args.verbose,
        json: args.json,
    };
    execute(target, start, report)
}

/// The shell of a `--shell` command: `--shell-kind`, else the peer's own
/// (`ExecShell::Standard`: PowerShell on Windows peers); argv has none.
fn shell_choice(
    kind: Option<&str>,
    shell_command: bool,
) -> Result<Option<crate::share::ExecShell>, String> {
    match kind {
        // clap's `requires` does not hold `--shell-kind` to `--shell` when
        // argv follows `--` (suite 2026-11-25): refused here.
        Some(_) if !shell_command => Err("--shell-kind gilt nur zusammen mit --shell".into()),
        Some(kind) => crate::share::ExecShell::parse(kind).map(Some),
        None => Ok(shell_command.then_some(crate::share::ExecShell::Standard)),
    }
}

fn execute(
    target: crate::share::PeerOpenTarget,
    start: crate::share::ExecStart,
    report: StatusReport,
) -> Result<i32, String> {
    let label = target.endpoint_prefix();
    let shell_command = matches!(start.command, crate::share::ExecCommand::Shell { .. });
    let mut provider = None;
    let mut session = crate::daemon::connect_exec(target, start)?;
    let exec_id = session.exec_id.clone();
    // Until the start begins, its notice tells whether the peer's user is
    // asked (W10: read through the worker's Access IPC).
    let watch_label = label.clone();
    let mut shown = None;
    let mut notice = Some(crate::daemon::ExecNoticeWatch::start(
        exec_id.clone(),
        move |notice| {
            let fresh = notice
                .approval
                .as_ref()
                .filter(|now| shown.as_ref() != Some(*now));
            if let Some(approval) = fresh {
                report.waiting(&peer_name(Some(notice), &watch_label), approval);
                shown = Some(approval.clone());
            }
        },
    ));
    let stdin_input = session.take_input().map_err(|error| error.to_string())?;
    let cancel_input = stdin_input.clone();
    ctrlc::set_handler(move || {
        let _ = cancel_input.cancel();
    })
    .map_err(|error| format!("Ctrl+C handler: {error}"))?;
    std::thread::Builder::new()
        .name("se-exec-stdin".into())
        .spawn(move || stream_stdin(stdin_input))
        .map_err(|error| format!("stdin worker: {error}"))?;

    loop {
        let event = match session.next_event() {
            Ok(event) => event,
            Err(error) => {
                let _ = writeln!(std::io::stderr(), "se: remote execution transport: {error}");
                return Ok(125);
            }
        };
        if !matches!(event, crate::daemon::ExecIpcEvent::Authorized(_)) {
            // Started, output or the end: nothing waits for the peer's user.
            drop(notice.take());
        }
        match event {
            crate::daemon::ExecIpcEvent::Authorized(status) => {
                report.account(&exec_id, &label, &status.user_label);
                super::exec_peer::record_os(&label, &status.provider);
                provider = Some(status.provider);
            }
            crate::daemon::ExecIpcEvent::Started => {}
            crate::daemon::ExecIpcEvent::Stdout(bytes) => write_all(std::io::stdout(), &bytes)?,
            crate::daemon::ExecIpcEvent::Stderr(bytes) => write_all(std::io::stderr(), &bytes)?,
            crate::daemon::ExecIpcEvent::Failed(error) => {
                let _ = writeln!(std::io::stderr(), "se: {}: {}", error.code, error.message);
                return Ok(125);
            }
            crate::daemon::ExecIpcEvent::Terminal(terminal) => {
                let ran =
                    super::exec_peer::result_shell(&terminal, shell_command, provider.as_deref());
                report.shell(ran.as_deref());
                if let Some(message) = terminal
                    .message
                    .as_deref()
                    .filter(|_| terminal.kind == crate::share::ExecTerminalKind::Failed)
                {
                    let _ = writeln!(std::io::stderr(), "se: {message}");
                }
                if terminal.output_truncated {
                    let _ = writeln!(
                        std::io::stderr(),
                        "se: remote output was truncated by the explicit --max-output limit"
                    );
                }
                return Ok(exit_code(&terminal));
            }
        }
    }
}

fn stream_stdin(input: crate::daemon::ExecIpcInput) {
    let mut stdin = std::io::stdin();
    let mut bytes = [0u8; 64 * 1024];
    loop {
        match stdin.read(&mut bytes) {
            Ok(0) => {
                let _ = input.eof();
                return;
            }
            Ok(read) => {
                if input.stdin(&bytes[..read]).is_err() {
                    return;
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => {
                let _ = input.cancel();
                return;
            }
        }
    }
}

fn write_all(mut writer: impl Write, bytes: &[u8]) -> Result<(), String> {
    writer
        .write_all(bytes)
        .and_then(|()| writer.flush())
        .map_err(|error| error.to_string())
}

fn exit_code(terminal: &crate::share::ExecTerminal) -> i32 {
    use crate::share::ExecTerminalKind;
    match terminal.kind {
        ExecTerminalKind::Exited => terminal
            .exit_code
            .or_else(|| terminal.signal.map(|signal| 128 + signal))
            .unwrap_or(1),
        ExecTerminalKind::TimedOut => 124,
        ExecTerminalKind::Cancelled => 130,
        ExecTerminalKind::Failed | ExecTerminalKind::Revoked | ExecTerminalKind::Disconnected => {
            125
        }
    }
}

pub(super) fn parse_environment(values: Vec<String>) -> Result<BTreeMap<String, String>, String> {
    let mut environment = BTreeMap::new();
    for value in values {
        let (name, value) = value
            .split_once('=')
            .ok_or_else(|| format!("invalid --env {value:?}; expected NAME=VALUE"))?;
        if name.is_empty() || name.contains('\0') || name.contains('=') || value.contains('\0') {
            return Err(format!("invalid --env name/value: {name:?}"));
        }
        environment.insert(name.to_string(), value.to_string());
    }
    Ok(environment)
}

#[derive(Clone)]
struct TargetChoice {
    target: crate::share::PeerOpenTarget,
    endpoint: String,
    label: String,
    selectors: Vec<String>,
    ready: bool,
}

pub(super) fn select_target(
    selector: Option<&str>,
) -> Result<crate::share::PeerOpenTarget, String> {
    let snapshot = crate::daemon::share_worker_snapshot()?;
    select_target_from(&snapshot.profiles, selector)
}

/// Pure, side-effect-free Share peer selection over a `ShareProfiles` snapshot
/// (shared by `se exec`, `se shell`, and the MCP CLI guard; Tor 2 R5-07).
pub(in crate::cli) fn select_target_from(
    profiles: &crate::share::ShareProfiles,
    selector: Option<&str>,
) -> Result<crate::share::PeerOpenTarget, String> {
    let choices = target_choices(profiles);
    if let Some(selector) = selector.map(str::trim).filter(|value| !value.is_empty()) {
        if let Some((target, path)) = crate::share::PeerOpenTarget::from_endpoint(selector) {
            if path != "/" {
                return Err("Exec endpoints cannot contain a path; use --cwd instead".into());
            }
            return Ok(target);
        }
        let matches: Vec<_> = choices
            .iter()
            .filter(|choice| {
                choice
                    .selectors
                    .iter()
                    .any(|candidate| selector_matches(selector, candidate))
            })
            .collect();
        return match matches.as_slice() {
            [choice] => Ok(choice.target.clone()),
            [] => Err(format_choices(
                &choices,
                &format!("peer not found: {selector}"),
            )),
            _ => Err(format_choices(&matches, "peer selector is ambiguous")),
        };
    }
    let ready: Vec<_> = choices.iter().filter(|choice| choice.ready).collect();
    match ready.as_slice() {
        [choice] => Ok(choice.target.clone()),
        [] => Err(format_choices(&choices, "no ready Exec peer was found")),
        _ => Err(format_choices(
            &ready,
            "multiple Exec peers are ready; choose one",
        )),
    }
}

fn target_choices(profiles: &crate::share::ShareProfiles) -> Vec<TargetChoice> {
    let mut choices = Vec::new();
    let now = crate::share::core_now_secs();
    for contact in &profiles.direct_contacts {
        let endpoint = format!("share://direct/{}", contact.id);
        choices.push(TargetChoice {
            target: crate::share::PeerOpenTarget::Direct {
                contact_id: contact.id.clone(),
            },
            endpoint: endpoint.clone(),
            label: contact.display_name.clone(),
            selectors: vec![
                endpoint,
                contact.id.clone(),
                contact.display_name.clone(),
                contact.remote_device_id.clone().unwrap_or_default(),
                contact.expected_fingerprint.clone(),
            ],
            ready: contact
                .presence
                .as_ref()
                .is_some_and(|presence| presence.is_current_at(now))
                && contact.access_state == crate::share::DirectAccessState::Accepted,
        });
    }
    for room in &profiles.rooms {
        for member in &room.members {
            let endpoint = format!("share://room/{}/{}", room.room_id, member.device_id);
            choices.push(TargetChoice {
                target: crate::share::PeerOpenTarget::RoomDevice {
                    room_id: room.room_id.clone(),
                    device_id: member.device_id.clone(),
                },
                endpoint: endpoint.clone(),
                label: format!("{} / {}", room.name, member.device_name),
                selectors: vec![
                    endpoint,
                    member.device_id.clone(),
                    member.device_name.clone(),
                    member.fingerprint.clone(),
                    format!("{}/{}", room.name, member.device_name),
                ],
                ready: member
                    .presence
                    .as_ref()
                    .is_some_and(|presence| presence.is_current_at(now))
                    && !member.blocked,
            });
        }
    }
    choices
}

fn format_choices(choices: &[impl std::borrow::Borrow<TargetChoice>], heading: &str) -> String {
    if choices.is_empty() {
        return format!(
            "{heading}. Add a peer with `se connections add-peer --code ...`, then inspect `se connections list`"
        );
    }
    let rows = choices
        .iter()
        .map(|choice| {
            let choice = choice.borrow();
            format!(
                "  {}\t{}\t{}\n    se exec {} -- PROGRAM ...",
                choice.endpoint,
                choice.label,
                if choice.ready { "ready" } else { "offline" },
                choice.endpoint,
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    format!("{heading}:\n{rows}")
}

fn selector_matches(selector: &str, candidate: &str) -> bool {
    !candidate.is_empty()
        && (candidate.eq_ignore_ascii_case(selector)
            || (selector.len() >= 4
                && candidate
                    .to_ascii_lowercase()
                    .starts_with(&selector.to_ascii_lowercase())))
}

#[cfg(test)]
#[path = "exec_tests.rs"]
mod tests;
