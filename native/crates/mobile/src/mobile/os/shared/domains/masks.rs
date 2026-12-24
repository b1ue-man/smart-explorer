//! `masks.*`: named sensitive-data mask lists (`crate::masks::MaskStore`) on
//! Android (`R2-4-018` #6): `masks.list`, `masks.save`, `masks.delete`.
use serde_json::{json, Value};

use super::args::{invalid, opt_bool, opt_i64, opt_str};
use crate::masks::{
    Actor, EntryId, EntryKind, EntrySummary, ListId, ListSummary, MaskError, MaskStore, NewEntry,
    RandomMode, ScopeMode, Tolerance,
};
use crate::mobile::ApiError;

pub(super) fn handle(method: &str, args: &Value) -> Option<Result<Value, ApiError>> {
    if !matches!(method, "masks.list" | "masks.save" | "masks.delete") {
        return None;
    }
    Some(
        MaskStore::open_default()
            .map_err(mask_error)
            .and_then(|store| handle_with_store(&store, method, args)),
    )
}

fn handle_with_store(
    store: &MaskStore,
    method: &str,
    args: &Value,
) -> Result<Value, ApiError> {
    match method {
        "masks.list" => list_in(store, args),
        "masks.save" => save_in(store, args),
        "masks.delete" => delete_in(store, args),
        _ => Err(invalid("Unbekannte Masken-Methode.")),
    }
}

fn list_in(store: &MaskStore, args: &Value) -> Result<Value, ApiError> {
    let include_values = opt_bool(args, "includeValues", false);
    let summaries = store.lists().map_err(mask_error)?;
    let mut out = Vec::with_capacity(summaries.len());
    for summary in &summaries {
        out.push(list_json(store, summary, include_values)?);
    }
    Ok(Value::Array(out))
}

fn actor_for(args: &Value, input: Option<&Value>) -> Actor {
    if opt_bool(args, "verifiedUser", false)
        || input.is_some_and(|obj| opt_bool(obj, "verifiedUser", false))
    {
        Actor::VerifiedUser
    } else {
        Actor::Gui
    }
}

fn save_in(store: &MaskStore, args: &Value) -> Result<Value, ApiError> {
    let input = args.get("list").unwrap_or(args);
    if !input.is_object() {
        return Err(invalid("Parameter „list“ muss ein Objekt sein."));
    }
    let actor = actor_for(args, Some(input));
    let name = opt_str(input, "name").unwrap_or("").trim();
    let list_id = if let Some(raw_id) = opt_u64(input, "id")? {
        let id = ListId(raw_id);
        let exists = store
            .lists()
            .map_err(mask_error)?
            .iter()
            .any(|item| item.id == id);
        if !exists {
            return Err(mask_error(MaskError::NoSuchList(id)));
        }
        id
    } else {
        if name.is_empty() {
            return Err(invalid("Name der Maskenliste fehlt."));
        }
        match store.find_list(name).map_err(mask_error)? {
            Some(existing) => existing,
            None => store.create_list(actor, name).map_err(mask_error)?,
        }
    };

    if let Some(enabled) = optional_bool(input, "enabled")? {
        store
            .set_enabled(actor, list_id, enabled)
            .map_err(mask_error)?;
    }
    if let Some(mode_text) = opt_str(input, "scopeMode") {
        let mode = parse_scope_mode(mode_text)?;
        store
            .set_scope_mode(actor, list_id, mode)
            .map_err(mask_error)?;
    }
    if input.get("scopes").is_some_and(|v| !v.is_null()) {
        let desired = super::args::string_list(input, "scopes")?;
        let current = find_summary(store, list_id)?;
        for existing in &current.scopes {
            if !desired.iter().any(|item| item == existing) {
                store
                    .remove_scope(actor, list_id, existing)
                    .map_err(mask_error)?;
            }
        }
        let refreshed = find_summary(store, list_id)?;
        for scope in &desired {
            if !refreshed.scopes.iter().any(|item| item == scope) {
                store
                    .add_scope(actor, list_id, scope)
                    .map_err(mask_error)?;
            }
        }
    }
    if input.get("scopePatterns").is_some_and(|v| !v.is_null()) {
        let desired = super::args::string_list(input, "scopePatterns")?;
        let current = find_summary(store, list_id)?;
        for existing in &current.scope_patterns {
            if !desired.iter().any(|item| item == existing) {
                store
                    .remove_scope_pattern(actor, list_id, existing)
                    .map_err(mask_error)?;
            }
        }
        let refreshed = find_summary(store, list_id)?;
        for pattern in &desired {
            if !refreshed.scope_patterns.iter().any(|item| item == pattern) {
                store
                    .add_scope_pattern(actor, list_id, pattern)
                    .map_err(mask_error)?;
            }
        }
    }
    if let Some(remove_ids) = input.get("removeEntryIds").filter(|v| !v.is_null()) {
        let array = remove_ids
            .as_array()
            .ok_or_else(|| invalid("removeEntryIds muss eine Liste sein."))?;
        for item in array {
            let raw = item
                .as_u64()
                .ok_or_else(|| invalid("removeEntryIds enthält eine ungültige ID."))?;
            store
                .remove_entry(actor, list_id, EntryId(raw))
                .map_err(mask_error)?;
        }
    }
    if let Some(add_raw) = input.get("addEntries").filter(|v| !v.is_null()) {
        let array = add_raw
            .as_array()
            .ok_or_else(|| invalid("addEntries muss eine Liste sein."))?;
        if !array.is_empty() {
            let mut entries = Vec::with_capacity(array.len());
            for item in array {
                entries.push(parse_new_entry(item)?);
            }
            store
                .add_entries(actor, list_id, entries)
                .map_err(mask_error)?;
        }
    }
    if let Some(locked) = optional_bool(input, "locked")? {
        let current = find_summary(store, list_id)?;
        if current.locked != locked {
            store
                .set_locked(actor, list_id, locked)
                .map_err(mask_error)?;
        }
    }

    let updated = find_summary(store, list_id)?;
    list_json(store, &updated, false)
}

