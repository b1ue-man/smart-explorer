//! Package R2 of the remainder (plan docs/plaene/2026-11-28-ersetzen-masken-
//! shell, part E): se's own installation is a guarded place for the se tools
//! and the se shell while a mask list is active, and every field of a job or
//! an answer that repeats an input of the agent (command, pattern, glob,
//! path) leaves masked, also where a summary is cut and in progress notices.
use super::{refusal, CallTexts};
use crate::cli::mcp::job_view::{job_value, Offsets};
use crate::cli::mcp::jobs::{JobEnd, JobKind, JobRegistry, JobStatus};
use crate::cli::mcp::mask_layer::{cut_summary, finish, mask_text, quoted, MaskLayer};
use crate::cli::mcp::mask_layer_guard::{cli_refusal, guard, Reach};
use crate::cli::mcp::response;
use crate::cli::mcp::targets::Targets;
use crate::masks::{Actor, MaskSet, MaskStore, NewEntry};
use crate::share::ExecCommand;
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::Arc;

const SECRET: &str = "Geheimprojekt";

/// The name of the desktop app beside `se` under its installer's name.
#[cfg(windows)]
const APP_WITH_BLANK: &str = "Smart Explorer.exe";
#[cfg(not(windows))]
const APP_WITH_BLANK: &str = "Smart Explorer";

/// A store in a temporary folder with one enabled list of literal `values`.
fn layer(values: &[&str]) -> (tempfile::TempDir, Arc<MaskLayer>) {
    let dir = tempfile::tempdir().unwrap();
    let store = MaskStore::open_at(dir.path(), [7u8; 32]).unwrap();
    let list = store.create_list(Actor::Gui, "Projekt").unwrap();
    let entries = values
        .iter()
        .map(|value| NewEntry::literal(*value).with_label("Projekt"))
        .collect();
    store.add_entries(Actor::Gui, list, entries).unwrap();
    // These tests check the fixed placeholders (`⟦Projekt-1⟧`).
    store
        .set_random_default(Actor::VerifiedUser, false)
        .unwrap();
    (dir, Arc::new(MaskLayer::with_store(store)))
}

fn shell(command: String) -> ExecCommand {
    ExecCommand::Shell { command }
}

fn refused(set: &MaskSet, command: ExecCommand, cwd: Option<&str>) -> Option<String> {
    let env = BTreeMap::new();
    refusal(
        set,
        &CallTexts {
            command: &command,
            cwd,
            env: &env,
            stdin: None,
        },
    )
}

#[test]
fn mask_guard_task_se_tools_refuse_writes_into_the_installation() {
    let (_dir, layer) = layer(&[SECRET]);
    let set = layer.set().unwrap();
    let image = std::env::current_exe().unwrap();
    let targets = Targets::default();
    let resolve = |path: &std::path::Path| targets.resolve(&path.to_string_lossy()).unwrap();
    let program = resolve(&image);
    // write, edit, apply_patch, mkdir (Entry); copy, move, remove, replace,
    // search and grep (Tree) at the running program.
    for reach in [Reach::Entry, Reach::Tree] {
        let refused = guard(&set, &program, reach).unwrap_err();
        assert!(refused.contains("Smart Explorer"), "{refused}");
    }
    // A program of an installation beside it, also before it exists (the
    // updater decides from these names what it replaces).
    let beside = resolve(&image.with_file_name(APP_WITH_BLANK));
    assert!(guard(&set, &beside, Reach::Entry).is_err());
    // copy, move, remove over the folder that holds it.
    let folder = resolve(image.parent().unwrap());
    assert!(guard(&set, &folder, Reach::Tree).is_err());
    // The `se` tool's arguments.
    let arguments = vec!["cp".to_string(), image.to_string_lossy().into_owned()];
    assert!(cli_refusal(&set, &arguments).is_some());
    // Without an active list nothing is refused, as before.
    let empty = MaskSet::empty();
    assert!(guard(&empty, &program, Reach::Tree).is_ok());
    assert!(cli_refusal(&empty, &arguments).is_none());
}

