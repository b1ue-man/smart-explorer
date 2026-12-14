//! Run one tool tree under the same lease and namespace as MCP shell.
//! No implicit open, publication or disposal, even for a successful command.
use crate::elevate::{ElevatedCommand, ElevatedSpec};
use crate::project::{agent::View, ProjectStore};
use clap::Args;
use std::process::Command;

#[derive(Args)]
pub(in crate::cli) struct Arguments {
    #[arg(value_name = "PROJEKT")]
    project: String,
    #[arg(value_name = "SICHT-ID")]
    id: String,
    #[arg(last=true, required=true, num_args=1.., value_name="PROGRAMM ...")]
    command: Vec<String>,
}

pub(super) fn run(args: Arguments, json: bool) -> Result<i32, String> {
    if json {
        return Err("view-run liefert die Ausgabe des Programms, kein --json".into());
    }
    let record = ProjectStore::open_default().find(&args.project)?;
    let view = View::resume(&record, &args.id).map_err(|e| e.to_string())?;
    if !view.is_ghost() {
        return Err("view-run benötigt eine getrennte Ghost-Sicht".into());
    }
    let mut argv = args.command.into_iter();
    let program = argv
        .next()
        .filter(|s| !s.is_empty())
        .ok_or("Programm nach -- angeben")?;
    let spec = view
        .command(ElevatedSpec {
            command: ElevatedCommand::Argv {
                program,
                args: argv.collect(),
            },
            cwd: Some(
                view.path()
                    .to_str()
                    .ok_or("Sichtpfad nicht in UTF-8")?
                    .to_owned(),
            ),
            env: Default::default(),
        })
        .map_err(|e| e.to_string())?;
    let ElevatedCommand::Argv { program, args } = spec.command else {
        return Err("Kein isolierter Starter".into());
    };
    let mut process = Command::new(program);
    process.args(args).envs(spec.env);
    if let Some(cwd) = spec.cwd {
        process.current_dir(cwd);
    }
    let result = process
        .status()
        .map_err(|e| format!("Ghost: Start nicht möglich: {e}"))?;
    view.prepare_close().map_err(|e| e.to_string())?;
    view.close().map_err(|e| e.to_string())?;
    Ok(result.code().unwrap_or(1))
}