fn delete_in(store: &MaskStore, args: &Value) -> Result<Value, ApiError> {
    let actor = actor_for(args, None);
    let list_id = if let Some(raw_id) = opt_u64(args, "id")? {
        ListId(raw_id)
    } else if let Some(name) = opt_str(args, "name").map(str::trim).filter(|s| !s.is_empty()) {
        store
            .find_list(name)
            .map_err(mask_error)?
            .ok_or_else(|| ApiError::not_found("Maskenliste nicht gefunden."))?
    } else {
        return Err(invalid("Parameter „id“ oder „name“ fehlt."));
    };
    store
        .delete_list(actor, list_id)
        .map_err(mask_error)?;
    Ok(json!({}))
}

fn find_summary(store: &MaskStore, id: ListId) -> Result<ListSummary, ApiError> {
    store
        .lists()
        .map_err(mask_error)?
        .into_iter()
        .find(|summary| summary.id == id)
        .ok_or_else(|| mask_error(MaskError::NoSuchList(id)))
}

fn list_json(
    store: &MaskStore,
    summary: &ListSummary,
    include_values: bool,
) -> Result<Value, ApiError> {
    let entries: Vec<Value> = if include_values && !summary.locked {
        store
            .reveal(Actor::Gui, summary.id)
            .map_err(mask_error)?
            .into_iter()
            .map(|item| entry_json(&item.entry, item.random, Some(&item.value)))
            .collect()
    } else {
        summary
            .entries
            .iter()
            .map(|entry| {
                let random = summary
                    .entry_random
                    .iter()
                    .find(|r| r.entry == entry.id)
                    .map(|r| r.setting)
                    .unwrap_or(RandomMode::Default);
                entry_json(entry, random, None)
            })
            .collect()
    };
    Ok(json!({
        "id": summary.id.0,
        "name": summary.name,
        "enabled": summary.enabled,
        "locked": summary.locked,
        "scopeMode": scope_mode_str(summary.scope_mode),
        "scopes": summary.scopes,
        "scopePatterns": summary.scope_patterns,
        "entries": entries,
        "assignedValues": summary.assigned_values,
    }))
}

