use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fmt;
use std::io;

use super::exec_shell::ExecShell;
use super::exec_terminal::ExecTerminalRequest;

/// `share_cwd` and `elevated`: checks, features, host resolution.
#[path = "exec_host_options.rs"]
pub(in crate::share) mod host_options;

pub const EXEC_PROTOCOL_VERSION: u16 = 2;
pub const EXEC_PROTOCOL_VERSION_V3: u16 = 3;
pub const EXEC_CAPABILITY: &str = "exec_stream_v2";
pub const EXEC_CAPABILITY_V3: &str = "exec_stream_v3";
pub const MAX_EXEC_START_BYTES: usize = 128 * 1024;
pub const MAX_EXEC_DATA_BYTES: usize = 64 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(transparent)]
pub struct ExecId(String);

impl ExecId {
    pub fn generate() -> io::Result<Self> {
        let bytes = super::core::random_bytes::<16>().map_err(super::core::eio)?;
        Ok(Self(super::core::hex(&bytes)))
    }

    pub fn parse(value: impl Into<String>) -> io::Result<Self> {
        let value = value.into();
        if value.len() != 32 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(invalid(
                "exec id must contain exactly 32 hexadecimal characters",
            ));
        }
        Ok(Self(value.to_ascii_lowercase()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ExecId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// What a start runs. `Login` is the interactive login shell of the host user
/// and is valid only together with a terminal.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum ExecCommand {
    Argv { program: String, args: Vec<String> },
    Shell { command: String },
    Login,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExecStart {
    pub exec_id: ExecId,
    pub command: ExecCommand,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub env: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_output_bytes: Option<u64>,
    /// A start without a terminal serializes without this key, so its bytes
    /// and digest stay those of hosts and clients that predate terminals.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terminal: Option<ExecTerminalRequest>,
    /// The shell of a shell command (`exec_shell.rs`); without it a host
    /// runs the shell it always ran (Windows: `cmd.exe`). Sent only to hosts
    /// that list `EXEC_SHELL_FEATURE`; without it the bytes and digest stay
    /// those of earlier clients.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shell: Option<ExecShell>,
    /// The working directory as a Share path (`/Docs/proj`) of a folder the
    /// host shares with the caller; the host turns it into its own disk path
    /// inside that share (`exec_host_options.rs`). Sent only to hosts that
    /// list `EXEC_SHARE_CWD_FEATURE`; without it the bytes and digest stay
    /// those of earlier clients.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share_cwd: Option<String>,
    /// Run with administrator or root rights: the host's se asks its user
    /// through UAC or polkit. Sent only to hosts that list
    /// `EXEC_ELEVATED_FEATURE`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub elevated: bool,
}

impl ExecStart {
    pub fn validate(&self) -> io::Result<()> {
        ExecId::parse(self.exec_id.as_str())?;
        self.validate_terminal()?;
        if self.shell.is_some() && !matches!(self.command, ExecCommand::Shell { .. }) {
            return Err(invalid("a shell is only chosen for a shell command"));
        }
        match &self.command {
            ExecCommand::Argv { program, args } => {
                validate_os_string(program, "program")?;
                if program.trim().is_empty() {
                    return Err(invalid("remote program is empty"));
                }
                for argument in args {
                    validate_os_string(argument, "argument")?;
                }
            }
            ExecCommand::Shell { command } => {
                validate_os_string(command, "shell command")?;
                if command.trim().is_empty() {
                    return Err(invalid("remote shell command is empty"));
                }
            }
            ExecCommand::Login => {}
        }
        if let Some(cwd) = &self.cwd {
            validate_os_string(cwd, "working directory")?;
            if cwd.trim().is_empty() {
                return Err(invalid("remote working directory is empty"));
            }
        }
        host_options::validate(self)?;
        for (name, value) in &self.env {
            validate_os_string(name, "environment name")?;
            validate_os_string(value, "environment value")?;
            if name.is_empty() || name.contains('=') {
                return Err(invalid("environment name is not representable by the OS"));
            }
        }
        let encoded = serde_json::to_vec(self).map_err(super::core::eio)?;
        if encoded.len() > MAX_EXEC_START_BYTES {
            return Err(invalid("remote execution start frame exceeds 128 KiB"));
        }
        Ok(())
    }

    /// The login shell runs in a terminal and only the login shell does.
    fn validate_terminal(&self) -> io::Result<()> {
        let login = matches!(self.command, ExecCommand::Login);
        match &self.terminal {
            Some(terminal) if login => terminal.validate(),
            Some(_) => Err(invalid("a terminal is only valid for the login shell")),
            None if login => Err(invalid("an interactive login shell needs a terminal")),
            None => Ok(()),
        }
    }

    pub fn digest(&self) -> io::Result<String> {
        self.validate()?;
        let encoded = serde_json::to_vec(self).map_err(super::core::eio)?;
        Ok(super::core::hex(&Sha256::digest(encoded)))
    }

    pub fn display_program(&self) -> &str {
        match &self.command {
            ExecCommand::Argv { program, .. } => program,
            ExecCommand::Shell { .. } | ExecCommand::Login => "<shell>",
        }
    }

    pub fn effective_timeout_ms(&self) -> Option<u64> {
        self.timeout_ms.filter(|value| *value > 0)
    }

    pub fn effective_max_output_bytes(&self) -> Option<u64> {
        self.max_output_bytes.filter(|value| *value > 0)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExecPrincipal {
    pub relation_kind: String,
    pub relation_id: String,
    pub device_id: String,
    pub device_name: String,
    pub public_key: String,
    pub fingerprint: String,
    pub node_id: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExecAuthorization {
    pub policy_revision: u64,
    pub authorization_epoch: u64,
    pub session_id: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ExecTerminalKind {
    Exited,
    Failed,
    TimedOut,
    Cancelled,
    Revoked,
    Disconnected,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExecTerminal {
    pub exec_id: ExecId,
    pub kind: ExecTerminalKind,
    pub exit_code: Option<i32>,
    pub signal: Option<i32>,
    pub message: Option<String>,
    pub stdout_bytes: u64,
    pub stderr_bytes: u64,
    pub output_truncated: bool,
    /// The shell that ran a shell command (`pwsh 7`, `powershell 5.1`,
    /// `cmd`, `bash`, `sh`); hosts before shell selection send none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shell: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ExecLifecycleState {
    QueuedLocal,
    Connecting,
    Authenticating,
    Authorized,
    Starting,
    Running,
    Cancelling,
    Exited,
    Failed,
    TimedOut,
    Cancelled,
    Revoked,
    Disconnected,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExecJobView {
    pub exec_id: ExecId,
    pub peer_device_id: String,
    pub peer_device_name: String,
    pub program: String,
    pub command_digest: String,
    pub state: ExecLifecycleState,
    pub policy_revision: u64,
    pub started_at: Option<i64>,
    pub finished_at: Option<i64>,
    pub terminal: Option<ExecTerminal>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExecProviderStatus {
    pub available: bool,
    pub provider: String,
    pub detail: String,
    pub elevated: bool,
    pub user_label: String,
}

fn validate_os_string(value: &str, label: &'static str) -> io::Result<()> {
    if value.as_bytes().contains(&0) {
        return Err(invalid(match label {
            "program" => "remote program contains a NUL byte",
            "argument" => "remote argument contains a NUL byte",
            "shell command" => "remote shell command contains a NUL byte",
            "working directory" => "remote working directory contains a NUL byte",
            "environment name" => "environment name contains a NUL byte",
            _ => "environment value contains a NUL byte",
        }));
    }
    Ok(())
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

#[cfg(test)]
#[path = "exec_types_tests.rs"]
mod tests;
