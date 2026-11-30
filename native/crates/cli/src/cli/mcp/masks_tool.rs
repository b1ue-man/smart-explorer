//! `masks`: the mask lists as an agent may see and extend them (plan
//! 2026-11-28, S2; user 2026-11-28: „Maskenlisten sollen auch über den MCP
//! anlegbar/erweiterbar sein, sofern sie vom Nutzer nicht gesperrt wurden“
//! and „dürfen für den Agenten NICHT lesbar sein“). Every change runs as
//! `Actor::Agent`: the store refuses changes to locked lists and every
//! weakening change (unlock, disable, remove, a rule that frees, a mode
//! switch that frees); no answer carries a stored value, only kinds, labels,
//! tolerances, the mode and the rules, which the mask layer masks like any
//! other output (plan 2026-11-29 D3). `list` names per entry its mask word
//! (the label), the search `⟦Label⟧` (D7), whether random placeholders
//! apply (D10) and, for entries with fixed placeholders, the placeholders
//! assigned so far with their number of variants, never a value; an agent
//! can only turn random placeholders on (`set_random`).
use super::args::Args;
use super::response;
use super::root_path::{self, Place};
use super::session::Session;
use crate::masks::{
    Actor, AssignedPlaceholder, EntryId, EntryKind, EntryUpdate, ListId, ListSummary, MaskSet,
    NewEntry, RandomMode, ScopeMode, Tolerance,
};
use rmcp::model::CallToolResult;
use serde_json::{json, Value};

pub(super) const DESCRIPTION: &str = "The user's mask lists on this device. Values of an active list never reach you: outputs show them as placeholders and placeholders in your inputs are restored. Random placeholders (default) are `⟦#` + 8 hex digits + `⟧`, fresh for every hit and every output; in your inputs they stand for their value for an hour in this session (then read the place again). Fixed ones are `⟦Label-N⟧` (variant `⟦Label-N.V⟧`). A literal `⟦` is shown as `⟦⟦`; a `⟦` of yours not shaped like a placeholder is text. `list` shows every list with `enabled`, `locked`, `scope_mode`, its rules (`scopes`, `scope_patterns`) and its entries' `kind`, `label` (the mask word), `tolerance`, `random`, `search` (`⟦Label⟧` for `grep`/`search`) and, for fixed placeholders, the assigned `placeholders` with their variant count; never a value. `create` makes a list (`name`). `add` adds `entries` to a `list` (id or name): `value`, `kind` (`literal`, default: exact text, case-insensitive unless `case_sensitive`, optionally `whole_word`; `regex`: a Rust regex; `fuzzy`: also separators, umlaut forms, typos, OCR errors after `tolerance` off, low, medium, high or `<trim>/<inner errors>`), `label` (letters, digits, _; default Maske), `random` (on or default). `add_path` adds a lock rule: `path` (folder or file, any target; relative = below the working root) or with `regex: true` a Rust regex on absolute local paths (`/`). In `scope_mode` `allow` (default) the rules lock what they meet, in `deny` everything else; `set_mode` `deny` switches a list without rules. `set_random` turns random placeholders on for all entries or one (`list`, `entry`). While a list locks something, use Smart Explorer tools in the locked places and for commands. You may only strengthen the protection; unlocking, disabling, removing, fixed placeholders and changes of locked lists are for the user.";

pub(super) fn properties() -> Value {
    json!({
        "action": {"type": "string", "enum": ["list", "create", "add", "add_path", "set_mode", "set_random"], "description": "list (default), create, add, add_path, set_mode or set_random."},
        "name": {"type": "string", "description": "For create: the name of the new list."},
        "list": {"type": "string", "description": "For add, add_path, set_mode and set_random: the list's id (as `list` shows it) or name."},
        "entry": {"type": "integer", "minimum": 1, "description": "For set_random: the entry's id (as `list` shows it); absent = the general setting."},
        "random": {"type": "string", "enum": ["on"], "description": "For set_random: on (turning random placeholders off is for the user)."},
        "entries": {"type": "array", "minItems": 1, "description": "For add: the entries to add.", "items": {
            "type": "object",
            "properties": {
                "value": {"type": "string", "description": "The text, regex or fuzzy word to mask."},
                "kind": {"type": "string", "enum": ["literal", "regex", "fuzzy"], "description": "literal (default), regex or fuzzy."},
                "label": {"type": "string", "description": "Placeholder label: letters, digits and _ (default Maske)."},
                "tolerance": {"type": "string", "description": "fuzzy only: off, low, medium (default), high or `<trim>/<inner errors>` such as `2/1.5`."},
                "case_sensitive": {"type": "boolean", "description": "literal only: distinguish upper and lower case (default false)."},
                "whole_word": {"type": "boolean", "description": "literal only: whole words only (default false)."},
                "random": {"type": "string", "enum": ["on", "default"], "description": "Random placeholders: on or default (the general setting)."}
            },
            "required": ["value"],
            "additionalProperties": false
        }},
        "path": {"type": "string", "description": "For add_path: the path rule, any Smart Explorer target (relative = below the working root), or with `regex` the regular expression."},
        "regex": {"type": "boolean", "description": "For add_path: `path` is a Rust regex on absolute local paths (default false)."},
        "mode": {"type": "string", "enum": ["allow", "deny"], "description": "For set_mode: allow (the rules lock) or deny (everything locked, the rules free); only a strengthening switch is allowed."}
    })
}