fn entry_json(entry: &EntrySummary, random: RandomMode, value: Option<&str>) -> Value {
    json!({
        "id": entry.id.0,
        "kind": entry_kind_str(entry.kind),
        "label": entry.label,
        "caseSensitive": entry.case_sensitive,
        "wholeWord": entry.whole_word,
        "tolerance": tolerance_json(&entry.tolerance),
        "random": random_mode_str(random),
        "value": value,
    })
}

fn parse_new_entry(item: &Value) -> Result<NewEntry, ApiError> {
    if !item.is_object() {
        return Err(invalid("Maskeneintrag muss ein Objekt sein."));
    }
    let kind_raw = opt_str(item, "kind").unwrap_or("literal");
    let kind = EntryKind::parse(kind_raw)
        .ok_or_else(|| invalid(format!("Unbekannter Maskentyp: {kind_raw}")))?;
    let value = opt_str(item, "value")
        .ok_or_else(|| invalid("Maskeneintrag benötigt „value“."))?
        .to_string();
    let label = opt_str(item, "label")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let case_sensitive = opt_bool(item, "caseSensitive", false);
    let whole_word = opt_bool(item, "wholeWord", false);
    let tolerance = match item.get("tolerance") {
        None | Some(Value::Null) => Tolerance::Off,
        Some(tol) => parse_tolerance(tol)?,
    };
    let random = match opt_str(item, "random") {
        None => RandomMode::Default,
        Some(text) => parse_random_mode(text)?,
    };
    Ok(NewEntry {
        kind,
        value,
        label,
        case_sensitive,
        whole_word,
        tolerance,
        random,
    })
}

fn parse_tolerance(value: &Value) -> Result<Tolerance, ApiError> {
    let level = value
        .as_str()
        .or_else(|| opt_str(value, "level"))
        .unwrap_or("off");
    match level {
        "off" => Ok(Tolerance::Off),
        "low" => Ok(Tolerance::Low),
        "medium" => Ok(Tolerance::Medium),
        "high" => Ok(Tolerance::High),
        "custom" => {
            let trim = u32::try_from(opt_i64(value, "trim").unwrap_or(0))
                .map_err(|_| invalid("tolerance.trim muss >= 0 sein."))?;
            let raw_inner = opt_i64(value, "innerTenths")
                .or_else(|| opt_i64(value, "inner_tenths"))
                .unwrap_or(0);
            let inner_tenths = u32::try_from(raw_inner)
                .map_err(|_| invalid("tolerance.innerTenths muss >= 0 sein."))?;
            Ok(Tolerance::Custom { trim, inner_tenths })
        }
        other => Err(invalid(format!("Unbekannte Toleranzstufe: {other}"))),
    }
}

fn tolerance_json(tolerance: &Tolerance) -> Value {
    match *tolerance {
        Tolerance::Off => json!({ "level": "off" }),
        Tolerance::Low => json!({ "level": "low" }),
        Tolerance::Medium => json!({ "level": "medium" }),
        Tolerance::High => json!({ "level": "high" }),
        Tolerance::Custom { trim, inner_tenths } => {
            json!({ "level": "custom", "trim": trim, "innerTenths": inner_tenths })
        }
    }
}

fn parse_scope_mode(text: &str) -> Result<ScopeMode, ApiError> {
    match text {
        "allow" => Ok(ScopeMode::Allow),
        "deny" => Ok(ScopeMode::Deny),
        other => Err(invalid(format!("Unbekannter scopeMode: {other}"))),
    }
}

fn scope_mode_str(mode: ScopeMode) -> &'static str {
    match mode {
        ScopeMode::Allow => "allow",
        ScopeMode::Deny => "deny",
    }
}

fn parse_random_mode(text: &str) -> Result<RandomMode, ApiError> {
    match text {
        "default" => Ok(RandomMode::Default),
        "on" => Ok(RandomMode::On),
        "off" => Ok(RandomMode::Off),
        other => Err(invalid(format!("Unbekannter random-Modus: {other}"))),
    }
}

fn random_mode_str(mode: RandomMode) -> &'static str {
    match mode {
        RandomMode::Default => "default",
        RandomMode::On => "on",
        RandomMode::Off => "off",
    }
}

