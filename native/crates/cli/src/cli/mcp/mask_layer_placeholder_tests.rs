//! Plan docs/plaene/2026-11-29-namen-sperre-mcp D7 and D10 in the mask
//! layer: `masks` `list` names mask words and fixed placeholders without
//! values, `⟦Label⟧` stays as the whole pattern of `grep` and `search` and
//! is refused elsewhere, a random `⟦#…⟧` resolves only in its session.
use super::MaskLayer;
use crate::cli::mcp::masks_tool::list_answer;
use crate::masks::{Actor, MaskStore, NewEntry, RandomMode};
use serde_json::{json, Value};
use std::sync::Arc;

/// A layer over a store with a fixed (`Name`) and a random (`Akte`) entry.
fn layer() -> (tempfile::TempDir, MaskStore, Arc<MaskLayer>) {
    let dir = tempfile::tempdir().unwrap();
    let store = MaskStore::open_at(dir.path(), [7u8; 32]).unwrap();
    let list = store.create_list(Actor::Gui, "Projekt").unwrap();
    store
        .add_entries(
            Actor::Gui,
            list,
            vec![
                NewEntry::literal("Mustermann")
                    .with_label("Name")
                    .with_random(RandomMode::Off),
                NewEntry::literal("Geheimakte").with_label("Akte"),
            ],
        )
        .unwrap();
    let layer = Arc::new(MaskLayer::with_store(store.clone()));
    (dir, store, layer)
}

#[test]
fn masks_placeholder_task_list_names_placeholders_without_values() {
    let (_dir, store, layer) = layer();
    let set = layer.set().unwrap();
    let masked = set.mask("Mustermann MUSTERMANN Geheimakte").into_string();
    assert!(masked.starts_with("⟦Name-1⟧ ⟦Name-1.1⟧ ⟦#"), "{masked}");
    let answer = list_answer(
        &set,
        &store.lists().unwrap(),
        &store.placeholders().unwrap(),
        store.random_default().unwrap(),
    );
    let text = answer.to_string();
    for value in ["Mustermann", "MUSTERMANN", "Geheimakte"] {
        assert!(!text.contains(value), "{value}: {text}");
    }
    assert_eq!(answer["random_placeholders"], true);
    let entries = &answer["lists"][0]["entries"];
    // The fixed entry: its mask word, its search and its placeholders as
    // they are written in inputs (not escaped).
    assert_eq!(entries[0]["label"], "Name");
    assert_eq!(entries[0]["search"], "⟦Name⟧");
    assert_eq!(entries[0]["random"], "off");
    assert_eq!(entries[0]["random_applies"], false);
    assert_eq!(
        entries[0]["placeholders"],
        json!([{"placeholder": "⟦Name-1⟧", "variants": 1}])
    );
    // The random entry: no placeholders, they exist nowhere.
    assert_eq!(entries[1]["search"], "⟦Akte⟧");
    assert_eq!(entries[1]["random"], "default");
    assert_eq!(entries[1]["random_applies"], true);
    assert!(entries[1].get("placeholders").is_none());
    assert!(answer["lists"][0].get("entry_random").is_none());
}

#[test]
fn masks_placeholder_task_label_placeholders_only_in_grep_and_search_patterns() {
    let (_dir, _store, layer) = layer();
    for (tool, key) in [("grep", "pattern"), ("search", "query")] {
        let arguments = json!({ key: "⟦Akte⟧" });
        let (_, restored) = layer.prepare(tool, arguments.as_object().cloned()).unwrap();
        assert_eq!(Value::Object(restored.unwrap()), arguments, "{tool}");
    }
    let refused = |tool: &str, arguments: Value| {
        layer
            .prepare(tool, arguments.as_object().cloned())
            .err()
            .unwrap_or_else(|| panic!("{tool} {arguments} not refused"))
    };
    let write = refused("write", json!({"content": "Akte ⟦Akte⟧"}));
    assert!(
        write.contains("`grep`") && write.contains("`search`"),
        "{write}"
    );
    let inside = refused("grep", json!({"pattern": "x ⟦Akte⟧"}));
    assert!(inside.contains("whole"), "{inside}");
    // `replace` points to grep and edit.
    let replace = refused("replace", json!({"pattern": "⟦Akte⟧", "replacement": "x"}));
    assert!(
        replace.contains("`grep`") && replace.contains("`edit`"),
        "{replace}"
    );
    // A literal `⟦⟦Akte⟧` is text, as always.
    let (_, restored) = layer
        .prepare("write", json!({"content": "⟦⟦Akte⟧"}).as_object().cloned())
        .unwrap();
    assert_eq!(Value::Object(restored.unwrap())["content"], "⟦Akte⟧");
}

