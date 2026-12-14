//! Task tests of `se project` (plan C7 „CLI“, M8): the help lists every
//! subcommand and no `wait`, the arguments parse as documented, and
//! `create` followed by `status --json` round-trips through a temporary
//! project list (`ProjectStore::at`, `Env::new`). Setups and freeze marks
//! live in the real app data folder; the project's go again ([`Sweep`]).
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

use clap::{CommandFactory, Parser};

use super::super::{Cli, Command as RootCommand};
use super::{run_in, Context, ProjectArgs, ProjectCommand};
use crate::project::{shared_path, Env, ProjectStore, StaticKeys, DEFAULT_CACHE_MINUTES};

/// Every subcommand of `se project` (`wait` stays an agent step).
const SUBCOMMANDS: [&str; 18] = [
    "list",
    "status",
    "create",
    "join",
    "add-member",
    "remove-member",
    "leave",
    "folders",
    "rules",
    "cache",
    "cleanup",
    "start",
    "submit",
    "resolve",
    "view-run",
    "protect",
    "protect-system",
    "protect-status",
];

/// Removes the setups and freeze marks of the listed projects from the real
/// app data folder when the test ends, also after a failed assertion.
#[derive(Default)]
struct Sweep(Vec<String>);

impl Drop for Sweep {
    fn drop(&mut self) {
        for id in &self.0 {
            let _ = crate::project::jobs::remove_all(id);
            let Ok(marks) = crate::bisync::freeze_marks::all() else {
                continue;
            };
            for (lock_id, mark) in &marks {
                if mark
                    .info
                    .as_ref()
                    .is_some_and(|info| &info.project_id == id)
                {
                    let _ = crate::bisync::freeze_marks::clear(lock_id, &mark.reason);
                }
            }
        }
    }
}

fn parse(arguments: &[&str]) -> Result<ProjectArgs, clap::Error> {
    let mut all = vec!["se", "project"];
    all.extend_from_slice(arguments);
    Cli::try_parse_from(all).map(|cli| match cli.command {
        RootCommand::Project(args) => args,
        _ => panic!("wrong command"),
    })
}

/// Runs `se project <arguments>` in `context`: exit code and standard output.
fn run(context: &Context, arguments: &[&str]) -> Result<(i32, String), String> {
    let args = parse(arguments).map_err(|error| error.to_string())?;
    let cancel = AtomicBool::new(false);
    let mut out = Vec::new();
    let code = run_in(args, context, &cancel, &mut out)?;
    Ok((code, String::from_utf8(out).unwrap()))
}

#[test]
fn project_sync_task_cli_help_lists_every_subcommand() {
    let help = Cli::command()
        .find_subcommand("project")
        .expect("se project")
        .clone()
        .render_long_help()
        .to_string();
    // Names stand two spaces in; wrapped descriptions further in.
    let mut listed: Vec<&str> = help
        .lines()
        .skip_while(|line| !line.starts_with("Commands:"))
        .skip(1)
        .take_while(|line| !line.trim().is_empty())
        .filter(|line| line.starts_with("  ") && !line.starts_with("   "))
        .filter_map(|line| line.split_whitespace().next())
        .collect();
    listed.sort_unstable();
    let mut expected = SUBCOMMANDS.to_vec();
    expected.push("help");
    expected.sort_unstable();
    assert_eq!(listed, expected, "{help}");
    assert!(!listed.contains(&"wait"));
    assert!(help.contains("se project status Demo --json"), "{help}");
}

