//! The MCP `replace` tool on a local folder: its arguments, a dry run with
//! previews, a run that changes files (new etag, `undo_id`, original in the
//! journal), and masked streams while a mask list is active.
use super::run::replace;
use super::{call, Call, Choice, ReplaceControl};
use crate::cli::mcp::args::Args;
use crate::cli::mcp::grep_tool::mask::HitMasker;
use crate::cli::mcp::jobs::{JobKind, JobRegistry, JobStatus};
use crate::cli::mcp::targets::Targets;
use crate::masks::MaskSet;
use crate::vfs::{ReplaceJournal, ReplaceRequest, ReplaceSelection};
use serde_json::{json, Value};
use std::sync::Arc;

fn parse(value: Value, masked: bool) -> Result<(Call, bool), String> {
    let map = value.as_object().cloned().unwrap_or_default();
    call(&Args::new(Some(&map)), masked)
}

/// Runs one replacement over `root`; returns the streams and the result.
fn run(
    root: &str,
    arguments: Value,
    masks: Option<Arc<MaskSet>>,
    journal: &ReplaceJournal,
) -> (String, String, Value) {
    let (changes, previews, _, result) = run_all(root, arguments, masks, journal);
    (changes, previews, result)
}

/// Runs one replacement over `root`; returns the `changes`, `previews` and
/// `renames` streams and the result.
fn run_all(
    root: &str,
    arguments: Value,
    masks: Option<Arc<MaskSet>>,
    journal: &ReplaceJournal,
) -> (String, String, String, Value) {
    let (call, _) = parse(arguments, masks.as_ref().is_some_and(|set| !set.is_empty())).unwrap();
    let Call::Replace {
        query,
        replacement,
        choice,
        dry_run,
        targets: replace_targets,
    } = call
    else {
        panic!("not a replacement");
    };
    let targets = Targets::default();
    let target = targets.resolve(root).unwrap();
    let jobs_dir = tempfile::tempdir().unwrap();
    let registry = JobRegistry::new(jobs_dir.path());
    let job = registry
        .create(
            JobKind::Replace,
            "replace test".into(),
            &["changes", "previews", "renames"],
        )
        .unwrap();
    let control = ReplaceControl {
        cancel: Arc::default(),
        files: Arc::default(),
        changed: Arc::default(),
        replacements: Arc::default(),
    };
    let masker = masks.and_then(|set| HitMasker::new(set, target.backend.clone(), &target.path));
    let request = ReplaceRequest {
        query,
        replacement,
        selection: ReplaceSelection::All,
        dry_run,
        targets: replace_targets,
    };
    let end = replace(
        &job,
        (&target, masker, Some(journal)),
        request,
        choice,
        &control,
        &targets,
    );
    assert_eq!(end.status, JobStatus::Completed, "{:?}", end.error);
    let stream = |name: &str| {
        String::from_utf8(job.stream(name).unwrap().read(0, usize::MAX).unwrap()).unwrap()
    };
    (
        stream("changes"),
        stream("previews"),
        stream("renames"),
        end.result,
    )
}

#[test]
fn mcp_coding_task_replace_checks_its_arguments_before_a_job_starts() {
    assert!(matches!(
        parse(json!({"history": true}), false),
        Ok((Call::History, false))
    ));
    assert!(matches!(parse(json!({"undo": "r1"}), false), Ok((Call::Undo(id), _)) if id == "r1"));
    assert!(parse(json!({"pattern": "x"}), false)
        .unwrap_err()
        .contains("replacement"));
    assert!(parse(json!({"pattern": "", "replacement": "y"}), false).is_err());
    assert!(parse(
        json!({"pattern": "(", "mode": "regex", "replacement": "y"}),
        false
    )
    .is_err());
    assert!(parse(
        json!({"pattern": "x", "replacement": "y", "files": ["a"], "hits": [{"rel": "a", "line": 1}]}),
        false
    )
    .is_err());
    assert!(parse(
        json!({"pattern": "x", "replacement": "y", "hits": [{"rel": "a", "line": 0}]}),
        false
    )
    .is_err());
    assert!(parse(json!({"pattern": "x", "replacement": "y", "hits": [{"rel": "a", "line": 1, "ranges": [[3, 1]]}]}), false).is_err());
    let hits = json!({"pattern": "x", "replacement": "y", "hits": [{"rel": "a", "line": 2, "ranges": [[0, 1]]}]});
    let (
        Call::Replace {
            choice: Choice::Hits(list),
            ..
        },
        ignored,
    ) = parse(hits.clone(), false).unwrap()
    else {
        panic!("hits");
    };
    assert_eq!(
        (list[0].line, list[0].ranges.clone(), ignored),
        (2, vec![(0, 1)], false)
    );
    // Ranges of a masked grep point into masked lines: not used.
    let (
        Call::Replace {
            choice: Choice::Hits(list),
            ..
        },
        ignored,
    ) = parse(hits, true).unwrap()
    else {
        panic!("hits");
    };
    assert!(list[0].ranges.is_empty() && ignored);
}

