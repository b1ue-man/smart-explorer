//! Project Sync at the MCP write tools (plan 2026-12-08-project-sync M6):
//! refusals and hints of the write rules, the ends of `copy` and `move`,
//! the note for the stop hook, and no change outside every project. The
//! work state is written straight into the work file; no Share is needed.
use super::{ProjectGuard, HINT_FIELD};
use crate::cli::mcp::mask_layer::MaskLayer;
use crate::cli::mcp::response;
use crate::cli::mcp::targets::Targets;
use crate::masks::{Actor, MaskSet, MaskStore, NewEntry};
use crate::project::{
    calls, Change, ProjectRecord, ProjectShared, ProjectStore, Role, WorkState,
    DEFAULT_CACHE_MINUTES, PROJECT_DIR,
};
use rmcp::model::{CallToolResult, ContentBlock};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const PROJECT: &str = "0123456789abcdef0123456789abc6d1";
const CALL: &str = "toolu_01ProjectGuardTask";

/// The project `name` in `<dir>/demo` with the work folder `src`, listed
/// in `<dir>/projects`.
fn project(dir: &Path, name: &str) -> (ProjectStore, PathBuf) {
    let root = dir.join("demo");
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::create_dir_all(root.join("docs")).unwrap();
    std::fs::write(root.join("src").join("main.rs"), "fn main() {}\n").unwrap();
    let store = ProjectStore::at(dir.join("projects"));
    let shared = ProjectShared {
        version: 1,
        id: PROJECT.into(),
        name: name.into(),
        hub_device_id: "hub-id".into(),
        hub_label: "Hub".into(),
        work_folders: vec!["src".into()],
        rules: Vec::new(),
        cache_minutes: DEFAULT_CACHE_MINUTES,
        members: Vec::new(),
        dissolved: false,
    };
    let record = ProjectRecord {
        id: PROJECT.into(),
        name: name.into(),
        root: root.to_string_lossy().into_owned(),
        role: Role::Hub,
        hub_device_id: "hub-id".into(),
        members: Vec::new(),
        shared: Some(shared),
        protection: Default::default(),
    };
    store.save(&record).unwrap();
    (store, root)
}

/// Writes `state` into the project's work file; a running order counts
/// as quiet at the share host (no other device transfers).
fn set_state(store: &ProjectStore, state: WorkState) {
    store
        .update_work(PROJECT, |work| {
            work.host_quiet_seq = state.order_seq();
            work.state = state;
            Ok(())
        })
        .unwrap();
}

fn active() -> WorkState {
    WorkState::Active {
        seq: 1,
        goal: "Parser umbauen".into(),
        reason: "Testauftrag".into(),
        since_ms: 0,
    }
}

fn text(result: &CallToolResult, index: usize) -> String {
    match &result.content[index] {
        ContentBlock::Text(block) => block.text.clone(),
        _ => panic!("block {index} is no text"),
    }
}

#[test]
fn project_sync_task_guard_refuses_writes_outside_the_work_folders_of_an_order() {
    let dir = tempfile::tempdir().unwrap();
    let (store, root) = project(dir.path(), "demo");
    set_state(&store, active());
    let guard = ProjectGuard::in_store(store.clone(), None);
    let refused = guard
        .check_local(&root.join("docs").join("plan.md"), Change::Entry)
        .unwrap_err();
    assert!(refused.contains("Arbeitsauftrag"), "{refused}");
    assert!(refused.contains("Parser umbauen"), "{refused}");
    // The whole project folder is never removed through a write tool.
    assert!(guard.check_local(&root, Change::Tree).is_err());
    // The shared data changes only through the tool `project`.
    let data = root.join(PROJECT_DIR).join("project.json");
    let refused = guard.check_local(&data, Change::Entry).unwrap_err();
    assert!(refused.contains("`project`"), "{refused}");
    // Outside the project nothing is refused, and nothing was found.
    let outside = dir.path().join("elsewhere.txt");
    guard.check_local(&outside, Change::Entry).unwrap();
    let answer = json!({"path": "elsewhere.txt"});
    let result = guard.finish(response::ok(answer.clone()), &MaskSet::empty());
    assert_eq!(result.structured_content, Some(answer));
}

