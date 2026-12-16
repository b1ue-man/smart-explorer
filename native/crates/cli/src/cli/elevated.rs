//! `se elevated …` (hidden): the helper of the elevated commands
//! (`engine::elevate`, plan docs/plaene/2026-11-28-ersetzen-masken-shell,
//! contract 3). se starts it itself; it is no command for people.
//!
//! - `exec`, `confirm`, `run`: `crate::elevate::run_helper` (the elevated
//!   side, the confirmation proof, the Share host's client wrapper).
//! - `managed-hooks …`: the managed hook installation of the agent hosts,
//!   which runs elevated (`hook::hook_managed::run_elevated`).
//! - `ask-password --caption C --message M`: the password window of the
//!   `shell` and `exec` tools for `sudo` on SSH remotes (`exec_password.rs`);
//!   prints the password on standard output, exit 1 when cancelled.
#[path = "exec_password.rs"]
pub(super) mod password;

#[derive(clap::Args, Debug)]
pub(super) struct ElevatedArgs {
    /// The helper's verb and its arguments, passed on unchanged.
    #[arg(trailing_var_arg = true, allow_hyphen_values = true, num_args = 0..)]
    pub(super) args: Vec<String>,
}

pub(super) fn run(args: ElevatedArgs) -> Result<i32, String> {
    match args.args.split_first() {
        Some((verb, rest)) if verb == "managed-hooks" => {
            super::hook::hook_managed::run_elevated(rest)
        }
        Some((verb, rest)) if verb == "project-protect" => {
            super::project_cli::protect::run_elevated(rest)
        }
        Some((verb, rest)) if verb == "ask-password" => password::run_window(rest),
        _ => crate::elevate::run_helper(&args.args),
    }
}

/// Dispatches hidden elevated CLI entrypoints (`elevated <verb> …` and
/// `rdp host-setup --system <step> …`) when invoked on the GUI-subsystem
/// binary (`Smart Explorer.exe`) on Windows so UAC never starts a console
/// executable. Returns `None` for any normal GUI launch or folder path.
pub fn run_hidden_elevated_if_requested(arguments: &[std::ffi::OsString]) -> Option<i32> {
    let words: Vec<String> = arguments
        .iter()
        .map(|arg| arg.to_str().map(str::to_string))
        .collect::<Option<Vec<_>>>()?;
    match words.as_slice() {
        [first, verb, ..]
            if first == "elevated"
                && matches!(
                    verb.as_str(),
                    "exec" | "confirm" | "run" | "managed-hooks" | "project-protect" | "ask-password"
                ) =>
        {
            match run(ElevatedArgs {
                args: words[1..].to_vec(),
            }) {
                Ok(code) => Some(code),
                Err(error) => {
                    eprintln!("se: {error}");
                    Some(1)
                }
            }
        }
        [first, second, rest @ ..]
            if first == "rdp" && second == "host-setup" && !rest.is_empty() =>
        {
            let (steps, user_sid) = parse_host_setup_args(rest)?;
            let (lines, code) =
                crate::rdp::host_setup::run_system_steps(&steps, user_sid.as_deref());
            for line in lines {
                println!("{line}");
            }
            Some(code)
        }
        _ => None,
    }
}

fn parse_host_setup_args(rest: &[String]) -> Option<(Vec<String>, Option<String>)> {
    let mut steps = Vec::new();
    let mut user_sid = None;
    let mut index = 0usize;
    while index < rest.len() {
        match rest[index].as_str() {
            "--system" => {
                let value = rest.get(index + 1)?;
                steps.push(value.clone());
                index += 2;
            }
            "--user-sid" => {
                let value = rest.get(index + 1)?;
                user_sid = Some(value.clone());
                index += 2;
            }
            other if other.starts_with("--system=") => {
                steps.push(other["--system=".len()..].to_string());
                index += 1;
            }
            other if other.starts_with("--user-sid=") => {
                user_sid = Some(other["--user-sid=".len()..].to_string());
                index += 1;
            }
            _ => return None,
        }
    }
    (!steps.is_empty()).then_some((steps, user_sid))
}