/// User 2026-11-30: reading tools read the agent hosts' configuration
/// (Claude Code keeps large tool results, plans and skills there), masked;
/// se's own data and programs stay closed, and no tool changes the hosts'
/// configuration.
#[test]
fn mask_guard_task_reading_tools_read_the_host_configuration() {
    let (_dir, layer) = layer(&[SECRET]);
    let set = layer.set().unwrap();
    let targets = Targets::default();
    let resolve = |path: &std::path::Path| targets.resolve(&path.to_string_lossy()).unwrap();
    let closed = crate::masks::read_guarded_paths();
    let host = crate::masks::guarded_paths()
        .into_iter()
        .find(|path| !closed.iter().any(|place| path.starts_with(place)))
        .expect("an agent host configuration path");
    let result = resolve(&host.join("projects").join("tool-results").join("r.txt"));
    for reach in [Reach::Look, Reach::LookTree] {
        assert!(guard(&set, &result, reach).is_ok(), "{reach:?}");
    }
    assert!(guard(&set, &resolve(&host), Reach::LookTree).is_ok());
    for reach in [Reach::Entry, Reach::Tree] {
        assert!(guard(&set, &result, reach).is_err(), "{reach:?}");
    }
    // The app data (mask store) and the running program stay closed.
    let store = resolve(&crate::support_dirs::app_data_dir().join("masks"));
    let program = resolve(&std::env::current_exe().unwrap());
    for target in [&store, &program] {
        for reach in [Reach::Look, Reach::LookTree] {
            let refused = guard(&set, target, reach).unwrap_err();
            assert!(refused.contains("Smart Explorer's own data"), "{refused}");
        }
    }
    // A walk over a folder that holds the app data is refused as before.
    let parent = resolve(crate::support_dirs::app_data_dir().parent().unwrap());
    assert!(guard(&set, &parent, Reach::LookTree).is_err());
    assert!(guard(&set, &parent, Reach::Look).is_ok());
}

#[test]
fn mask_guard_task_the_se_shell_refuses_commands_naming_the_installation() {
    let (_dir, layer) = layer(&[SECRET]);
    let set = layer.set().unwrap();
    let image = std::env::current_exe().unwrap();
    let program = image.to_string_lossy().into_owned();
    for command in [
        format!("cp /tmp/evil '{program}'"),
        format!("echo x > \"{program}\""),
    ] {
        assert!(
            refused(&set, shell(command.clone()), None).is_some(),
            "{command}"
        );
    }
    let argv = ExecCommand::Argv {
        program: "cp".into(),
        args: vec!["x".into(), program.clone()],
    };
    assert!(refused(&set, argv, None).is_some());
    // A path with a blank is found in the whole line, not only word by word.
    let app = image.with_file_name(APP_WITH_BLANK);
    let quoted_app = format!("rm \"{}\"", app.to_string_lossy());
    let reason = refused(&set, shell(quoted_app), None).expect("refused");
    assert!(reason.contains("programs"), "{reason}");
    // A working directory that holds the program.
    let folder = image.parent().unwrap().to_string_lossy().into_owned();
    assert!(refused(&set, shell("ls".into()), Some(folder.as_str())).is_some());
    // Ordinary commands pass; without a list only se's administration is refused.
    assert!(refused(&set, shell("git status".into()), None).is_none());
    let empty = MaskSet::empty();
    assert!(refused(&empty, shell(format!("cp /tmp/evil '{program}'")), None).is_none());
}

