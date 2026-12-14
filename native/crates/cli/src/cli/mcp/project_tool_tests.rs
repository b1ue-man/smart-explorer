//! The MCP tool `project` (plan 2026-12-08-project-sync M6): its entry in
//! `tools/list` with the guide for agents, the same guide in the plugin's
//! skill, which actions need `project`, and the mask lock at the folders
//! and files its actions name.
use super::project_tool_args::{parse, Action, ACTIONS};
use super::{guard_places, project, DESCRIPTION};
use crate::cli::mcp::args::Args;
use crate::cli::mcp::catalog::tools;
use crate::cli::mcp::mask_layer::MaskLayer;
use crate::masks::{Actor, MaskSet, MaskStore, NewEntry};
use crate::project::{Keep, ProjectRecord, ProjectStore, Role};
use serde_json::{json, Value};
use std::path::Path;
use std::sync::atomic::AtomicBool;

const PROJECT: &str = "0123456789abcdef0123456789abc6d2";

fn parsed(value: Value) -> Result<Action, String> {
    let map = value.as_object().cloned().unwrap_or_default();
    parse(&Args::new(Some(&map)))
}

#[test]
fn project_sync_task_tools_list_offers_project_with_the_guide() {
    let tools = tools();
    let tool = tools
        .iter()
        .find(|tool| tool.name == "project")
        .expect("project in tools/list");
    let schema = &tool.input_schema;
    assert_eq!(schema["required"], json!(["action"]));
    assert_eq!(schema["properties"]["action"]["enum"], json!(ACTIONS));
    assert_eq!(ACTIONS.len(), 23);
    assert_eq!(
        schema["properties"]["keep"]["enum"],
        json!(["this", "other", "both"])
    );
    for key in [
        "project",
        "name",
        "folder",
        "work_folders",
        "rules",
        "minutes",
        "hub",
        "hub_folder",
        "contact",
        "member_folder",
        "device",
        "goal",
        "reason",
        "path",
        "question",
    ] {
        assert!(schema["properties"].get(key).is_some(), "{key}");
    }
    let description = tool.description.as_deref().unwrap_or_default();
    assert_eq!(description, DESCRIPTION);
    assert!(description.len() <= 2_048, "{}", description.len());
    // The guide (plan C7 „Anleitung“, B3-07) in the description and in the
    // plugin's skill.
    let skill = include_str!("../plugin/assets/SKILL.md");
    for text in [description, skill] {
        for needle in [
            "`start`",
            "`submit`",
            "`resolve`",
            "`wait`",
            "Sicherheitsstopp",
            "Sync-Setups",
            "Arbeitsordner",
            "Unterbrechungshinweis",
            "`project://",
            // A client that gives up after 60 s (A-24, Tor 2 R3-N-02).
            "länger als 60 s",
            "erst `status` lesen, nicht wiederholen",
        ] {
            assert!(text.contains(needle), "{needle} missing in: {text}");
        }
    }
    assert!(skill.contains("Project Sync"));
    // The limits of freezing another device (Tor 1 B7-01; review findings
    // R3-N-01, R1-N-04): shell commands there, screen control and access
    // outside se are not frozen.
    for needle in [
        "nur gegen Schreiben anderer Geräte über Share eingefroren",
        "`exec` und `shell` auf diesem Gerät",
        "Bildschirmfernsteuerung",
        "Zugänge außerhalb von Smart Explorer",
    ] {
        assert!(skill.contains(needle), "{needle} missing in the skill");
    }
    assert!(description.contains("auch nicht auf einem anderen Gerät"));
    // Agents see the guide without a tool search; the tool changes things.
    let upfront = tool
        .meta
        .as_ref()
        .and_then(|meta| meta.get("anthropic/alwaysLoad"))
        .cloned();
    assert_eq!(upfront, Some(Value::Bool(true)));
    let annotations = tool.annotations.as_ref().expect("annotations");
    assert_eq!(annotations.read_only_hint, Some(false));
}

