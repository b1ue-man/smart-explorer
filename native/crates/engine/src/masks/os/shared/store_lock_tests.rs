//! The lock rules in `state.json` (plan D3): written for the hook without
//! entry values, read without the key, an older `state.json` without rules
//! and a changed one fail closed as `Unknown`.
use std::path::Path;

use super::side::{self, Side};
use super::store::{MaskStore, STATE_FILE};
use super::store_lock::lock_state_in;
use crate::masks::core::lock_rules::{LockState, ScopeMode};
use crate::masks::core::model::{Actor, LockdownState, NewEntry};

const KEY: [u8; 32] = [5; 32];

fn fresh() -> (tempfile::TempDir, MaskStore) {
    let dir = tempfile::tempdir().unwrap();
    side::forget(&dir.path().join("masks"));
    let store = MaskStore::open_at(dir.path().join("masks"), KEY).unwrap();
    (dir, store)
}

fn state_path(store: &MaskStore) -> std::path::PathBuf {
    store.dir().join(STATE_FILE)
}

fn rules_of(store: &MaskStore) -> crate::masks::core::lock_rules::LockRules {
    match store.lock_state() {
        LockState::Rules(rules) => rules,
        other => panic!("expected rules, got {other:?}"),
    }
}

#[test]
fn masks_scope_task_state_carries_rules_without_values() {
    let (_dir, store) = fresh();
    assert!(matches!(store.lock_state(), LockState::Off));
    let list = store.create_list(Actor::Cli, "Akten").unwrap();
    store
        .add_entries(Actor::Cli, list, vec![NewEntry::literal("Mustermann")])
        .unwrap();
    // An Allow list without rules locks nothing.
    assert!(matches!(store.lock_state(), LockState::Off));
    store.add_scope(Actor::Cli, list, "/srv/akten").unwrap();
    store.add_scope(Actor::Cli, list, "@nas:/srv/fern").unwrap();
    store
        .add_scope_pattern(Actor::Cli, list, r"\.geheim$")
        .unwrap();
    assert_eq!(store.lockdown_state(), LockdownState::On);
    let rules = rules_of(&store);
    assert!(rules.locks(Path::new("/srv/akten/a.txt")));
    assert!(rules.locks(Path::new("/tmp/x.geheim")));
    // The remote rule stays stored but does not act on local paths.
    assert!(!rules.locks(Path::new("/srv/fern")));
    let state = std::fs::read_to_string(state_path(&store)).unwrap();
    assert!(state.contains("/srv/akten"), "{state}");
    assert!(
        !state.contains("Mustermann") && !state.contains("@nas"),
        "{state}"
    );
    // A Deny list without rules: everything locked; disabled: off again.
    let other = store.create_list(Actor::Cli, "Alles").unwrap();
    store
        .set_scope_mode(Actor::Cli, other, ScopeMode::Deny)
        .unwrap();
    assert!(rules_of(&store).locks(Path::new("/home/user/x")));
    store
        .set_enabled(Actor::VerifiedUser, other, false)
        .unwrap();
    store.set_enabled(Actor::VerifiedUser, list, false).unwrap();
    assert!(matches!(store.lock_state(), LockState::Off));
    assert_eq!(store.lockdown_state(), LockdownState::Off);
}

#[test]
fn masks_scope_task_old_or_changed_state_is_unknown() {
    let (_dir, store) = fresh();
    let list = store.create_list(Actor::Cli, "Akten").unwrap();
    store.add_scope(Actor::Cli, list, "/srv/akten").unwrap();
    let dir = store.dir().to_path_buf();
    let memory = Side::Memory(dir.clone());
    // The state of an older se: lockdown without rules.
    std::fs::write(
        state_path(&store),
        br#"{"format":1,"generation":3,"config_generation":2,"lockdown":true}"#,
    )
    .unwrap();
    assert_eq!(store.lockdown_state(), LockdownState::On);
    assert!(matches!(store.lock_state(), LockState::Unknown));
    // An older state that says off: still readable, the side flag keeps the
    // lockdown on, so the rules are unknown.
    std::fs::write(
        state_path(&store),
        br#"{"format":1,"generation":3,"config_generation":2,"lockdown":false}"#,
    )
    .unwrap();
    assert_eq!(store.lockdown_state(), LockdownState::On);
    assert!(matches!(
        lock_state_in(&dir, &memory, false),
        LockState::Unknown
    ));
    // Rules removed by hand while the lockdown is on.
    std::fs::write(
        state_path(&store),
        br#"{"format":1,"generation":3,"config_generation":2,"lockdown":true,"lists":[]}"#,
    )
    .unwrap();
    assert!(matches!(store.lock_state(), LockState::Unknown));
    // A regex that does not compile.
    std::fs::write(
        state_path(&store),
        br#"{"format":1,"generation":3,"config_generation":2,"lockdown":true,"lists":[{"mode":"allow","paths":[],"patterns":["(x"]}]}"#,
    )
    .unwrap();
    assert!(matches!(store.lock_state(), LockState::Unknown));
    // Damaged file.
    std::fs::write(state_path(&store), b"{").unwrap();
    assert!(matches!(store.lock_state(), LockState::Unknown));
    // The next change writes the rules again.
    store.add_scope(Actor::Cli, list, "/srv/zwei").unwrap();
    let rules = rules_of(&store);
    assert!(rules.locks(Path::new("/srv/akten/x")));
    assert!(rules.locks(Path::new("/srv/zwei")));
    // Windows hosts compare without case (the adapter passes the rule).
    match lock_state_in(&dir, &memory, true) {
        LockState::Rules(rules) => assert!(rules.locks(Path::new("/SRV/Akten/x"))),
        other => panic!("{other:?}"),
    }
}

#[test]
fn masks_scope_task_store_without_new_fields_reads_as_allow() {
    // A sealed document of an older se has no `scope_mode` and no
    // `scope_patterns`: its lists read as mode Allow without regex rules.
    let json = r#"{"id":1,"name":"Alt","enabled":true,"locked":false,"scopes":["/srv/alt"],"entries":[],"assigned":[]}"#;
    let list: crate::masks::core::doc::ListDoc = serde_json::from_str(json).unwrap();
    assert_eq!(list.scope_mode, ScopeMode::Allow);
    assert!(list.scope_patterns.is_empty());
    assert!(list.locks_something());
    let old_state = br#"{"format":1,"generation":1,"config_generation":1,"lockdown":false}"#;
    let state = crate::masks::core::doc::StateDoc::decode(old_state).unwrap();
    assert!(state.lists.is_none());
}