#[test]
fn project_sync_task_guard_runs_writes_without_an_order_with_the_hint() {
    let dir = tempfile::tempdir().unwrap();
    let (store, root) = project(dir.path(), "demo");
    let guard = ProjectGuard::in_store(store.clone(), Some(CALL.into()));
    // Idle (no work file yet): a write into the work folder runs.
    let file = root.join("src").join("main.rs");
    guard.check_local(&file, Change::Entry).unwrap();
    // A second check of the same call adds the same hint only once.
    guard.check_local(&file, Change::Entry).unwrap();
    let answer = json!({"path": file.to_string_lossy(), "created": false});
    let result = guard.finish(response::ok(answer), &MaskSet::empty());
    let structured = result.structured_content.clone().unwrap();
    let hint = structured[HINT_FIELD].as_str().unwrap().to_string();
    assert!(hint.contains("Kein Arbeitsauftrag aktiv"), "{hint}");
    assert!(hint.contains("`project start`"), "{hint}");
    assert_eq!(hint.matches("Kein Arbeitsauftrag").count(), 1, "{hint}");
    // The hint goes first; the JSON block still repeats the structured
    // result.
    assert_eq!(text(&result, 0), hint);
    let repeated: Value = serde_json::from_str(&text(&result, 1)).unwrap();
    assert_eq!(repeated, structured);
    // Without a running order there is nothing to note for the stop hook.
    assert_eq!(calls::take_call(&store, CALL), None);
    // A write outside the work folders runs without a hint.
    let none = MaskSet::empty();
    let quiet = ProjectGuard::in_store(store.clone(), None);
    quiet
        .check_local(&root.join("docs").join("plan.md"), Change::Entry)
        .unwrap();
    let answer = json!({"path": "docs/plan.md"});
    let plain = quiet.finish(response::ok(answer.clone()), &none);
    assert_eq!(plain.structured_content, Some(answer));
    // A call that failed keeps its answer.
    let failing = ProjectGuard::in_store(store.clone(), None);
    failing.check_local(&file, Change::Entry).unwrap();
    let failed = failing.finish(response::error("kaputt"), &none);
    assert_eq!(failed.structured_content, Some(json!({"error": "kaputt"})));
}

#[test]
fn project_sync_task_guard_masks_its_hint_like_the_answer() {
    let dir = tempfile::tempdir().unwrap();
    let (store, root) = project(dir.path(), "Geheimprojekt");
    let mask_dir = tempfile::tempdir().unwrap();
    let masks = MaskStore::open_at(mask_dir.path(), [7u8; 32]).unwrap();
    let list = masks.create_list(Actor::Gui, "Projekt").unwrap();
    let entries = vec![NewEntry::literal("Geheimprojekt").with_label("Projekt")];
    masks.add_entries(Actor::Gui, list, entries).unwrap();
    let set = MaskLayer::with_store(masks).set().unwrap();
    let guard = ProjectGuard::in_store(store, None);
    guard
        .check_local(&root.join("src").join("main.rs"), Change::Entry)
        .unwrap();
    let result = guard.finish(response::ok(json!({"created": true})), &set);
    let hint = text(&result, 0);
    assert!(hint.contains("Kein Arbeitsauftrag aktiv"), "{hint}");
    assert!(!hint.contains("Geheimprojekt"), "{hint}");
    assert!(hint.contains('⟦'), "{hint}");
}

#[test]
fn project_sync_task_guard_checks_the_destination_of_a_copy_and_both_ends_of_a_move() {
    let dir = tempfile::tempdir().unwrap();
    let (store, root) = project(dir.path(), "demo");
    set_state(&store, active());
    let outside = dir.path().join("out");
    std::fs::create_dir_all(&outside).unwrap();
    let targets = Targets::default();
    let resolve = |path: &Path| targets.resolve(&path.to_string_lossy()).unwrap();
    let source = resolve(&root.join("src").join("main.rs"));
    let docs = resolve(&root.join("docs"));
    let out = resolve(&outside);
    let guard = ProjectGuard::in_store(store.clone(), None);
    // A copy out of a work folder only reads there: allowed during the
    // order.
    guard.check_transfer(&source, &out, false).unwrap();
    // A copy into the project outside its work folders is refused.
    let refused = guard.check_transfer(&out, &docs, false).unwrap_err();
    assert!(refused.contains("Arbeitsauftrag"), "{refused}");
    // A move removes its source: out of the project folder outside the
    // work folders it is refused, as a copy from there is not.
    assert!(guard.check_transfer(&docs, &out, true).is_err());
    guard.check_transfer(&docs, &out, false).unwrap();
    let result = guard.finish(response::ok(json!({"job_id": "j1"})), &MaskSet::empty());
    assert_eq!(result.structured_content, Some(json!({"job_id": "j1"})));
}