fn entry_kind_str(kind: EntryKind) -> &'static str {
    match kind {
        EntryKind::Literal => "literal",
        EntryKind::Regex => "regex",
        EntryKind::Fuzzy => "fuzzy",
    }
}

fn opt_u64(args: &Value, key: &str) -> Result<Option<u64>, ApiError> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value
            .as_u64()
            .map(Some)
            .ok_or_else(|| invalid(format!("{key} muss eine positive Zahl sein."))),
    }
}

fn optional_bool(args: &Value, key: &str) -> Result<Option<bool>, ApiError> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value
            .as_bool()
            .map(Some)
            .ok_or_else(|| invalid(format!("{key} muss bool sein."))),
    }
}

fn mask_error(error: MaskError) -> ApiError {
    let kind = match &error {
        MaskError::NotAllowed(_) | MaskError::Locked(_) => "permission",
        MaskError::NoSuchList(_) | MaskError::NoSuchEntry(_) | MaskError::NoSuchScope(_) => {
            "not_found"
        }
        MaskError::DuplicateName(_) => "exists",
        MaskError::InvalidEntry(_) | MaskError::InvalidScope(_) | MaskError::InvalidName(_) => {
            "invalid"
        }
        MaskError::Unreadable(_) | MaskError::Io(_) => "internal",
    };
    ApiError::new(kind, error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn review_r2_4_018_masks_list_save_and_delete_round_trip() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = MaskStore::open_at(dir.path(), [0x42; 32]).expect("open mask store");

        let empty = handle_with_store(&store, "masks.list", &json!({})).expect("initial list");
        assert_eq!(empty, json!([]));

        let saved = handle_with_store(
            &store,
            "masks.save",
            &json!({
                "list": {
                    "name": "Kundendaten",
                    "enabled": true,
                    "scopeMode": "allow",
                    "scopePatterns": [".*\\.bak$"],
                    "addEntries": [
                        {
                            "kind": "literal",
                            "value": "Geheimprojekt",
                            "label": "Projektname",
                            "caseSensitive": true,
                            "wholeWord": false,
                            "tolerance": { "level": "low" },
                            "random": "on"
                        }
                    ]
                }
            }),
        )
        .expect("save mask list");

        let id = saved["id"].as_u64().expect("list id");
        assert_eq!(saved["name"], "Kundendaten");
        assert_eq!(saved["enabled"], true);
        assert_eq!(saved["scopeMode"], "allow");
        assert_eq!(saved["scopePatterns"], json!([".*\\.bak$"]));
        assert_eq!(saved["entries"].as_array().map(Vec::len), Some(1));
        assert_eq!(saved["entries"][0]["label"], "Projektname");
        assert_eq!(saved["entries"][0]["random"], "on");
        assert!(saved["entries"][0]["value"].is_null());

        let revealed = handle_with_store(
            &store,
            "masks.list",
            &json!({ "includeValues": true }),
        )
        .expect("list with values");
        assert_eq!(revealed[0]["entries"][0]["value"], "Geheimprojekt");

        let entry_id = saved["entries"][0]["id"].as_u64().expect("entry id");
        let denied = handle_with_store(
            &store,
            "masks.save",
            &json!({ "list": { "id": id, "name": "Kundendaten", "enabled": false } }),
        )
        .unwrap_err();
        assert_eq!(denied.kind, "permission");

        let updated = handle_with_store(
            &store,
            "masks.save",
            &json!({
                "verifiedUser": true,
                "list": {
                    "id": id,
                    "name": "Kundendaten",
                    "enabled": false,
                    "removeEntryIds": [entry_id]
                }
            }),
        )
        .expect("remove entry and disable");
        assert_eq!(updated["enabled"], false);
        assert_eq!(updated["entries"], json!([]));

        handle_with_store(&store, "masks.delete", &json!({ "id": id, "verifiedUser": true }))
            .expect("delete list");
        let after = handle_with_store(&store, "masks.list", &json!({})).expect("list after delete");
        assert_eq!(after, json!([]));
    }
}