/// User 2026-11-30: the se tools must work like the agent's own tools; a
/// `⟦` that is no placeholder form is text in every input (94 `grep` calls
/// for `⟦` and notes with `⟦…⟧` had been refused).
#[test]
fn masks_placeholder_task_brackets_that_are_no_placeholder_are_text() {
    let (_dir, _store, layer) = layer();
    let set = layer.set().unwrap();
    assert_eq!(set.mask("Mustermann").into_string(), "⟦Name-1⟧");
    let restored = |tool: &str, arguments: Value| {
        let (_, restored) = layer
            .prepare(tool, arguments.as_object().cloned())
            .unwrap_or_else(|error| panic!("{tool} {arguments}: {error}"));
        Value::Object(restored.unwrap())
    };
    let note = "kein Platzhalter in ⟦ ⟧ oder (⟦…⟧), Form ⟦Label-N⟧, ⟦Wort⟧, ⟦#…⟧";
    assert_eq!(restored("write", json!({"content": note}))["content"], note);
    for pattern in ["⟦", "⟦|\\.\\.", "@fremd|⟦"] {
        for mode in [None, Some("regex")] {
            let mut arguments = json!({"pattern": pattern});
            if let Some(mode) = mode {
                arguments["mode"] = json!(mode);
            }
            assert_eq!(restored("grep", arguments)["pattern"], pattern, "{mode:?}");
        }
    }
    // Text in front of a placeholder stays as written; the placeholder
    // still becomes its value (escaped in a regular expression).
    let mixed = restored(
        "grep",
        json!({"pattern": "⟦a|b⟧ x ⟦Name-1⟧", "mode": "regex"}),
    );
    assert_eq!(mixed["pattern"], "⟦a|b⟧ x Mustermann");
    // What only a placeholder looks like is still checked.
    for content in ["⟦Name-7⟧", "⟦#3f9a⟧", "⟦Name-1 ohne Ende"] {
        assert!(
            layer
                .prepare("write", json!({"content": content}).as_object().cloned())
                .is_err(),
            "{content}"
        );
    }
}

#[test]
fn masks_placeholder_task_random_placeholders_resolve_in_their_session_only() {
    let (dir, _store, layer) = layer();
    let set = layer.set().unwrap();
    let shown = set.mask("Geheimakte").into_string();
    assert!(shown.starts_with("⟦#"), "{shown}");
    assert_ne!(
        set.mask("Geheimakte").into_string(),
        shown,
        "read again: new"
    );
    // Inputs of this session get the value back: contents, commands, paths.
    for (tool, key) in [
        ("write", "content"),
        ("shell", "command"),
        ("read", "target"),
    ] {
        let arguments = json!({ key: format!("x {shown}") });
        let (_, restored) = layer.prepare(tool, arguments.as_object().cloned()).unwrap();
        assert_eq!(
            Value::Object(restored.unwrap())[key],
            "x Geheimakte",
            "{tool}"
        );
    }
    // Another session (another store handle) refuses it and says to read
    // the place again.
    let store = MaskStore::open_at(dir.path(), [7u8; 32]).unwrap();
    let other = MaskLayer::with_store(store);
    let error = other
        .prepare("write", json!({"content": shown}).as_object().cloned())
        .err()
        .unwrap();
    assert!(error.contains("neu lesen"), "{error}");
}
