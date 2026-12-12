//! Edits from a counterpart by key (plan C5 „Bearbeiten“, Tor 1 B-10): only
//! the changed `serialize_kv` keys travel, each with the value it was based
//! on; the coordinator applies them to its current setup all or nothing.
use std::collections::BTreeMap;

use super::edit_rule::required_rights;
use super::invert::view_from;
use super::types::{KeyChange, Rights, Side};
use crate::syncjobs::persistence_codec::{parse_kv_checked, parse_kv_fields, serialize_kv};
use crate::syncjobs::SyncJob;

/// Keys written once per entry; their value here is the entries joined
/// with `\n`, and an empty list writes no line.
const LIST_KEYS: [&str; 3] = ["ignore", "keep", "fixed"];
/// Keys `serialize_kv` writes only when set or in one of two forms (a side
/// as `source` or `source_json`).
const OPTIONAL_KEYS: [&str; 8] = [
    "source",
    "target",
    "project",
    "kind",
    "vault_site_a",
    "vault_site_b",
    "source_json",
    "target_json",
];

/// Who edits what, for the checks and their texts.
pub struct EditContext<'a> {
    /// The side of the setup that is not the editing device's.
    pub other: Side,
    /// The editing device's right on `other` (`rights(G, O)`, C5).
    pub rights: Rights,
    pub coordinator: &'a str,
    pub partner: &'a str,
    pub other_display: &'a str,
    pub base_seq: u64,
}

fn is_list_key(key: &str) -> bool {
    LIST_KEYS.contains(&key)
}

/// The values of a `serialize_kv` text by key, read like
/// `parse_kv_fields`: the last line of a key wins, list keys collect their
/// non-empty lines.
pub fn key_values(text: &str) -> BTreeMap<String, String> {
    let mut out: BTreeMap<String, String> = BTreeMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        if !is_list_key(key) {
            out.insert(key.to_string(), value.to_string());
            continue;
        }
        if value.is_empty() {
            continue;
        }
        match out.get_mut(key) {
            Some(joined) => {
                joined.push('\n');
                joined.push_str(value);
            }
            None => {
                out.insert(key.to_string(), value.to_string());
            }
        }
    }
    out
}

/// The changes from `base` (the settings of the record) to `edited` (the
/// edited view inverted back and serialized on the counterpart). Only keys
/// of `base` and list keys count: a key the editing version does not write
/// is no change, so an older version never resets a newer field, and a key
/// the coordinator did not announce is unknown to it. A list key without a
/// line in `edited` became empty.
pub fn changes_between(base: &str, edited: &str) -> Vec<KeyChange> {
    let base = key_values(base);
    let edited = key_values(edited);
    let mut changes = Vec::new();
    for (key, to) in &edited {
        let from = match base.get(key) {
            Some(from) => from.clone(),
            None if is_list_key(key) => String::new(),
            None => continue,
        };
        if &from != to {
            changes.push(KeyChange {
                key: key.clone(),
                from,
                to: to.clone(),
            });
        }
    }
    for key in LIST_KEYS {
        if let (Some(from), None) = (base.get(key), edited.get(key)) {
            changes.push(KeyChange {
                key: key.to_string(),
                from: from.clone(),
                to: String::new(),
            });
        }
    }
    changes
}

/// The setup of a counterpart as its device sees it (own side A), read
/// from the announced settings without the setup checks: its sides are
/// displays, not places (C3).
pub fn parse_view(settings: &str, own_side: Side) -> Result<SyncJob, String> {
    parse_kv_fields(settings).map(|job| view_from(&job, own_side))
}

/// The changes of an edited view (from `parse_view`) against the announced
/// settings, in the coordinator's view (C5 „Bearbeiten“).
pub fn edit_changes(settings: &str, own_side: Side, edited_view: &SyncJob) -> Vec<KeyChange> {
    changes_between(settings, &serialize_kv(&view_from(edited_view, own_side)))
}

/// `cur` with `changes` applied, checked against the values they were based
/// on, the setup rules and R-SEC (C5). Every refusal names the field.
pub fn apply_edit(
    cur: &SyncJob,
    changes: &[KeyChange],
    ctx: &EditContext<'_>,
) -> Result<SyncJob, String> {
    if changes.is_empty() {
        return Ok(cur.clone());
    }
    let text = serialize_kv(cur);
    let values = key_values(&text);
    for (index, change) in changes.iter().enumerate() {
        let key = change.key.as_str();
        let known = values.contains_key(key) || is_list_key(key) || OPTIONAL_KEYS.contains(&key);
        if !known {
            return Err(format!("{key} kennt {} nicht", ctx.coordinator));
        }
        if changes[..index]
            .iter()
            .any(|earlier| earlier.key == change.key)
        {
            return Err(format!("{key}: doppelt genannt"));
        }
        let now = values.get(key).map(String::as_str).unwrap_or("");
        if now != change.from.trim() {
            return Err(format!(
                "{key} wurde inzwischen auf {} geändert (Stand {})",
                ctx.coordinator, ctx.base_seq
            ));
        }
        if change.to.contains(['\r', '\t', '\0']) || (!is_list_key(key) && change.to.contains('\n'))
        {
            return Err(format!("{key}: ungültiger Wert"));
        }
    }
    let mut body: String = text
        .lines()
        .filter(|line| {
            let key = line.split_once('=').map_or("", |(key, _)| key.trim());
            !changes.iter().any(|change| change.key == key)
        })
        .map(|line| format!("{line}\n"))
        .collect();
    for change in changes {
        if is_list_key(&change.key) {
            for value in change
                .to
                .split('\n')
                .filter(|value| !value.trim().is_empty())
            {
                body.push_str(&format!("{}={}\n", change.key, value.trim()));
            }
        } else {
            body.push_str(&format!("{}={}\n", change.key, change.to.trim()));
        }
    }
    let new = parse_kv_checked(&body)?;
    let need = required_rights(cur, &new, ctx.other)
        .map_err(|field| format!("{field}: nur auf {} änderbar", ctx.coordinator))?;
    if need.rights > ctx.rights {
        let right = match need.rights {
            Rights::Write => "Schreibrecht",
            _ => "Leserecht",
        };
        return Err(format!(
            "{}: braucht {right} von {} auf {}",
            need.field.unwrap_or("Einstellung"),
            ctx.partner,
            ctx.other_display
        ));
    }
    Ok(new)
}