#[test]
fn project_sync_task_project_is_required_except_for_list_create_join_and_cleanup() {
    assert_eq!(parsed(json!({"action": "list"})), Ok(Action::List));
    assert_eq!(parsed(json!({"action": "cleanup"})), Ok(Action::Cleanup));
    let created = parsed(json!({
        "action": "create", "name": "demo", "folder": "/srv/demo", "work_folders": ["src"]
    }));
    assert_eq!(
        created,
        Ok(Action::Create {
            name: "demo".into(),
            folder: "/srv/demo".into(),
            work_folders: vec!["src".into()],
        })
    );
    let joined = parsed(json!({
        "action": "join", "hub": "Laptop", "hub_folder": "share://direct/c1/Demo",
        "folder": "/srv/demo"
    }));
    assert!(matches!(joined, Ok(Action::Join { .. })), "{joined:?}");
    for action in [
        "status",
        "add_member",
        "remove_member",
        "leave",
        "folders",
        "rules",
        "cache",
        "start",
        "submit",
        "resolve",
        "wait",
    ] {
        let missing = parsed(json!({"action": action})).unwrap_err();
        assert!(missing.contains("`project` fehlt"), "{action}: {missing}");
        let blank = parsed(json!({"action": action, "project": "  "})).unwrap_err();
        assert!(blank.contains("`project` fehlt"), "{action}: {blank}");
    }
    assert_eq!(
        parsed(json!({"action": "status", "project": "demo"})),
        Ok(Action::Status {
            project: "demo".into(),
        })
    );
    let resolved = parsed(json!({
        "action": "resolve", "project": "demo", "path": "src/a.rs", "keep": "both"
    }));
    assert_eq!(
        resolved,
        Ok(Action::Resolve {
            project: "demo".into(),
            path: "src/a.rs".into(),
            keep: Keep::Both,
            device: None,
        })
    );
    let started = parsed(json!({"action": "start", "project": "demo", "reason": "x"}));
    assert!(started.unwrap_err().contains("`goal`"));
    assert!(parsed(json!({"action": "verschieben"})).is_err());
    assert!(parsed(json!({})).is_err());
    // The tool answers the missing project before it reads any project.
    let value = json!({"action": "status"});
    let map = value.as_object().cloned().unwrap_or_default();
    let refused = project(&Args::new(Some(&map)), &AtomicBool::new(false)).unwrap_err();
    assert!(refused.contains("`project` fehlt"), "{refused}");
}

/// A mask set with one enabled list: the mask lock is active.
fn active_masks(dir: &Path) -> std::sync::Arc<MaskSet> {
    let store = MaskStore::open_at(dir, [7u8; 32]).unwrap();
    let list = store.create_list(Actor::Gui, "Projekt").unwrap();
    let entries = vec![NewEntry::literal("Geheimprojekt").with_label("Projekt")];
    store.add_entries(Actor::Gui, list, entries).unwrap();
    MaskLayer::with_store(store).set().unwrap()
}

fn texts(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| value.to_string()).collect()
}

fn create(folder: &Path, work_folders: &[&str]) -> Action {
    Action::Create {
        name: "demo".into(),
        folder: folder.to_string_lossy().into_owned(),
        work_folders: texts(work_folders),
    }
}

fn folders(work_folders: &[&str]) -> Action {
    Action::Folders {
        project: "demo".into(),
        work_folders: texts(work_folders),
    }
}

fn resolve(path: String) -> Action {
    Action::Resolve {
        project: "demo".into(),
        path,
        keep: Keep::Both,
        device: None,
    }
}

