//! The Codex user hooks in `config.toml`: one `[[hooks.PreToolUse]]` group
//! (mask list lockdown) plus, for Project Sync (plan 2026-12-08 C6
//! „Installation“), one `[[hooks.PostToolUse]]` group of `apply_patch` and
//! one `[[hooks.Stop]]` group without matcher, each running `se hook codex`,
//! with its `[hooks.state."<key>"] trusted_hash`, because Codex skips a
//! non-managed hook until its exact definition is trusted (CX-src
//! `hooks/src/engine/discovery.rs`; docs/refs/agenten-sperre-elevation-2026-11-28.md
//! §2.1) and the user does no manual steps. Only a group se recorded (by
//! fingerprint) or a group that runs `… hook codex` is ever replaced or
//! removed; every other hook, state entry, comment and table stays.
//!
//! The ownership record keeps the `PreToolUse` group's `fingerprint`,
//! `state_key` and `trusted_hash` at its top level (as before Project Sync)
//! and those of the other groups below their event label.
#[cfg(test)]
#[path = "codex_hooks_tests.rs"]
mod codex_hooks_tests;
use crate::cli::hook::hook_install::{self, CodexEvent};
use serde_json::{json, Value};
use std::path::Path;
use toml_edit::{ArrayOfTables, DocumentMut, Item, Table};

fn hooks_table(doc: &mut DocumentMut) -> Result<&mut Table, String> {
    if doc.get("hooks").is_none() {
        let mut table = Table::new();
        table.set_implicit(true);
        doc["hooks"] = Item::Table(table);
    }
    doc["hooks"]
        .as_table_mut()
        .ok_or_else(|| "integration_conflict: Codex `hooks` is not a table".to_string())
}

/// What se recorded for the group of `event`.
fn recorded(owner: Option<&Value>, event: CodexEvent) -> Option<&Value> {
    let hook = owner?.get("hook")?;
    match event {
        CodexEvent::PreToolUse => Some(hook),
        _ => hook.get(event.label()),
    }
}

fn recorded_text<'a>(owner: Option<&'a Value>, event: CodexEvent, key: &str) -> Option<&'a str> {
    recorded(owner, event)?.get(key)?.as_str()
}

/// The command Codex runs on this platform.
fn effective_command(executable: &Path) -> String {
    let (command, command_windows) = hook_install::codex_commands(executable);
    if cfg!(windows) {
        command_windows
    } else {
        command
    }
}

fn owned_index(
    groups: &ArrayOfTables,
    owner: Option<&Value>,
    event: CodexEvent,
    executable: &Path,
) -> Option<usize> {
    let recorded = recorded_text(owner, event, "fingerprint");
    let (command, _) = hook_install::codex_commands(executable);
    groups.iter().position(|group| {
        let fingerprint = hook_install::codex_group_fingerprint(group);
        (recorded.is_some() && fingerprint.as_deref() == recorded)
            || (hook_install::is_se_codex_group(group)
                && hook_install::codex_group_command(group) == Some(command.as_str()))
    })
}

/// Adds or updates the se groups and their trust entries; returns the
/// ownership record kept in the Codex owner file. `doc` is unchanged on an
/// error.
pub(super) fn apply(
    doc: &mut DocumentMut,
    config: &Path,
    executable: &Path,
    owner: Option<&Value>,
) -> Result<Value, String> {
    let program = hook_install::hook_program(executable);
    let executable = program.as_path();
    let effective = effective_command(executable);
    let mut staged = doc.clone();
    let hooks = hooks_table(&mut staged)?;
    let mut record = json!({});
    let mut others = Vec::new();
    for event in CodexEvent::ALL {
        let trusted_hash = hook_install::codex_trust_hash(event, event.matcher(), &effective);
        let entry = apply_event(hooks, config, executable, owner, event, &trusted_hash)?;
        if event == CodexEvent::PreToolUse {
            record = entry;
        } else {
            others.push((event.label(), entry));
        }
    }
    for (label, entry) in others {
        record[label] = entry;
    }
    *doc = staged;
    Ok(record)
}

