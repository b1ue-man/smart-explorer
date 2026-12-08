//! The MCP tool `project` (plan 2026-12-08-project-sync M6): its entry in
//! `tools/list` with the guide for agents, the same guide in the plugin's
//! skill, and which actions need `project`.
use super::project_tool_args::{parse, Action, ACTIONS};
use super::{project, DESCRIPTION};
use crate::cli::mcp::args::Args;
use crate::cli::mcp::catalog::tools;
use crate::project::Keep;
use serde_json::{json, Value};
use std::sync::atomic::AtomicBool;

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
    assert_eq!(ACTIONS.len(), 15);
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
        ] {
            assert!(text.contains(needle), "{needle} missing in: {text}");
        }
    }
    assert!(skill.contains("Project Sync"));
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
