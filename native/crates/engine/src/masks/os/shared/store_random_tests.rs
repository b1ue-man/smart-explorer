//! Random placeholders (plan docs/plaene/2026-11-29-namen-sperre-mcp D10):
//! a fresh `⟦#…⟧` per hit and per output, restored only by the store handle
//! (session) that showed it, never written to the store or its folder; the
//! fixed form when the setting is off; who may switch it on and off.
use std::path::Path;

use super::side;
use super::store::MaskStore;
use crate::masks::core::model::{Actor, MaskError, NewEntry, RandomMode, UnmaskError};

const KEY: [u8; 32] = [9; 32];

fn open(dir: &Path) -> MaskStore {
    MaskStore::open_at(dir.join("masks"), KEY).unwrap()
}

fn fresh() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    side::forget(&dir.path().join("masks"));
    dir
}

/// The random placeholders `⟦#xxxxxxxx⟧` of `text`.
fn tokens(text: &str) -> Vec<&str> {
    text.match_indices("⟦#")
        .map(|(at, _)| {
            let end = at + text[at..].find('⟧').unwrap() + '⟧'.len_utf8();
            &text[at..end]
        })
        .collect()
}

#[test]
fn masks_placeholder_task_random_placeholders_are_session_bound_and_never_stored() {
    let dir = fresh();
    let store = open(dir.path());
    let list = store.create_list(Actor::Gui, "Kunden").unwrap();
    store
        .add_entries(
            Actor::Gui,
            list,
            vec![NewEntry::literal("Mustermann").with_label("Name")],
        )
        .unwrap();
    assert!(store.random_default().unwrap(), "on by default");
    let set = store.active().unwrap();
    let text = r"C:\Users\Mustermann und Mustermann";
    let masked = set.mask(text).into_string();
    let found = tokens(&masked);
    // Two hits of the same value: two different placeholders without a
    // label or a number.
    assert_eq!(found.len(), 2, "{masked}");
    assert_ne!(found[0], found[1]);
    assert!(!masked.contains("Name") && !masked.contains("Mustermann"));
    for token in &found {
        assert_eq!(token.chars().count(), 11, "{token}");
    }
    // The same content read again gets new placeholders.
    let again = set.mask(text).into_string();
    assert_ne!(again, masked);
    let bytes = set.mask_bytes(text.as_bytes());
    assert_ne!(String::from_utf8(bytes).unwrap(), masked);
    // This session restores them, also through a set rebuilt after a
    // change of the lists.
    assert_eq!(set.unmask(&masked).unwrap(), text);
    store
        .add_entries(Actor::Gui, list, vec![NewEntry::literal("Geheim")])
        .unwrap();
    let rebuilt = store.active().unwrap();
    assert_eq!(
        rebuilt.unmask(&format!("{} neu", found[1])).unwrap(),
        "Mustermann neu"
    );
    assert_eq!(
        rebuilt.unmask_bytes(found[0].as_bytes()).unwrap(),
        b"Mustermann"
    );
    // Another session (another handle, as another `se mcp` process) holds
    // none of them and refuses the input.
    let other = open(dir.path()).active().unwrap();
    assert_eq!(
        other.unmask(found[0]),
        Err(UnmaskError::Random(found[0].to_string()))
    );
    // Nothing of it reaches a table, the store or its folder.
    assert!(store.placeholders().unwrap().is_empty());
    assert_eq!(store.lists().unwrap()[0].assigned_values, 0);
    for file in std::fs::read_dir(dir.path().join("masks")).unwrap() {
        let bytes = std::fs::read(file.unwrap().path()).unwrap();
        for token in found.iter().chain(tokens(&again).iter()) {
            let digits = &token["⟦#".len()..token.len() - '⟧'.len_utf8()];
            assert!(
                !bytes.windows(digits.len()).any(|w| w == digits.as_bytes()),
                "{token}"
            );
        }
    }
}

#[test]
fn masks_placeholder_task_random_off_keeps_fixed_placeholders_and_rights() {
    let dir = fresh();
    let store = open(dir.path());
    let list = store.create_list(Actor::Gui, "Kunden").unwrap();
    store
        .add_entries(
            Actor::Gui,
            list,
            vec![
                NewEntry::literal("Mustermann")
                    .with_label("Name")
                    .with_random(RandomMode::Off),
                NewEntry::literal("Geheim").with_label("Akte"),
            ],
        )
        .unwrap();
    let masked = store
        .active()
        .unwrap()
        .mask("Mustermann Geheim")
        .into_string();
    assert!(masked.starts_with("⟦Name-1⟧ ⟦#"), "{masked}");
    let summary = &store.lists().unwrap()[0];
    let settings: Vec<_> = summary
        .entry_random
        .iter()
        .map(|entry| (entry.setting, entry.random))
        .collect();
    assert_eq!(
        settings,
        [(RandomMode::Off, false), (RandomMode::Default, true)]
    );
    // Turning random placeholders off weakens: only the confirmed user.
    let entry = summary.entries[1].id;
    let off = crate::masks::EntryUpdate {
        random: Some(RandomMode::Off),
        ..Default::default()
    };
    for actor in [Actor::Agent, Actor::Cli, Actor::Gui] {
        assert!(matches!(
            store.update_entry(actor, list, entry, off.clone()),
            Err(MaskError::NotAllowed(_))
        ));
        assert!(matches!(
            store.set_random_default(actor, false),
            Err(MaskError::NotAllowed(_))
        ));
    }
    // An agent cannot add an entry with fixed placeholders either.
    assert!(store
        .add_entries(
            Actor::Agent,
            list,
            vec![NewEntry::literal("Neu").with_random(RandomMode::Off)]
        )
        .is_err());
    store
        .set_random_default(Actor::VerifiedUser, false)
        .unwrap();
    assert!(!store.random_default().unwrap());
    let masked = store.active().unwrap().mask("Geheim").into_string();
    assert_eq!(masked, "⟦Akte-1⟧");
    // Turning it on strengthens: every actor, the agent included.
    let first = summary.entries[0].id;
    let on = crate::masks::EntryUpdate {
        random: Some(RandomMode::On),
        ..Default::default()
    };
    store.update_entry(Actor::Agent, list, first, on).unwrap();
    store.set_random_default(Actor::Agent, true).unwrap();
    let masked = store
        .active()
        .unwrap()
        .mask("Mustermann Geheim")
        .into_string();
    assert_eq!(tokens(&masked).len(), 2, "{masked}");
}