#[test]
fn mcp_coding_task_replace_previews_changes_and_keeps_the_original() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("tree");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("a.txt"), "foo bar\nfoo\n").unwrap();
    std::fs::write(root.join("b.txt"), "nothing\n").unwrap();
    let journal = ReplaceJournal::open_at(dir.path().join("journal"), [7u8; 32]);
    let root_text = root.to_string_lossy().into_owned();

    let (changes, previews, result) = run(
        &root_text,
        json!({"pattern": "foo", "replacement": "baz", "dry_run": true}),
        None,
        &journal,
    );
    assert_eq!(
        std::fs::read_to_string(root.join("a.txt")).unwrap(),
        "foo bar\nfoo\n"
    );
    assert!(
        previews.contains("\"before\":\"foo bar\"") && previews.contains("\"after\":\"baz bar\""),
        "{previews}"
    );
    let change: Value = serde_json::from_str(changes.lines().next().unwrap()).unwrap();
    assert_eq!(
        (change["rel"].as_str(), change.get("etag")),
        (Some("a.txt"), None)
    );
    assert_eq!(result["dry_run"], true);
    assert_eq!(result["undo_id"], Value::Null);

    let (changes, previews, result) = run(
        &root_text,
        json!({"pattern": "foo", "replacement": "baz"}),
        None,
        &journal,
    );
    assert!(previews.is_empty());
    assert_eq!(
        std::fs::read_to_string(root.join("a.txt")).unwrap(),
        "baz bar\nbaz\n"
    );
    let change: Value = serde_json::from_str(changes.lines().next().unwrap()).unwrap();
    assert_eq!(change["replacements"], 2);
    assert!(change["etag"].is_string(), "{change}");
    assert_eq!(result["files_changed"], 1);
    assert_eq!(result["replacements"], 2);
    let id = result["undo_id"].as_str().expect("an undo id").to_string();
    let runs = journal.history().unwrap();
    assert!(runs.iter().any(|run| run.id == id));
}

#[test]
fn mcp_coding_task_replace_streams_are_masked() {
    use crate::masks::{Actor, MaskStore, NewEntry};
    let store_dir = tempfile::tempdir().unwrap();
    let store = MaskStore::open_at(store_dir.path(), [7u8; 32]).unwrap();
    let list = store.create_list(Actor::Gui, "Projekt").unwrap();
    store
        .add_entries(
            Actor::Gui,
            list,
            vec![NewEntry::literal("Geheimprojekt").with_label("Projekt")],
        )
        .unwrap();
    let set = store.active().unwrap();
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("Geheimprojekt.md"), "Geheimprojekt: alt\n").unwrap();
    let journal = ReplaceJournal::open_at(dir.path().join(".journal"), [7u8; 32]);
    let (changes, previews, _) = run(
        &dir.path().to_string_lossy(),
        json!({"pattern": "alt", "replacement": "neu", "dry_run": true, "filters": "*.md"}),
        Some(set),
        &journal,
    );
    for stream in [&changes, &previews] {
        assert!(!stream.contains("Geheimprojekt"), "{stream}");
    }
    assert!(
        previews.contains("neu") && previews.contains('⟦'),
        "{previews}"
    );
}