#[test]
fn project_sync_task_mask_lock_checks_the_folders_and_files_project_names() {
    let masks_dir = tempfile::tempdir().unwrap();
    let masks = active_masks(masks_dir.path());
    let dir = tempfile::tempdir().unwrap();
    let store = ProjectStore::at(dir.path().join("projects"));
    // se's app data is always guarded; the folder above it holds it.
    let guarded = crate::support_dirs::app_data_dir();
    let above = guarded.parent().unwrap().to_path_buf();
    let name = guarded.file_name().unwrap().to_string_lossy().into_owned();
    // `create` and `join` in a guarded place, or around one, are refused.
    let inside = guarded.join("demo");
    let refused = guard_places(&masks, &store, &create(&inside, &["src"])).unwrap_err();
    assert!(refused.contains("leave these alone"), "{refused}");
    assert!(guard_places(&masks, &store, &create(&above, &["src"])).is_err());
    let join = Action::Join {
        hub: "Laptop".into(),
        hub_folder: "share://direct/c1/Demo".into(),
        folder: format!(" {} ", inside.display()),
    };
    assert!(guard_places(&masks, &store, &join).is_err());
    // Elsewhere they run, and the check creates nothing.
    let own = dir.path().join("demo");
    guard_places(&masks, &store, &create(&own, &["src"])).unwrap();
    assert!(!own.exists());
    // Without an active list nothing is refused, as before.
    let none = MaskSet::empty();
    guard_places(&none, &store, &create(&inside, &["."])).unwrap();
    // A project registered before the list was active, in the folder above
    // the guarded place: its work folders and the file of `resolve` are
    // checked below this device's project folder, with `/` and `\`.
    let record = ProjectRecord {
        id: PROJECT.into(),
        name: "demo".into(),
        root: above.to_string_lossy().into_owned(),
        role: Role::Hub,
        hub_device_id: "hub-id".into(),
        members: Vec::new(),
        shared: None,
        protection: Default::default(),
    };
    store.save(&record).unwrap();
    assert!(guard_places(&masks, &store, &folders(&[name.as_str()])).is_err());
    assert!(guard_places(&masks, &store, &folders(&["."])).is_err());
    guard_places(&masks, &store, &folders(&["se-project-sync-elsewhere"])).unwrap();
    for path in [format!("{name}/a.txt"), format!("{name}\\a.txt")] {
        let refused = guard_places(&masks, &store, &resolve(path.clone()));
        assert!(refused.is_err(), "{path}");
    }
    guard_places(&masks, &store, &resolve("elsewhere/a.txt".into())).unwrap();
    // An unknown project fails with the text the action gives.
    let missing = Action::Folders {
        project: "fehlt".into(),
        work_folders: texts(&["src"]),
    };
    let refused = guard_places(&masks, &store, &missing).unwrap_err();
    assert!(refused.contains("Kein Projekt `fehlt`"), "{refused}");
    // Another device's folder given as a local path (A-38, A-39; Tor 2
    // R32-N-04): `member_folder` as a tree the hub's setups write into,
    // `hub_folder` as a tree this device reads. Share locators and a
    // missing `member_folder` are not local.
    let text = |path: &Path| path.to_string_lossy().into_owned();
    let add = |member_folder: Option<String>| Action::AddMember {
        project: "demo".into(),
        contact: "c1".into(),
        member_folder,
    };
    for refused in [&inside, &above] {
        let action = add(Some(format!(" {} ", refused.display())));
        assert!(guard_places(&masks, &store, &action).is_err(), "{action:?}");
    }
    for allowed in [
        Some(text(&own)),
        Some("share://direct/c1/Demo/x".into()),
        None,
    ] {
        guard_places(&masks, &store, &add(allowed)).unwrap();
    }
    let read_guarded = crate::masks::read_guarded_paths()
        .into_iter()
        .find(|place| place.is_absolute())
        .expect("se's own data is guarded for reading");
    let join_from = |hub_folder: String| Action::Join {
        hub: "Laptop".into(),
        hub_folder,
        folder: text(&own),
    };
    assert!(guard_places(&masks, &store, &join_from(text(&read_guarded))).is_err());
    guard_places(&masks, &store, &join_from(text(&dir.path().join("hub")))).unwrap();
    // Actions without a local place are not checked.
    let status = Action::Status {
        project: "demo".into(),
    };
    guard_places(&masks, &store, &status).unwrap();
}
