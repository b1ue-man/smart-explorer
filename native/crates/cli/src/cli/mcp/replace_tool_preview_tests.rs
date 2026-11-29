//! The previews of a `replace` dry run while a mask list is active (plan
//! docs/plaene/2026-11-28-ersetzen-masken-shell, part E, gap 4): taken from
//! the whole masked old and new file, so no part of a value shows even where
//! it runs over the edge of a preview; line numbers stay the file's.
use super::{decode, PreviewMasker, WITHHELD};
use crate::agent_proto::{
    ContentQuery, Pick, ReplaceEvent, ReplacePreview, ReplaceProgram, ReplaceRequest,
    ReplaceSelection, TextMode,
};
use crate::cli::mcp::targets::Targets;
use crate::masks::{Actor, MaskSet, MaskStore, NewEntry, Tolerance};
use serde_json::{json, Value};
use std::sync::Arc;

/// An enabled list with `entries` in a temporary store. The store stays
/// open with the folder: the set assigns placeholder numbers through it
/// (a weak reference, `StoreAllocator`), as the session's store does.
fn set(entries: Vec<NewEntry>) -> ((tempfile::TempDir, MaskStore), Arc<MaskSet>) {
    let dir = tempfile::tempdir().unwrap();
    let store = MaskStore::open_at(dir.path(), [7u8; 32]).unwrap();
    let list = store.create_list(Actor::Gui, "Kunden").unwrap();
    store.add_entries(Actor::Gui, list, entries).unwrap();
    // These tests check the fixed placeholders (`⟦Code-1⟧`).
    store
        .set_random_default(Actor::VerifiedUser, false)
        .unwrap();
    let active = store.active().unwrap();
    ((dir, store), active)
}

fn request(pattern: &str, replacement: &str) -> ReplaceRequest {
    ReplaceRequest {
        query: ContentQuery::text(pattern),
        replacement: replacement.into(),
        selection: ReplaceSelection::All,
        dry_run: true,
        targets: Default::default(),
    }
}

/// The previews the run reports for `content`.
fn run_previews(request: &ReplaceRequest, content: &[u8]) -> Vec<ReplacePreview> {
    ReplaceProgram::new(&request.query, &request.replacement)
        .unwrap()
        .apply(content, Pick::All, true)
        .unwrap()
        .previews
}

/// The masked records of the run's previews of `shown`, with the file
/// holding `on_disk` when it is masked.
fn masked_records_of(
    set: &MaskSet,
    request: &ReplaceRequest,
    shown: &[u8],
    on_disk: &[u8],
) -> Vec<Value> {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("akte.txt"), on_disk).unwrap();
    let targets = Targets::default();
    let target = targets.resolve(&dir.path().to_string_lossy()).unwrap();
    let mut masker = PreviewMasker::new(request);
    for preview in run_previews(request, shown) {
        masker.hold("akte.txt", preview);
    }
    assert_eq!(masker.pending(), ["akte.txt"]);
    let records = masker.release(set, &target, "akte.txt");
    assert!(masker.pending().is_empty());
    records
}

fn masked_records(set: &MaskSet, request: &ReplaceRequest, content: &[u8]) -> Vec<Value> {
    masked_records_of(set, request, content, content)
}

fn texts(record: &Value) -> (String, String) {
    let text = |key: &str| {
        record[key]
            .as_str()
            .unwrap_or_else(|| panic!("{key} withheld: {record}"))
            .to_string()
    };
    (text("before"), text("after"))
}

#[test]
fn replace_preview_task_a_multi_line_value_over_the_preview_edge_is_its_placeholder() {
    let (_dir, set) = set(vec![NewEntry::literal("Geheim\nProjekt").with_label("Akte")]);
    let content = b"Kopf\nKunde Geheim\nProjekt Ende\n";
    // Masked on its own, the preview line would show the value's first line.
    assert!(set.mask("Kunde Geheim").text.contains("Geheim"));
    let records = masked_records(&set, &request("Kunde", "Client"), content);
    assert_eq!(records.len(), 1);
    assert_eq!(records[0]["line"], 2);
    let (before, after) = texts(&records[0]);
    for text in [&before, &after] {
        assert!(!text.contains("Geheim"), "{text}");
        assert!(text.contains("⟦Akte-"), "{text}");
    }
    assert!(before.starts_with("Kunde ") && after.starts_with("Client "));
}

#[test]
fn replace_preview_task_regex_and_fuzzy_matches_over_the_preview_edge_are_masked() {
    let (_dir, set) = set(vec![
        NewEntry::regex(r"GEHEIM-\d+\s+\d+").with_label("Nummer"),
        NewEntry::fuzzy("Schweinsbraten", Tolerance::Medium).with_label("Speise"),
    ]);
    let content = b"a\nKunde GEHEIM-12\n34 b\nKunde isst Schweins-\nbraten heute\n";
    // Alone the regex line shows its value, and the fuzzy line masks only the
    // word before the hyphen („Schweins“ is within the two budgets of
    // `mittel`), so the hyphen and the value's second line stay outside.
    assert!(!set.mask("Kunde GEHEIM-12").is_changed());
    let alone = set.mask("Kunde isst Schweins-").text;
    assert!(alone.ends_with("⟧-"), "{alone}");
    let records = masked_records(&set, &request("Kunde", "Gast"), content);
    assert_eq!(records.len(), 2);
    assert_eq!(records[0]["line"], 2);
    assert_eq!(records[1]["line"], 4);
    for record in &records {
        let (before, after) = texts(record);
        for text in [&before, &after] {
            assert!(
                !text.contains("GEHEIM") && !text.contains("Schweins"),
                "{text}"
            );
            assert!(text.contains('⟦'), "{text}");
        }
    }
    // From the whole file the hyphenated value is one placeholder.
    let (before, _) = texts(&records[1]);
    assert!(!before.contains("⟧-"), "{before}");
}