/// `history` names each run's `bytes` and the journal's `total_bytes`;
/// `discard` deletes one run with its backups and names the bytes freed;
/// a second `discard` of it fails.
#[test]
fn replace_rest_task_mcp_history_sizes_and_discard() {
    assert!(
        matches!(parse(json!({"discard": "r1"}), false), Ok((Call::Discard(id), false)) if id == "r1")
    );
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("tree");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("a.txt"), "foo\n").unwrap();
    let journal = ReplaceJournal::open_at(dir.path().join("journal"), [8u8; 32]);
    let root_text = root.to_string_lossy().into_owned();
    let first = run(
        &root_text,
        json!({"pattern": "foo", "replacement": "bar"}),
        None,
        &journal,
    )
    .2;
    let second = run(
        &root_text,
        json!({"pattern": "bar", "replacement": "baz"}),
        None,
        &journal,
    )
    .2;
    let ids = [
        first["undo_id"].as_str().unwrap(),
        second["undo_id"].as_str().unwrap(),
    ];
    let listed = super::journal::history(Some(&journal));
    assert_eq!(listed.status, JobStatus::Completed, "{:?}", listed.error);
    let runs = listed.result["runs"].as_array().unwrap().clone();
    assert_eq!(runs.len(), 2);
    let sizes: Vec<u64> = runs
        .iter()
        .map(|run| run["bytes"].as_u64().unwrap())
        .collect();
    assert!(sizes.iter().all(|size| *size > 0), "{runs:?}");
    assert_eq!(
        listed.result["total_bytes"].as_u64(),
        Some(sizes.iter().sum::<u64>())
    );
    let gone = super::journal::discard(ids[0], Some(&journal));
    assert_eq!(gone.status, JobStatus::Completed, "{:?}", gone.error);
    let freed = runs
        .iter()
        .find(|run| run["undo_id"] == ids[0])
        .and_then(|run| run["bytes"].as_u64());
    assert_eq!(gone.result["bytes_freed"].as_u64(), freed);
    assert_eq!(gone.result["discarded"], true);
    let left = super::journal::history(Some(&journal)).result;
    assert_eq!(left["runs"].as_array().unwrap().len(), 1);
    assert_eq!(
        super::journal::discard(ids[0], Some(&journal)).status,
        JobStatus::Failed
    );
}

/// The input schema names `content`, `file_names` and `folder_names` and
/// the description names the `renames` stream and `names_changed`; the
/// call reads them (content by default), refuses names with `files` or
/// `hits`, a non-boolean, and a call that would replace nothing.
#[test]
fn replace_names_task_mcp_schema_and_arguments() {
    let schema = super::properties();
    for key in ["content", "file_names", "folder_names"] {
        assert_eq!(schema[key]["type"], "boolean", "{key}");
        assert!(schema[key]["description"].is_string(), "{key}");
    }
    for word in ["renames", "names_changed", "renames_undone", "file_names"] {
        assert!(super::DESCRIPTION.contains(word), "{word}");
    }
    let targets = |value: Value| match parse(value, false) {
        Ok((Call::Replace { targets, .. }, _)) => Ok(targets),
        Ok(_) => Err("not a replacement".to_string()),
        Err(error) => Err(error),
    };
    let plain = targets(json!({"pattern": "x", "replacement": "y"})).unwrap();
    assert!(plain.content && !plain.file_names && !plain.folder_names);
    let names = targets(json!({"pattern": "x", "replacement": "y", "content": false, "file_names": true, "folder_names": true})).unwrap();
    assert!(!names.content && names.file_names && names.folder_names);
    assert!(targets(json!({"pattern": "x", "replacement": "y", "content": false})).is_err());
    assert!(targets(json!({"pattern": "x", "replacement": "y", "content": "no"})).is_err());
    assert!(targets(
        json!({"pattern": "x", "replacement": "y", "file_names": true, "files": ["a"]})
    )
    .is_err());
    assert!(targets(json!({"pattern": "x", "replacement": "y", "folder_names": true, "hits": [{"rel": "a", "line": 1}]})).is_err());
}