pub(super) fn masks(session: &Session, args: &Args<'_>) -> Result<CallToolResult, String> {
    let answer = match args.opt_string("action")?.as_deref().unwrap_or("list") {
        "list" => {
            let (lists, placeholders, general) = session.masks.store(|store| {
                Ok((
                    store.lists().map_err(text)?,
                    store.placeholders().map_err(text)?,
                    store.random_default().map_err(text)?,
                ))
            })?;
            let set = session.masks.set()?;
            return Ok(response::masked(list_answer(
                &set,
                &lists,
                &placeholders,
                general,
            )));
        }
        "set_random" => {
            let wanted = args.opt_string("random")?.unwrap_or_else(|| "on".into());
            if RandomMode::parse(&wanted) != Some(RandomMode::On) {
                return Err(
                    "agents can only turn random placeholders on (`random`: on); fixed placeholders are for the user".into(),
                );
            }
            match args.opt_u64("entry")? {
                None => session
                    .masks
                    .store(|store| store.set_random_default(Actor::Agent, true).map_err(text))?,
                Some(entry) => {
                    let id = list_id(session, &args.string("list")?)?;
                    let update = EntryUpdate {
                        random: Some(RandomMode::On),
                        ..EntryUpdate::default()
                    };
                    session.masks.store(|store| {
                        store
                            .update_entry(Actor::Agent, id, EntryId(entry), update)
                            .map(|_| ())
                            .map_err(text)
                    })?
                }
            }
            session.masks.invalidate();
            json!({ "random": "on" })
        }
        "create" => {
            let name = args.string("name")?;
            let id = session
                .masks
                .store(|store| store.create_list(Actor::Agent, &name).map_err(text))?;
            session.masks.invalidate();
            json!({ "created": true, "list": changed(session, id)? })
        }
        "add" => {
            let entries = parse_entries(args.value("entries"))?;
            let id = list_id(session, &args.string("list")?)?;
            let added = session
                .masks
                .store(|store| store.add_entries(Actor::Agent, id, entries).map_err(text))?;
            session.masks.invalidate();
            json!({
                "added": added.len(),
                "entries": serde_json::to_value(&added).map_err(|error| error.to_string())?,
                "list": changed(session, id)?,
            })
        }
        "add_path" => {
            let regex = args.flag("regex")?;
            let spec = args.string("path")?;
            let id = list_id(session, &args.string("list")?)?;
            let guarded = if regex {
                session.masks.store(|store| {
                    store
                        .add_scope_pattern(Actor::Agent, id, &spec)
                        .map_err(text)
                })?
            } else {
                let path = absolute(session, &spec)?;
                session
                    .masks
                    .store(|store| store.add_scope(Actor::Agent, id, &path).map_err(text))?
            };
            session.masks.invalidate();
            // A new guarded path changes the agent hosts' managed rules (P6):
            // anchor them now, as `se masks scope add` and the settings page do.
            let hardening = crate::cli::hook::hook_harden::refresh_if_needed();
            json!({ "guarded": guarded, "regex": regex, "list": changed(session, id)?, "hardening": hardening })
        }
        "set_mode" => {
            let wanted = args.string("mode")?;
            let mode = ScopeMode::parse(&wanted)
                .ok_or_else(|| format!("unknown mode `{wanted}`; use allow or deny"))?;
            let id = list_id(session, &args.string("list")?)?;
            session
                .masks
                .store(|store| store.set_scope_mode(Actor::Agent, id, mode).map_err(text))?;
            session.masks.invalidate();
            let hardening = crate::cli::hook::hook_harden::refresh_if_needed();
            json!({ "mode": mode.as_str(), "list": changed(session, id)?, "hardening": hardening })
        }
        other => {
            return Err(format!(
                "unknown action `{other}`; use list, create, add, add_path, set_mode or set_random"
            ))
        }
    };
    Ok(response::ok(answer))
}

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// A list as `list` shows it: its summary, which holds no value.
fn list_value(list: &ListSummary) -> Value {
    serde_json::to_value(list).unwrap_or_else(|error| json!({ "error": error.to_string() }))
}