/// Adds or replaces the se group of `event` and its trust entry.
fn apply_event(
    hooks: &mut Table,
    config: &Path,
    executable: &Path,
    owner: Option<&Value>,
    event: CodexEvent,
    trusted_hash: &str,
) -> Result<Value, String> {
    let table = event.table();
    if hooks.get(table).is_none() {
        hooks.insert(table, Item::ArrayOfTables(ArrayOfTables::new()));
    }
    let groups = hooks[table].as_array_of_tables_mut().ok_or_else(|| {
        format!("integration_conflict: Codex `hooks.{table}` is not an array of tables")
    })?;
    let group = hook_install::codex_group(executable, event);
    let fingerprint = hook_install::codex_group_fingerprint(&group)
        .ok_or("integration_codex_hook_fingerprint_failed")?;
    let index = match owned_index(groups, owner, event, executable) {
        Some(index) => {
            if let Some(slot) = groups.get_mut(index) {
                *slot = group;
            }
            index
        }
        None => {
            groups.push(group);
            groups.len() - 1
        }
    };
    let key = hook_install::codex_state_key(config, event, index);
    if hooks.get("state").is_none() {
        let mut state = Table::new();
        state.set_implicit(true);
        hooks.insert("state", Item::Table(state));
    }
    let state = hooks["state"]
        .as_table_mut()
        .ok_or("integration_conflict: Codex `hooks.state` is not a table")?;
    // A moved group leaves the trust entry se wrote for its old position.
    if let Some(old) = recorded_text(owner, event, "state_key") {
        let recorded = recorded_text(owner, event, "trusted_hash");
        if old != key && state_trusted(state, old) == recorded {
            remove_trust(state, old);
        }
    }
    if state.get(&key).is_none() {
        state.insert(&key, Item::Table(Table::new()));
    }
    let entry = state[key.as_str()]
        .as_table_mut()
        .ok_or("integration_conflict: Codex hook state entry is not a table")?;
    entry.insert("trusted_hash", toml_edit::value(trusted_hash));
    Ok(json!({"fingerprint":fingerprint,"state_key":key,"trusted_hash":trusted_hash}))
}

fn state_trusted<'a>(state: &'a Table, key: &str) -> Option<&'a str> {
    state.get(key)?.get("trusted_hash")?.as_str()
}

fn remove_trust(state: &mut Table, key: &str) {
    let Some(entry) = state.get_mut(key).and_then(Item::as_table_mut) else {
        return;
    };
    entry.remove("trusted_hash");
    if entry.is_empty() {
        state.remove(key);
    }
}

/// Removes the se groups and the trust entries se wrote; `true` when `doc`
/// changed.
pub(super) fn remove(doc: &mut DocumentMut, owner: Option<&Value>) -> bool {
    let Some(hooks) = doc.get_mut("hooks").and_then(Item::as_table_mut) else {
        return false;
    };
    let mut changed = false;
    for event in CodexEvent::ALL {
        let recorded = recorded_text(owner, event, "fingerprint");
        let table = event.table();
        let Some(groups) = hooks.get_mut(table).and_then(Item::as_array_of_tables_mut) else {
            continue;
        };
        let before = groups.len();
        groups.retain(|group| {
            let fingerprint = hook_install::codex_group_fingerprint(group);
            !((recorded.is_some() && fingerprint.as_deref() == recorded)
                || hook_install::is_se_codex_group(group))
        });
        changed |= groups.len() != before;
        if groups.is_empty() {
            hooks.remove(table);
        }
    }
    if let Some(state) = hooks.get_mut("state").and_then(Item::as_table_mut) {
        for event in CodexEvent::ALL {
            let (Some(key), Some(recorded)) = (
                recorded_text(owner, event, "state_key"),
                recorded_text(owner, event, "trusted_hash"),
            ) else {
                continue;
            };
            if state_trusted(state, key) == Some(recorded) {
                remove_trust(state, key);
                changed = true;
            }
        }
        if state.is_empty() {
            hooks.remove("state");
        }
    }
    if hooks.is_empty() {
        doc.remove("hooks");
    }
    changed
}