#[test]
fn project_sync_task_cli_parses_documented_arguments() {
    let create = ["create", "Demo", "/p", "--work", "a", "b", "--work", "c"];
    match parse(&create).unwrap().command {
        ProjectCommand::Create(args) => {
            assert_eq!(args.name, "Demo");
            assert_eq!(args.folder, "/p");
            assert_eq!(args.work, ["a", "b", "c"]);
        }
        _ => panic!("create"),
    }
    // `--json` holds for every subcommand, before or after it.
    let jsons: [&[&str]; 2] = [&["status", "Demo", "--json"], &["--json", "list"]];
    for json in jsons {
        assert!(parse(json).unwrap().json, "{json:?}");
    }
    assert!(!parse(&["status", "Demo"]).unwrap().json);
    let resolve = ["resolve", "Demo", "a", "--keep", "both", "--device", "X"];
    match parse(&resolve).unwrap().command {
        ProjectCommand::Resolve(args) => {
            assert_eq!(args.project, "Demo");
            assert_eq!(args.path, "a");
            assert_eq!(args.keep, "both");
            assert_eq!(args.device.as_deref(), Some("X"));
        }
        _ => panic!("resolve"),
    }
    let add = ["add-member", "Demo", "c-x", "--folder", "share://c"];
    match parse(&add).unwrap().command {
        ProjectCommand::AddMember(args) => {
            assert_eq!(args.contact, "c-x");
            assert_eq!(args.folder.as_deref(), Some("share://c"));
        }
        _ => panic!("add-member"),
    }
    let start = ["start", "Demo", "--goal", "Parser", "--reason", "Fehler"];
    match parse(&start).unwrap().command {
        ProjectCommand::Start(args) => {
            assert_eq!(args.goal, "Parser");
            assert_eq!(args.reason, "Fehler");
        }
        _ => panic!("start"),
    }
    match parse(&["cache", "Demo", "45"]).unwrap().command {
        ProjectCommand::Cache(args) => assert_eq!(args.minutes, 45),
        _ => panic!("cache"),
    }
    match parse(&["rules", "Demo", "--clear"]).unwrap().command {
        ProjectCommand::Rules(args) => assert!(args.clear && args.rules.is_empty()),
        _ => panic!("rules --clear"),
    }
    let accepted: [&[&str]; 9] = [
        &["list"],
        &["cleanup"],
        &["leave", "Demo"],
        &["submit", "Demo"],
        &["remove-member", "Demo", "Laptop"],
        &["join", "c-hub", "share://direct/c-hub/P", "/p"],
        &["folders", "Demo", "src", "docs"],
        &["rules", "Demo", "*.tmp", "target/"],
        &["resolve", "Demo", "a", "--keep", "this"],
    ];
    for good in accepted {
        assert!(parse(good).is_ok(), "{good:?} must parse");
    }
    let refused: [&[&str]; 10] = [
        &["wait", "Demo"],
        &["create", "Demo"],
        &["resolve", "Demo", "a"],
        &["resolve", "Demo", "a", "--keep", "maybe"],
        &["start", "Demo", "--goal", "Parser"],
        &["folders", "Demo"],
        &["rules", "Demo"],
        &["rules", "Demo", "*.tmp", "--clear"],
        &["cache", "Demo", "viel"],
        &["status"],
    ];
    for bad in refused {
        assert!(parse(bad).is_err(), "{bad:?} must be refused");
    }
}

#[test]
fn project_sync_task_cli_create_and_status_json_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let store = ProjectStore::at(dir.path().join("projects"));
    let secret = iroh::SecretKey::from_bytes(&[7; 32]);
    let keys = StaticKeys::new("dev-cli", secret, Vec::new());
    let env = Env::new(store.clone(), Arc::new(keys), Vec::new(), "PC");
    let context = Context::Given {
        env,
        wait: Duration::from_secs(1),
    };
    let folder = dir.path().join("projekt").to_string_lossy().into_owned();
    let mut sweep = Sweep::default();

    let create: [&str; 6] = ["create", "Demo", &folder, "--work", "src", "docs"];
    let created = run(&context, &create);
    if let Ok(record) = store.find("Demo") {
        sweep.0.push(record.id);
    }
    let (code, text) = created.unwrap();
    let record = store.find("Demo").unwrap();
    assert_eq!(code, 0);
    let headline = format!("Projekt angelegt: Demo ({})", record.id);
    assert!(text.starts_with(&headline), "{text}");
    assert!(text.contains("Rolle: Hauptgerät"), "{text}");
    assert!(text.contains("Arbeitsordner: src, docs"), "{text}");
    assert!(std::path::Path::new(&shared_path(&record.root)).is_file());

    let (code, json) = run(&context, &["status", "Demo", "--json"]).unwrap();
    assert_eq!(code, 0);
    let status: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(status["id"], record.id.as_str());
    assert_eq!(status["name"], "Demo");
    assert_eq!(status["role"], "hub");
    assert_eq!(status["folder"], record.root.as_str());
    assert_eq!(status["hub"], "PC");
    assert_eq!(status["state"]["phase"], "idle");
    assert_eq!(status["work_folders"], serde_json::json!(["src", "docs"]));
    assert_eq!(status["cache_minutes"], DEFAULT_CACHE_MINUTES);
    assert_eq!(status["devices"], serde_json::json!([]));

    let (code, text) = run(&context, &["status", record.id.as_str()]).unwrap();
    assert_eq!(code, 0);
    let headline = format!("Projekt Demo ({}) – Hauptgerät", record.id);
    assert!(text.starts_with(&headline), "{text}");
    assert!(text.contains("Zustand: kein Auftrag"), "{text}");
    assert!(run(&context, &["status", "Fehlt"]).is_err());
}
