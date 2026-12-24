//! Host adapter for the elevated helper and local working directories.
use std::collections::BTreeMap;
use std::io;

use super::exec_supervisor_protocol::RunAsAccount;
use super::exec_types::{ExecCommand, ExecStart};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Host {
    Linux,
    Windows,
    Unsupported,
}

pub(super) fn host() -> Host {
    match std::env::consts::OS {
        "linux" => Host::Linux,
        "windows" => Host::Windows,
        _ => Host::Unsupported,
    }
}

pub(super) fn local_directory(path: &str) -> Option<String> {
    let disk = super::fs_local_paths::to_os_path(path);
    disk.is_dir().then(|| disk.to_string_lossy().into_owned())
}

/// Host side, in the commit after the shell was decided: an elevated start
/// becomes `se elevated run [--cwd D] [--env N=V]… (--cmd-line L | -- P A…)`
/// of the se beside this program.
pub(in crate::share) fn wrap_elevated(
    request: &mut ExecStart,
    environment: &BTreeMap<String, String>,
    account: Option<&RunAsAccount>,
    host: Host,
) -> io::Result<()> {
    if !request.elevated {
        return Ok(());
    }
    if account.is_some() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "an elevated start runs as this device's own user; the grant names another account",
        ));
    }
    let helper = match host {
        Host::Windows => "se.exe",
        Host::Linux => "se",
        Host::Unsupported => return Err(io::Error::new(
            io::ErrorKind::Unsupported, "elevation not supported on this host",
        )),
    };
    let se = std::env::current_exe()?.with_file_name(helper);
    let cwd = request.cwd.clone().or_else(|| {
        ["HOME", "USERPROFILE"]
            .iter()
            .find_map(|name| environment.get(*name).filter(|value| !value.is_empty()))
            .cloned()
    });
    let mut args = vec!["elevated".to_string(), "run".to_string()];
    if let Some(cwd) = cwd {
        args.extend(["--cwd".to_string(), cwd]);
    }
    for (name, value) in &request.env {
        args.extend(["--env".to_string(), format!("{name}={value}")]);
    }
    match &request.command {
        ExecCommand::Argv {
            program,
            args: rest,
        } => {
            args.push("--".into());
            args.push(program.clone());
            args.extend(rest.iter().cloned());
        }
        ExecCommand::Shell { command } if host == Host::Windows => {
            args.extend(["--cmd-line".to_string(), command.clone()]);
        }
        ExecCommand::Shell { command } => {
            let shell = environment
                .get("SHELL")
                .filter(|shell| shell.starts_with('/'))
                .cloned()
                .unwrap_or_else(|| "/bin/sh".to_string());
            args.extend(["--".to_string(), shell, "-c".to_string(), command.clone()]);
        }
        ExecCommand::Login => return Err(io::Error::new(
            io::ErrorKind::InvalidInput, "an elevated start runs without a terminal",
        )),
    }
    request.command = ExecCommand::Argv {
        program: se.to_string_lossy().into_owned(),
        args,
    };
    request.shell = None;
    request.elevated = false;
    Ok(())
}