/// Hook part of `se plugin status` for Codex: `present` when the
/// `PreToolUse` group exists; `current` and `trusted` only when every se
/// group (`PreToolUse`, `PostToolUse`, `Stop`) is current and trusted.
pub(super) fn status(doc: &DocumentMut, config: &Path, executable: &Path) -> Value {
    let program = hook_install::hook_program(executable);
    let executable = program.as_path();
    let effective = effective_command(executable);
    let state = doc
        .get("hooks")
        .and_then(|hooks| hooks.get("state"))
        .and_then(Item::as_table);
    let mut present = false;
    let mut current = true;
    let mut trusted = true;
    for event in CodexEvent::ALL {
        let groups = doc
            .get("hooks")
            .and_then(|hooks| hooks.get(event.table()))
            .and_then(Item::as_array_of_tables);
        let Some((index, group)) = groups.and_then(|groups| {
            groups
                .iter()
                .enumerate()
                .find(|(_, group)| hook_install::is_se_codex_group(group))
        }) else {
            current = false;
            trusted = false;
            continue;
        };
        present |= event == CodexEvent::PreToolUse;
        let wanted = hook_install::codex_group(executable, event);
        current &= hook_install::codex_group_fingerprint(group)
            == hook_install::codex_group_fingerprint(&wanted);
        let key = hook_install::codex_state_key(config, event, index);
        let hash = hook_install::codex_trust_hash(event, event.matcher(), &effective);
        trusted &= state.and_then(|state| state_trusted(state, &key)) == Some(hash.as_str());
    }
    if !present {
        return json!({"present":false});
    }
    json!({"present":true,"current":current,"trusted":trusted})
}

#[cfg(test)]
mod event_tests {
    //! Project Sync groups in the Codex user config (plan 2026-12-08 C6
    //! „Installation“, M7).
    use super::{apply, remove, status};
    use crate::cli::hook::hook_install::{self, CodexEvent};
    use std::path::Path;
    use toml_edit::DocumentMut;

    #[test]
    fn project_sync_task_codex_user_hooks_stop_and_post_tool_use() {
        let config = Path::new("/home/u/.codex/config.toml");
        let launcher = Path::new("/opt/se/se");
        let user = concat!(
            "[[hooks.Stop]]\n\n[[hooks.Stop.hooks]]\n",
            "type = \"command\"\ncommand = \"my-stop\"\n"
        );
        let mut doc: DocumentMut = user.parse().unwrap();
        let record = apply(&mut doc, config, launcher, None).unwrap();
        let effective = super::effective_command(launcher);
        let stop = doc["hooks"]["Stop"].as_array_of_tables().unwrap();
        assert_eq!(stop.len(), 2);
        let own_stop = stop.get(1).unwrap();
        assert!(own_stop.get("matcher").is_none());
        assert!(hook_install::is_se_codex_group(own_stop));
        let post = doc["hooks"]["PostToolUse"].as_array_of_tables().unwrap();
        assert_eq!(
            post.get(0).unwrap()["matcher"].as_str(),
            Some("apply_patch")
        );
        let stop_key = "/home/u/.codex/config.toml:stop:1:0";
        let post_key = "/home/u/.codex/config.toml:post_tool_use:0:0";
        assert_eq!(record["stop"]["state_key"], stop_key);
        assert_eq!(record["post_tool_use"]["state_key"], post_key);
        assert_eq!(
            record["state_key"],
            "/home/u/.codex/config.toml:pre_tool_use:0:0"
        );
        let stop_hash = hook_install::codex_trust_hash(CodexEvent::Stop, None, &effective);
        let post_hash = hook_install::codex_trust_hash(
            CodexEvent::PostToolUse,
            Some("apply_patch"),
            &effective,
        );
        assert_eq!(
            doc["hooks"]["state"][stop_key]["trusted_hash"].as_str(),
            Some(stop_hash.as_str())
        );
        assert_eq!(
            doc["hooks"]["state"][post_key]["trusted_hash"].as_str(),
            Some(post_hash.as_str())
        );
        assert_ne!(stop_hash, post_hash);
        let state = status(&doc, config, launcher);
        assert_eq!(state["current"], true);
        assert_eq!(state["trusted"], true);
        let owner = serde_json::json!({ "hook": record });
        assert!(remove(&mut doc, Some(&owner)));
        let removed = doc.to_string();
        assert!(!removed.contains("hook codex"), "{removed}");
        assert!(removed.contains("my-stop"), "{removed}");
        assert!(!removed.contains(stop_key), "{removed}");
        assert!(!removed.contains(post_key), "{removed}");
        assert!(!removed.contains("PostToolUse"), "{removed}");
    }
}