/// The answer of `list`: every list masked with `set`, then per entry its
/// mask word, the search `⟦Label⟧`, its random setting and, for fixed
/// placeholders, the assigned ones (inserted after the masking, so they are
/// shown as they are written in inputs). No field holds a value.
pub(super) fn list_answer(
    set: &MaskSet,
    lists: &[ListSummary],
    placeholders: &[AssignedPlaceholder],
    general: bool,
) -> Value {
    let mut shown: Vec<Value> = lists.iter().map(list_value).collect();
    for value in &mut shown {
        if let Value::Object(fields) = value {
            fields.remove("entry_random");
        }
        super::mask_layer::mask_value(set, value);
    }
    for (list, value) in lists.iter().zip(shown.iter_mut()) {
        let Some(Value::Array(entries)) = value.get_mut("entries") else {
            continue;
        };
        for (entry, item) in list.entries.iter().zip(entries.iter_mut()) {
            let Value::Object(fields) = item else {
                continue;
            };
            let random = list
                .entry_random
                .iter()
                .find(|setting| setting.entry == entry.id);
            let applies = random.map_or(general, |setting| setting.random);
            fields.insert("search".into(), json!(format!("⟦{}⟧", entry.label)));
            fields.insert(
                "random".into(),
                json!(random
                    .map_or(RandomMode::Default, |setting| setting.setting)
                    .as_str()),
            );
            fields.insert("random_applies".into(), json!(applies));
            if !applies {
                let own: Vec<Value> = placeholders
                    .iter()
                    .filter(|placeholder| placeholder.list == list.id && placeholder.entry == entry.id)
                    .map(|placeholder| {
                        json!({ "placeholder": placeholder.placeholder, "variants": placeholder.variants })
                    })
                    .collect();
                fields.insert("placeholders".into(), Value::Array(own));
            }
        }
    }
    json!({ "random_placeholders": general, "lists": shown })
}

/// The summary of list `id` after a change.
fn changed(session: &Session, id: ListId) -> Result<Value, String> {
    let lists = session.masks.store(|store| store.lists().map_err(text))?;
    Ok(lists
        .iter()
        .find(|list| list.id == id)
        .map(list_value)
        .unwrap_or(Value::Null))
}

/// The list a selector names: its id, else its name (without regard to
/// case, as the store compares names).
fn list_id(session: &Session, selector: &str) -> Result<ListId, String> {
    let selector = selector.trim();
    let found = session.masks.store(|store| {
        if let Ok(number) = selector.parse::<u64>() {
            let lists = store.lists().map_err(text)?;
            if let Some(list) = lists.iter().find(|list| list.id.0 == number) {
                return Ok(Some(list.id));
            }
        }
        store.find_list(selector).map_err(text)
    })?;
    found.ok_or_else(|| format!("no mask list `{selector}`; `masks` with action list shows them"))
}

/// The absolute target of `spec`, below the working root when relative.
fn absolute(session: &Session, spec: &str) -> Result<String, String> {
    match root_path::place(spec, session.targets.root())? {
        Place::Under(root, rel) => Ok(root_path::join_spec(&root.spec, &rel)),
        Place::Absolute(spec) => Ok(spec),
    }
}

pub(super) fn parse_entries(value: Option<&Value>) -> Result<Vec<NewEntry>, String> {
    let items = value
        .and_then(Value::as_array)
        .filter(|items| !items.is_empty())
        .ok_or_else(|| "`entries` must be a non-empty list".to_string())?;
    items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let at = |message: String| format!("entry {}: {message}", index + 1);
            let field = |name: &str| item.get(name).filter(|value| !value.is_null());
            let string = |name: &str| -> Result<Option<String>, String> {
                match field(name) {
                    None => Ok(None),
                    Some(Value::String(text)) => Ok(Some(text.clone())),
                    Some(_) => Err(at(format!("`{name}` must be a string"))),
                }
            };
            let flag = |name: &str| -> Result<bool, String> {
                match field(name) {
                    None => Ok(false),
                    Some(Value::Bool(value)) => Ok(*value),
                    Some(_) => Err(at(format!("`{name}` must be true or false"))),
                }
            };
            let value = string("value")?
                .filter(|value| !value.is_empty())
                .ok_or_else(|| at("`value` must be a non-empty string".into()))?;
            let kind = match string("kind")? {
                None => EntryKind::Literal,
                Some(kind) => EntryKind::parse(&kind)
                    .ok_or_else(|| at(format!("unknown kind `{kind}`; use literal, regex or fuzzy")))?,
            };
            let tolerance = match (kind, string("tolerance")?) {
                (EntryKind::Fuzzy, None) => Tolerance::Medium,
                (EntryKind::Fuzzy, Some(level)) => Tolerance::parse(&level).ok_or_else(|| {
                    at(format!(
                        "unknown tolerance `{level}`; use off, low, medium, high or <trim>/<inner errors>"
                    ))
                })?,
                (_, Some(_)) => return Err(at("`tolerance` applies to fuzzy entries only".into())),
                (_, None) => Tolerance::Off,
            };
            let random = match string("random")? {
                None => RandomMode::Default,
                Some(text) => RandomMode::parse(&text)
                    .filter(|mode| *mode != RandomMode::Off)
                    .ok_or_else(|| at(format!("`random` `{text}`: use on or default; fixed placeholders are for the user")))?,
            };
            let case_sensitive = flag("case_sensitive")?;
            let whole_word = flag("whole_word")?;
            if kind != EntryKind::Literal && (case_sensitive || whole_word) {
                return Err(at(
                    "`case_sensitive` and `whole_word` apply to literal entries only".into(),
                ));
            }
            Ok(NewEntry {
                kind,
                value,
                label: string("label")?,
                case_sensitive,
                whole_word,
                tolerance,
                random,
            })
        })
        .collect()
}