#[test]
fn replace_preview_task_a_cut_long_line_shows_no_part_of_a_value_at_the_cut() {
    let (_dir, set) = set(vec![NewEntry::literal("Q7Z9X4K2").with_label("Code")]);
    // The run cuts the 2765-byte line to 1024 bytes, a quarter before the
    // match: from byte 504, four bytes into the value (a word of its own, so
    // the whole-word masking leaves the neighbours alone).
    let line = format!(
        "{} Q7Z9X4K2 {} Kunde {}\n",
        "a".repeat(499),
        "b".repeat(250),
        "c".repeat(1999)
    );
    let request = request("Kunde", "Client");
    let shown = run_previews(&request, line.as_bytes());
    assert!(shown[0].truncated);
    assert!(shown[0].before.starts_with("X4K2") && shown[0].after.starts_with("X4K2"));
    let records = masked_records(&set, &request, line.as_bytes());
    assert_eq!(records[0]["truncated"], true);
    let (before, after) = texts(&records[0]);
    for text in [&before, &after] {
        assert!(!text.contains("X4K2") && !text.contains("Q7Z9"), "{text}");
        assert!(text.starts_with("⟦Code-"), "{text}");
    }
    assert!(after.contains("Client") && !after.contains("Kunde"));
}

#[test]
fn replace_preview_task_lines_after_a_change_that_adds_lines_stay_the_files() {
    let (_dir, set) = set(vec![NewEntry::literal("Geheim\nProjekt").with_label("Akte")]);
    let content = b"Kunde eins\nx\nKunde Geheim\nProjekt\n";
    // Every replacement adds a line: the second change starts one line
    // lower in the new content than in the file.
    let records = masked_records(&set, &request("Kunde", "A\nB"), content);
    assert_eq!(records.len(), 2);
    assert_eq!(records[0]["line"], 1);
    assert_eq!(
        texts(&records[0]),
        ("Kunde eins".into(), "A\nB eins".into())
    );
    assert_eq!(records[1]["line"], 3);
    let (before, after) = texts(&records[1]);
    assert!(before.starts_with("Kunde ⟦Akte-"), "{before}");
    assert!(after.starts_with("A\nB ⟦Akte-"), "{after}");
    assert!(!after.contains("Geheim"));
}

#[test]
fn replace_preview_task_ansi_and_utf16_files_are_masked_whole() {
    assert_eq!(decode(b"Gr\xfc\xdfe \x80").as_deref(), Some("Grüße €"));
    assert_eq!(decode(b"\xEF\xBB\xBFhi").as_deref(), Some("hi"));
    let mut utf16 = vec![0xFF, 0xFE];
    for unit in "Grüße".encode_utf16() {
        utf16.extend_from_slice(&unit.to_le_bytes());
    }
    assert_eq!(decode(&utf16).as_deref(), Some("Grüße"));
    assert_eq!(decode(&utf16[..utf16.len() - 1]), None);
    let (_dir, set) = set(vec![NewEntry::literal("Müller\nGmbH").with_label("Firma")]);
    let ansi = b"Kunde M\xfcller\nGmbH\n";
    let records = masked_records(&set, &request("Kunde", "Client"), ansi);
    let (before, after) = texts(&records[0]);
    for text in [&before, &after] {
        assert!(
            !text.contains("Müller") && text.contains("⟦Firma-"),
            "{text}"
        );
    }
}

#[test]
fn replace_preview_task_a_file_changed_since_withholds_its_texts() {
    let (_dir, set) = set(vec![NewEntry::literal("Geheim").with_label("Akte")]);
    let request = request("Kunde", "Client");
    let records = masked_records_of(&set, &request, b"Kunde Geheim\n", b"anders\nKunde Geheim\n");
    assert_eq!(records.len(), 1);
    assert_eq!(records[0]["line"], 1);
    assert_eq!(records[0]["before"], Value::Null);
    assert_eq!(records[0]["after"], Value::Null);
    assert_eq!(records[0]["withheld"], WITHHELD);
    assert!(!records[0].to_string().contains("Geheim"));
    // A regex search keeps its mode in the run's second pass.
    let mut regex = request.clone();
    regex.query.mode = TextMode::Regex;
    regex.query.pattern = "Kun(de)".into();
    let records = masked_records(&set, &regex, b"Kunde Geheim\n");
    assert_eq!(texts(&records[0]).1, "Client ⟦Akte-1⟧");
}

#[test]
fn replace_preview_task_without_a_list_previews_pass_as_before() {
    let dir = tempfile::tempdir().unwrap();
    let targets = Targets::default();
    let target = targets.resolve(&dir.path().to_string_lossy()).unwrap();
    let event = ReplaceEvent::Preview {
        rel: "a.txt".into(),
        line: 3,
        before: "Kunde Geheim".into(),
        after: "Client Geheim".into(),
        truncated: false,
    };
    let lines = super::super::records(&target, None, None, (&event, None), true);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].0, "previews");
    let expected = json!({
        "rel": "a.txt",
        "line": 3,
        "before": "Kunde Geheim",
        "after": "Client Geheim",
    });
    let mut line = expected.to_string().into_bytes();
    line.push(b'\n');
    assert_eq!(lines[0].1, line);
}