#[test]
fn project_sync_task_guard_notes_calls_into_running_orders_for_the_stop_hook() {
    let dir = tempfile::tempdir().unwrap();
    let (store, root) = project(dir.path(), "demo");
    set_state(&store, active());
    let file = root.join("src").join("main.rs");
    // A write through `project://` is decided by its view; the guard notes
    // the running order of its project.
    let none = MaskSet::empty();
    let guard = ProjectGuard::in_store(store.clone(), Some(CALL.into()));
    guard.check_view(&file, Change::Entry);
    let answer = json!({"path": "src/main.rs"});
    let result = guard.finish(response::ok(answer.clone()), &none);
    assert_eq!(result.structured_content, Some(answer));
    assert_eq!(calls::take_call(&store, CALL).as_deref(), Some(PROJECT));
    // A failed call leaves no note.
    let failing = ProjectGuard::in_store(store.clone(), Some(CALL.into()));
    failing.check_view(&file, Change::Entry);
    failing.finish(response::error("kaputt"), &none);
    assert_eq!(calls::take_call(&store, CALL), None);
    // A job notes when it ends and carries the hints in its result.
    let job = ProjectGuard::in_store(store.clone(), Some(CALL.into())).fresh();
    job.check_view(&file, Change::Tree);
    let value = job.finish_value(json!({"restored": 1}));
    assert_eq!(value, json!({"restored": 1}));
    assert_eq!(calls::take_call(&store, CALL).as_deref(), Some(PROJECT));
    // Without a running order nothing is noted; the view's write gets the
    // hint.
    set_state(&store, WorkState::Idle);
    let idle = ProjectGuard::in_store(store.clone(), Some(CALL.into()));
    idle.check_view(&file, Change::Entry);
    let value = idle.finish_value(json!({"restored": 1}));
    let hint = value[HINT_FIELD].as_str().unwrap_or_default();
    assert!(hint.contains("Kein Arbeitsauftrag aktiv"), "{value}");
    assert_eq!(calls::take_call(&store, CALL), None);
}

#[test]
fn project_sync_task_guard_refuses_writes_while_the_project_list_cannot_be_read() {
    let dir = tempfile::tempdir().unwrap();
    let (store, root) = project(dir.path(), "demo");
    let outside = dir.path().join("elsewhere.txt");
    let guard = ProjectGuard::in_store(store.clone(), None);
    guard.check_local(&outside, Change::Entry).unwrap();
    // An entry that cannot be read: whether a path lies in its project is
    // open, so every write is refused with the entry and its cause.
    let broken = "fedcba9876543210fedcba9876543210.conf";
    std::fs::write(store.dir().join(broken), "{kaputt").unwrap();
    let refused = guard.check_local(&outside, Change::Entry).unwrap_err();
    assert!(refused.contains("Projektliste nicht lesbar"), "{refused}");
    assert!(refused.contains(broken), "{refused}");
    let file = root.join("src").join("main.rs");
    assert!(guard.check_local(&file, Change::Entry).is_err());
    let targets = Targets::default();
    let target = targets.resolve(&dir.path().to_string_lossy()).unwrap();
    assert!(guard.check(&target, Change::Tree).is_err());
    // Once the entry is readable again (here: gone), writes run as before.
    std::fs::remove_file(store.dir().join(broken)).unwrap();
    guard.check_local(&outside, Change::Entry).unwrap();
    // A list that exists but is no folder cannot be read at all.
    #[cfg(unix)]
    {
        let list = dir.path().join("list-file");
        std::fs::write(&list, "").unwrap();
        let unreadable = ProjectGuard::in_store(ProjectStore::at(list), None);
        let refused = unreadable.check_local(&outside, Change::Entry).unwrap_err();
        assert!(refused.contains("Projektliste nicht lesbar"), "{refused}");
    }
}

#[test]
fn project_sync_task_guard_changes_nothing_without_projects() {
    let dir = tempfile::tempdir().unwrap();
    let store = ProjectStore::at(dir.path().join("projects"));
    let guard = ProjectGuard::in_store(store.clone(), Some(CALL.into()));
    let file = dir.path().join("a.txt");
    guard.check_local(&file, Change::Entry).unwrap();
    guard.check_local(dir.path(), Change::Tree).unwrap();
    let targets = Targets::default();
    let target = targets.resolve(&dir.path().to_string_lossy()).unwrap();
    guard.check(&target, Change::Tree).unwrap();
    guard.check_transfer(&target, &target, true).unwrap();
    let answer = json!({"path": file.to_string_lossy(), "created": true});
    let result = guard.finish(response::ok(answer.clone()), &MaskSet::empty());
    assert_eq!(result.structured_content, Some(answer.clone()));
    assert_eq!(result.content.len(), response::ok(answer).content.len());
    assert_eq!(calls::take_call(&store, CALL), None);
    // The checks read the project list only; nothing was written.
    assert!(!store.dir().exists());
}