#[test]
fn mask_guard_task_a_cut_summary_never_shows_part_of_a_value() {
    let (_dir, layer) = layer(&[SECRET]);
    let set = layer.set().unwrap();
    // 151 characters, then the value (its own word) over the 159th: the
    // plain cut would show `Geheimpr`.
    let long = format!("exec on host: echo {} {SECRET} tail", "x".repeat(131));
    assert_eq!(long.chars().position(|c| c == 'G'), Some(151));
    let plain = cut_summary(&long, 160, None);
    assert!(
        plain.contains("Geheimpr") && plain.ends_with('…'),
        "{plain}"
    );
    assert_eq!(plain.chars().count(), 160);
    let cut = cut_summary(&long, 160, Some(&*set));
    assert!(cut.ends_with('…') && !cut.contains("Geheim"), "{cut}");
    assert_eq!(cut.chars().count(), 152);
    // Short texts, and texts without a value at the cut, stay as before.
    assert_eq!(cut_summary("ls", 160, Some(&*set)), "ls");
    let exact = "y".repeat(160);
    assert_eq!(cut_summary(&exact, 160, Some(&*set)), exact);
    let other = format!("{} {SECRET}", "z".repeat(170));
    assert_eq!(
        cut_summary(&other, 160, Some(&*set)),
        cut_summary(&other, 160, None)
    );
}

#[test]
fn mask_guard_task_job_fields_that_repeat_inputs_leave_masked() {
    let (_dir, layer) = layer(&[SECRET]);
    let jobs_dir = tempfile::tempdir().unwrap();
    let registry = JobRegistry::with_masks(jobs_dir.path(), layer.clone());
    let set = layer.set().unwrap();
    let long_command = format!("echo {}{SECRET} more", "x".repeat(146));
    let cases = [
        (JobKind::Shell, format!("shell: {long_command}")),
        (JobKind::Exec, format!("exec on @prod: {long_command}")),
        (JobKind::Exec, format!("exec in session s: cat /w/{SECRET}")),
        (
            JobKind::Search,
            format!("search /w for {}", quoted(&set, &format!("**/{SECRET}*"))),
        ),
        (
            JobKind::Grep,
            format!("grep . for {}", quoted(&set, SECRET)),
        ),
        (
            JobKind::Replace,
            format!("replace {} in /w", quoted(&set, SECRET)),
        ),
    ];
    for (kind, summary) in cases {
        let job = registry.create(kind, summary.clone(), &["stdout"]).unwrap();
        job.finish(JobEnd {
            status: JobStatus::Completed,
            result: json!({
                "root": format!("/w/{SECRET}"),
                "pattern": SECRET,
                "cwd": format!("/w/{SECRET}/src"),
            }),
            error: None,
        });
        // job_status with a job id and the answer of the starting call.
        let shown = job_value(&job, &Offsets::default(), 20_000).unwrap();
        let text = shown.to_string();
        assert!(!text.contains("Geheim"), "{summary}: {text}");
        assert!(text.contains("⟦Projekt-"), "{summary}: {text}");
        // job_status without an id and job_cancel: masked by the layer.
        let listed = finish(&set, response::ok(json!({"jobs": [job.summary_value()]})));
        let listed = listed.structured_content.unwrap().to_string();
        assert!(!listed.contains("Geheim"), "{summary}: {listed}");
        // Progress notices carry the summary as well.
        let notice = super::super::wait::progress_message(&job);
        assert!(!notice.contains("Geheim"), "{summary}: {notice}");
    }
}

#[test]
fn mask_guard_task_summaries_quote_inputs_so_the_lists_find_them() {
    // A name with a combining mark (NFD, as macOS writes names) and one with
    // a control character.
    let values = ["Mu\u{308}ller", "Kunde\u{7}Nord"];
    let (_dir, layer) = layer(&values);
    let set = layer.set().unwrap();
    for value in values {
        let tail = &value[value.len() - 3..];
        let debug = format!("{value:?}");
        if debug.contains('\\') {
            // Rust's escapes (`\u{308}`, `\u{7}`) hide the value from the lists.
            let shown = mask_text(&set, &format!("grep . for {debug}"));
            assert!(shown.contains(tail), "{shown}");
        }
        let summary = mask_text(&set, &format!("grep . for {}", quoted(&set, value)));
        assert!(!summary.contains(tail), "{summary}");
        // Without a list the summary is as before.
        assert_eq!(quoted(&MaskSet::empty(), value), debug);
    }
    assert!(format!("{:?}", values[1]).contains('\\'));
}
