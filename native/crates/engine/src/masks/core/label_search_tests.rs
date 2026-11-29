//! Plan docs/plaene/2026-11-29-namen-sperre-mcp D7 and D8: whole words
//! around a hit, keywords and frequent words as fuzzy variants, the search
//! for every value of a label and the placeholders without their values.
use super::admin;
use super::doc::StoreDoc;
use super::encoding_tests::le;
use super::mask_set_tests::set_of;
use super::model::{Actor, AssignedPlaceholder, NewEntry, Tolerance};
use super::tables::{allocate, Need};

#[test]
fn masks_placeholder_task_a_hit_inside_a_word_masks_the_whole_word() {
    let set = set_of(vec![
        NewEntry::literal("Mustermann").with_label("ToRemove2"),
        NewEntry::literal("Geheim").with_label("ToRemove1"),
    ]);
    let text = "BrokenMustermanneEventArgs.cs I_Mustermann_ingGeheim.cs Mustermann.cs";
    let masked = set.mask(text);
    // No fragment of a word with a value stays beside its placeholder.
    assert_eq!(
        masked.as_str(),
        "⟦ToRemove2-1.1⟧.cs ⟦ToRemove2-1.2⟧.cs ⟦ToRemove2-1⟧.cs"
    );
    // Each widened word comes back exactly as it was found.
    assert_eq!(set.unmask(masked.as_str()).unwrap(), text);
    assert_eq!(
        set.unmask("⟦ToRemove2-1.1⟧Tests.cs").unwrap(),
        "BrokenMustermanneEventArgsTests.cs"
    );
    assert_eq!(set.unmask("⟦ToRemove2-1⟧").unwrap(), "Mustermann");
    // Paths: the folder with the value is one word, the rest stays.
    assert_eq!(
        set.mask_path("/src/OldMustermann/a.rs"),
        "/src/⟦ToRemove2-1.3⟧/a.rs"
    );
}

#[test]
fn masks_placeholder_task_keywords_and_frequent_words_are_no_fuzzy_variants() {
    let set = set_of(vec![
        NewEntry::fuzzy("Protectid", Tolerance::Medium).with_label("ToRemove1"),
        NewEntry::fuzzy("Hauss", Tolerance::Medium).with_label("Ort"),
        NewEntry::fuzzy("Peoplle", Tolerance::Medium).with_label("Wer"),
    ]);
    let text = "protected override void Dispose(bool disposing) im Haus für people; Protectid und Protectit";
    // The keyword, the German and the English word stay; the value and its
    // misspelling are masked.
    assert_eq!(
        set.mask(text).as_str(),
        "protected override void Dispose(bool disposing) im Haus für people; ⟦ToRemove1-1⟧ und ⟦ToRemove1-1.1⟧"
    );
    // A word the user entered as a value stays a variant of the fuzzy entry
    // (it is listed first, so its placeholder names the span).
    let entered = set_of(vec![
        NewEntry::fuzzy("Protectid", Tolerance::Medium).with_label("ToRemove1"),
        NewEntry::literal("protected").with_label("Kw"),
    ]);
    assert_eq!(
        entered.mask("protected override void").as_str(),
        "⟦ToRemove1-1.1⟧ override void"
    );
    // A value that is itself an ordinary word is masked where it stands.
    let own = set_of(vec![
        NewEntry::fuzzy("Haus", Tolerance::Medium).with_label("Ort")
    ]);
    assert_eq!(own.mask("im Haus").as_str(), "im ⟦Ort-1⟧");
}

#[test]
fn masks_placeholder_task_label_search_finds_every_value_of_a_label() {
    let set = set_of(vec![
        NewEntry::literal("Mustermann").with_label("ToRemove1"),
        NewEntry::regex(r"ID-\d{4}").with_label("ToRemove1"),
        NewEntry::fuzzy("Schweinsbraten", Tolerance::Medium).with_label("ToRemove1"),
        NewEntry::literal("Müller").with_label("ToRemove1"),
        NewEntry::literal("Geheim").with_label("Andere"),
    ]);
    let search = set.label_search("ToRemove1").unwrap();
    assert_eq!(search.label(), "ToRemove1");
    let text = "Herr MUSTERMANN, Akte ID-1234, isst Weinbraten; Geheim; BrokenMustermannEventArgs";
    let found: Vec<&str> = search.find(text).into_iter().map(|r| &text[r]).collect();
    // Literal (other case), regex, fuzzy variant and a whole word; the
    // entry of another label is no hit.
    assert_eq!(
        found,
        [
            "MUSTERMANN",
            "ID-1234",
            "Weinbraten",
            "BrokenMustermannEventArgs"
        ]
    );
    // The masking shows exactly these spans under the label.
    let masked = set.mask(text);
    assert_eq!(masked.as_str().matches("⟦ToRemove1-").count(), 4);
    // Other encodings: Windows-1252 and UTF-16.
    assert_eq!(search.find_bytes(b"an M\xfcller."), [3..9]);
    assert_eq!(search.find_bytes(&le("\u{FEFF}an Mustermann")), [8..28]);
    assert!(set.label_search("Fehlt").is_none());
    assert!(set.label_search("toremove1").is_none(), "labels as written");
    assert_eq!(set.labels(), ["Andere", "ToRemove1"]);
}

#[test]
fn masks_placeholder_task_placeholders_are_listed_without_values() {
    let mut doc = StoreDoc::new();
    let list = admin::create_list(&mut doc, "Projekt").unwrap();
    admin::add_entries(
        &mut doc,
        Actor::Cli,
        list,
        vec![NewEntry::literal("Mustermann").with_label("Name")],
    )
    .unwrap();
    let entry = doc.lists[0].entries[0].id;
    let need = |variant: Option<&str>| Need {
        list,
        entry,
        label: "Name".into(),
        canonical: b"Mustermann".to_vec(),
        variant: variant.map(|form| form.as_bytes().to_vec()),
    };
    allocate(
        &mut doc,
        &[
            need(None),
            need(Some("MUSTERMANN")),
            need(Some("OldMustermann")),
        ],
    );
    let shown = admin::placeholders(&doc);
    assert_eq!(
        shown,
        [AssignedPlaceholder {
            list,
            entry,
            label: "Name".into(),
            number: 1,
            placeholder: "⟦Name-1⟧".into(),
            variants: 2,
        }]
    );
    let json = serde_json::to_string(&shown).unwrap();
    assert!(!json.to_lowercase().contains("mustermann"), "{json}");
    // A disabled list masks nothing, so it names no placeholder either.
    doc.lists[0].enabled = false;
    assert!(admin::placeholders(&doc).is_empty());
}