/// A dry run streams the renames that would happen into `renames` and
/// `previews` and renames nothing; the run writes the contents, renames the
/// file and the folder (file with its etag), counts `names_changed`, the
/// history names it, and `undo` turns the renames back (`renames_undone`)
/// and restores the content.
#[test]
fn replace_names_task_mcp_renames_stream_result_history_and_undo() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("tree");
    std::fs::create_dir_all(root.join("alt-ordner")).unwrap();
    std::fs::write(root.join("alt-ordner").join("alt.txt"), "alt\n").unwrap();
    let journal = ReplaceJournal::open_at(dir.path().join("journal"), [9u8; 32]);
    let root_text = root.to_string_lossy().into_owned();
    let arguments =
        json!({"pattern": "alt", "replacement": "neu", "file_names": true, "folder_names": true});
    let mut dry = arguments.clone();
    dry["dry_run"] = json!(true);
    let (changes, previews, renames, result) = run_all(&root_text, dry, None, &journal);
    assert!(root.join("alt-ordner").join("alt.txt").is_file());
    assert_eq!(changes.lines().count(), 1, "{changes}");
    let lines: Vec<Value> = renames
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(lines.len(), 2, "{renames}");
    assert_eq!(
        (
            lines[0]["rel_before"].as_str(),
            lines[0]["rel_after"].as_str(),
            lines[0]["folder"].as_bool(),
            lines[0].get("etag")
        ),
        (
            Some("alt-ordner/alt.txt"),
            Some("alt-ordner/neu.txt"),
            Some(false),
            None
        )
    );
    assert_eq!(
        (lines[1]["rel_after"].as_str(), lines[1]["folder"].as_bool()),
        (Some("neu-ordner"), Some(true))
    );
    assert!(
        previews.contains("\"rename\":true") && previews.contains("\"after\":\"neu-ordner\""),
        "{previews}"
    );
    assert_eq!(
        (
            result["names_changed"].as_u64(),
            result["undo_id"].is_null()
        ),
        (Some(2), true)
    );

    let (_, previews, renames, result) = run_all(&root_text, arguments, None, &journal);
    assert!(!previews.contains("rename"), "{previews}");
    assert_eq!(
        std::fs::read_to_string(root.join("neu-ordner").join("neu.txt")).unwrap(),
        "neu\n"
    );
    assert!(!root.join("alt-ordner").exists());
    let file: Value = serde_json::from_str(renames.lines().next().unwrap()).unwrap();
    assert!(file["etag"].is_string(), "{file}");
    assert_eq!(
        (
            result["names_changed"].as_u64(),
            result["replacements"].as_u64()
        ),
        (Some(2), Some(1))
    );
    let id = result["undo_id"].as_str().expect("an undo id").to_string();
    let listed = super::journal::history(Some(&journal)).result;
    let run = listed["runs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|run| run["undo_id"] == id.as_str())
        .cloned()
        .unwrap();
    assert_eq!(run["names_changed"], 2);
    let undone = super::journal::undo(&id, &Targets::default(), &MaskSet::empty(), Some(&journal));
    assert_eq!(undone.status, JobStatus::Completed, "{:?}", undone.error);
    let back = undone.result["renames_undone"].as_array().unwrap();
    assert_eq!(back.len(), 2, "{}", undone.result);
    assert!(back
        .iter()
        .any(|item| item["rel_before"] == "alt-ordner" && item["rel_after"] == "neu-ordner"));
    assert_eq!(
        std::fs::read_to_string(root.join("alt-ordner").join("alt.txt")).unwrap(),
        "alt\n"
    );
}

/// With an active mask list both paths of a rename are masked in `renames`
/// and `previews`.
#[test]
fn replace_names_task_mcp_renames_are_masked() {
    use crate::masks::{Actor, MaskStore, NewEntry};
    let store_dir = tempfile::tempdir().unwrap();
    let store = MaskStore::open_at(store_dir.path(), [7u8; 32]).unwrap();
    let list = store.create_list(Actor::Gui, "Projekt").unwrap();
    store
        .add_entries(
            Actor::Gui,
            list,
            vec![NewEntry::literal("Geheimprojekt").with_label("Projekt")],
        )
        .unwrap();
    let set = store.active().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("tree");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("Geheimprojekt alt.md"), "x\n").unwrap();
    let journal = ReplaceJournal::open_at(dir.path().join("journal"), [7u8; 32]);
    let (_, previews, renames, result) = run_all(
        &root.to_string_lossy(),
        json!({"pattern": "alt", "replacement": "neu", "content": false, "file_names": true, "dry_run": true}),
        Some(set),
        &journal,
    );
    assert_eq!(result["names_changed"], 1, "{result}");
    for stream in [&renames, &previews] {
        assert!(
            !stream.contains("Geheimprojekt") && stream.contains('⟦'),
            "{stream}"
        );
    }
}

#[test]
fn m8_replace_refuses_grep_only_fields_before_writing() {
    for field in ["context_lines", "output", "format", "max_results"] {
        let mut args = json!({"pattern":"x", "replacement":"y"});
        args[field] = json!(1);
        assert!(parse(args, false).err().unwrap().contains(field));
    }
}
