//! Android's counterpart surface. These records are views, never local runnable jobs.
use std::collections::BTreeMap;

use serde_json::{json, Map, Value};

use super::args::{invalid, str_arg};
use crate::bisync::{CompareMode, ConflictMode, DeletePolicy, Direction, VersioningScheme};
use crate::mobile::{ApiError, Runtime};
use crate::partner::{self, KeyChange, PartnerAction, PartnerRecord, PartnerStore, Rights, Side};
use crate::syncjobs::{BlockKind, SyncJob};

pub(super) fn list(args: &Value) -> Result<Value, ApiError> {
    let store = PartnerStore::open_default();
    if args.get("editor").and_then(Value::as_bool) == Some(true) {
        let record = record_for(args)?;
        return Ok(json!({ "items": [store_row(&store, &record, true)] }));
    }
    let load = store.load();
    let mut rows: Vec<_> = load.records.iter().collect();
    rows.sort_by(|a, b| {
        label(a).cmp(label(b))
            .then_with(|| a.coordinator.device_id.cmp(&b.coordinator.device_id))
            .then_with(|| a.job_id.cmp(&b.job_id))
    });
    let items = rows.into_iter().map(|record| store_row(&store, record, false)).collect::<Vec<_>>();
    Ok(json!({ "items": items, "brokenCount": load.broken.len() }))
}

fn store_row(store: &PartnerStore, record: &PartnerRecord, editor: bool) -> Value {
    let device = &record.coordinator.device_id;
    let pending = partner::pending(store, device, &record.job_id);
    let results = partner::results(store, device, &record.job_id);
    let mut row = row_json(record, &partner::record_hold(record), partner::can_forget(record), editor);
    attach_outbox(&mut row, pending, &results);
    row
}

fn attach_outbox(
    row: &mut Value,
    pending: std::io::Result<Vec<partner::PartnerCommand>>,
    results: &[partner::PartnerResult],
) {
    row["pending"] = json!(pending.as_deref().unwrap_or_default());
    row["results"] = json!(results);
    row["outboxError"] = json!(pending.err().map(|error| error.to_string()));
}

fn row_json(record: &PartnerRecord, hold: &Option<String>, can_forget: bool, editor: bool) -> Value {
    let announced = &record.announced;
    let status = &announced.status;
    let coordinator = label(record);
    let view = partner::parse_view(&announced.settings, announced.own_side);
    let project_lock = project_lock(record);
    let block = status.blocked.as_ref();
    let display_block = block.map(|kind| partner::block_for_display(kind, announced.own_side));
    let confirm_reason = block.and_then(|kind| {
        if checked_block(kind).is_err() {
            return Some("Dieser Sicherheitsstopp kann nicht übergangen werden.".into());
        }
        match &view {
            Ok(view) if partner::may_confirm(view, Side::B, announced.rights) => None,
            _ => Some(format!("Sicherheitsstopp nur auf {coordinator} bestätigbar")),
        }
    });
    let mut view_error = view.as_ref().err().cloned();
    let job = view.as_ref().ok().and_then(|view| {
        let mut job = super::job_json::job_json(view, None, None);
        if ["retainDays", "intervalMin", "rtDebounceSecs", "maxDelete"].into_iter()
            .any(|field| job[field].as_u64().is_some_and(|n| n > i32::MAX as u64))
            || job.as_object().is_some_and(|fields| fields.values().any(|value| {
                value.as_u64().is_some_and(|n| n > i64::MAX as u64)
            }))
        {
            view_error = Some(format!("Eine Einstellung liegt außerhalb des Android-Editorbereichs. Auf {coordinator} bearbeiten."));
            return None;
        }
        job["id"] = json!(record.job_id);
        job["source"] = json!(record.own_physical.as_ref().unwrap_or(&announced.own_place));
        job["target"] = json!(announced.other.display);
        Some(job)
    });
    let mut row = json!({
        "deviceId": record.coordinator.device_id, "coordinator": coordinator,
        "id": record.job_id, "epoch": record.epoch, "seq": record.seq,
        "receivedMs": record.received_ms, "job": job, "viewError": view_error,
        "direction": view.as_ref().ok().map(|view| view.direction.as_str()),
        "ownPlace": record.own_physical.as_ref().unwrap_or(&announced.own_place),
        "otherPlace": announced.other.display, "enabled": status.enabled, "running": status.running,
        "hold": hold, "projectLock": project_lock, "canForget": can_forget,
        "hasCommands": announced.has_commands, "block": block, "displayBlock": display_block,
        "confirmReason": confirm_reason,
    });
    row["last"] = json!({
        "timeMs": status.last_when.max(status.last_run).saturating_mul(1000),
        "toOwn": status.last_to_own.min(i64::MAX as u64), "toOther": status.last_to_other.min(i64::MAX as u64),
        "deleted": status.last_deleted.min(i64::MAX as u64), "errors": status.last_errors.min(i64::MAX as u64),
        "conflicts": status.last_conflicts.min(i64::MAX as u64), "failure": status.last_failure,
    });
    if editor && project_lock.is_none() {
        if let Ok(view) = &view {
            row["editRules"] = edit_rules(record, view);
            row["editBasis"] = json!(edit_basis(record));
        }
    }
    row
}

fn label(record: &PartnerRecord) -> &str {
    if record.coordinator.label.trim().is_empty() {
        &record.coordinator.device_id
    } else {
        &record.coordinator.label
    }
}

fn project_lock(record: &PartnerRecord) -> Option<String> {
    if !record.job_id.starts_with("prj-") && record.announced.project.is_none() {
        return None;
    }
    let project = record.announced.project.as_deref().unwrap_or("Projekt-Sync");
    Some(format!("Setup gehört zu Projekt {project} – am Hauptgerät über se project ändern."))
}

fn record_for(args: &Value) -> Result<PartnerRecord, ApiError> {
    let device = str_arg(args, "deviceId")?;
    let id = str_arg(args, "id")?;
    let record = PartnerStore::open_default().get(device, id)
        .map_err(|error| ApiError::new("internal", error))?
        .filter(|record| record.coordinator.device_id == device && record.job_id == id)
        .ok_or_else(|| ApiError::new("not_found", "Gegenstück nicht gefunden."))?;
    if let Some(epoch) = args.get("epoch") {
        if epoch.as_str() != Some(record.epoch.as_str()) {
            return Err(ApiError::new("conflict", "Das Gegenstück wurde ersetzt. Bitte neu laden."));
        }
    }
    Ok(record)
}

pub(super) fn command(rt: &Runtime, args: &Value) -> Result<Value, ApiError> {
    let action = parse_action(args)?;
    let mut record = record_for(args)?;
    if let Some(seq) = args.get("seq") {
        record.seq = seq.as_u64().filter(|n| *n <= record.seq)
            .ok_or_else(|| invalid("Ungültiger Stand. Bitte neu laden."))?;
    }
    if let PartnerAction::Edit { base_seq, changes } = &action {
        if *base_seq > record.seq {
            return Err(ApiError::new("conflict", "Ungültiger Bearbeitungsstand. Bitte neu laden."));
        }
        if let Some(reason) = project_lock(&record) {
            return Err(invalid(reason));
        }
        checked_edit(&record, changes)?;
    }
    let command = partner::send_action(&record, action).map_err(invalid)?;
    super::sync_jobs::notify_jobs(rt);
    Ok(json!({ "requestId": command.request_id }))
}

pub(super) fn forget(rt: &Runtime, args: &Value) -> Result<Value, ApiError> {
    let record = record_for(args)?;
    partner::forget_local(&record).map_err(invalid)?;
    super::sync_jobs::notify_jobs(rt);
    Ok(json!({
        "message": format!(
            "Hier entfernt; {} legt das Gegenstück bei der nächsten Verbindung wieder an, solange das Setup dort besteht.",
            label(&record)
        ),
    }))
}

fn checked_block(block: &Value) -> Result<(), ApiError> {
    let decoded: BlockKind = serde_json::from_value(block.clone())
        .map_err(|_| invalid("Ungültige Sperre."))?;
    if crate::syncjobs::block_confirmation(&decoded).is_none() {
        return Err(invalid("Diese Sperre kann nicht übergangen werden."));
    }
    Ok(())
}

fn parse_action(args: &Value) -> Result<PartnerAction, ApiError> {
    Ok(match str_arg(args, "action")? {
        "run" => PartnerAction::Run { cause: partner::RunCauseWire::Manual },
        "cancel" => PartnerAction::Cancel,
        "enable" => PartnerAction::SetEnabled { enabled: true },
        "disable" => PartnerAction::SetEnabled { enabled: false },
        "delete" => PartnerAction::Delete,
        "confirmBlock" => {
            let block = args.get("kind").ok_or_else(|| invalid("Die angezeigte Sperre fehlt."))?;
            checked_block(block)?;
            PartnerAction::ConfirmBlock { block: block.clone() }
        }
        "edit" => {
            let base_seq = base_seq(args)?;
            let changes: Vec<KeyChange> = serde_json::from_value(
                args.get("changes").cloned().ok_or_else(|| invalid("Änderungen fehlen."))?,
            ).map_err(|_| invalid("Ungültige Änderungen."))?;
            if changes.is_empty() || changes.len() > 64 {
                return Err(invalid("Keine oder zu viele Änderungen."));
            }
            PartnerAction::Edit { base_seq, changes }
        }
        _ => return Err(invalid("Unbekannte Gegenstück-Aktion.")),
    })
}

fn base_seq(args: &Value) -> Result<u64, ApiError> {
    args.get("baseSeq").and_then(Value::as_u64)
        .ok_or_else(|| invalid("Der Bearbeitungsstand (baseSeq) fehlt oder ist ungültig."))
}

fn right_reason(record: &PartnerRecord, right: Rights) -> String {
    let name = if right == Rights::Write { "Schreibrecht" } else { "Leserecht" };
    format!("Benötigt {name} auf {}.", record.announced.other.display)
}

fn permission(
    record: &PartnerRecord, old: &SyncJob, new: &SyncJob,
) -> Result<(), (&'static str, String)> {
    let needed = partner::required_rights(old, new, Side::B)
        .map_err(|field| (field, format!("Nur auf {} änderbar.", label(record))))?;
    if needed.rights > record.announced.rights {
        return Err((needed.field.unwrap_or("edit"), right_reason(record, needed.rights)));
    }
    Ok(())
}

// The checks are relative to the stored configuration, not the previous click.
// Directions and discrete values are gated in the editor; typed values are checked on save.
fn edit_rules(record: &PartnerRecord, base: &SyncJob) -> Value {
    let mut rules = BTreeMap::new();
    for direction in [Direction::AtoB, Direction::BtoA, Direction::Both] {
        let mut wanted = base.clone();
        wanted.direction = direction;
        let mut locked = BTreeMap::new();
        let mut limits = BTreeMap::new();
        let mut denied = BTreeMap::<&str, BTreeMap<&str, String>>::new();
        let coordinator = format!("Nur auf {} änderbar.", label(record));
        for key in ["source", "target", "versionsLocation", "crossMounts", "connectMatch",
            "runBefore", "runAfter", "runCleanup"] {
            locked.insert(key, coordinator.clone());
        }
        locked.insert("enabled", "Über den Schalter auf der Karte ändern.".into());
        let can_write = record.announced.rights == Rights::Write;
        if partner::writes(&wanted, Side::B) && !can_write {
            for key in ["modifyWindowSec", "ignore", "filterMinSizeKb", "filterMaxSizeKb",
                "filterMinAgeDays", "filterMaxAgeDays"] {
                locked.insert(key, right_reason(record, Rights::Write));
            }
            for (key, only_current, rule) in [
                ("retainDays", base.retain_days == 0, "Aufbewahrung darf nicht verkürzt werden."),
                ("retainCount", base.retain_count == 0, "Aufbewahrung darf nicht verkürzt werden."),
                ("maxDelete", base.max_delete == 1, "Die Löschgrenze darf nicht steigen."),
                ("maxDeletePct", base.max_delete_pct == 1, "Die Löschgrenze darf nicht steigen."),
                ("maxDeleteMin", base.max_delete_min == 0, "Die Mindestzahl darf nicht steigen."),
            ] {
                let reason = format!("{rule} {}", right_reason(record, Rights::Write));
                if only_current {
                    locked.insert(key, reason);
                } else {
                    limits.insert(key, reason);
                }
            }
        } else if partner::reads(&wanted, Side::B) && record.announced.rights == Rights::None {
            let reason = format!("Auswahl darf nicht erweitert werden. {}", right_reason(record, Rights::Read));
            for key in ["ignore", "filterMinSizeKb", "filterMaxSizeKb", "filterMinAgeDays", "filterMaxAgeDays"] {
                limits.insert(key, reason.clone());
            }
        }
        macro_rules! choices {
            ($key:literal, $field:ident, $choices:expr, $name:expr) => {
                for value in $choices {
                    let mut candidate = wanted.clone();
                    candidate.$field = value;
                    if let Err((_, reason)) = permission(record, base, &candidate) {
                        denied.entry($key).or_default().insert(($name)(value), reason);
                    }
                }
            };
        }
        choices!("direction", direction, [Direction::AtoB, Direction::BtoA, Direction::Both], |value: Direction| value.as_str());
        choices!("conflict", conflict, ConflictMode::ALL.iter().copied(), |value: ConflictMode| value.as_str());
        choices!("deletePolicy", delete_policy, [DeletePolicy::Propagate, DeletePolicy::Mirror, DeletePolicy::NoDelete], |value: DeletePolicy| value.as_str());
        choices!("compare", compare, [CompareMode::MtimeSize, CompareMode::SizeOnly, CompareMode::Checksum], |value: CompareMode| value.as_str());
        choices!("versioning", versioning_scheme, VersioningScheme::ALL.iter().copied(), |value: VersioningScheme| value.as_str());
        fn bool_key(value: bool) -> &'static str { if value { "true" } else { "false" } }
        choices!("moveFiles", move_files, [false, true], bool_key);
        choices!("includeHidden", include_hidden, [false, true], bool_key);
        choices!("useRecycleBin", use_recycle_bin, [false, true], bool_key);
        choices!("atomicCopy", atomic_copy, [false, true], bool_key);
        choices!("verifyCopies", verify, [false, true], bool_key);
        rules.insert(direction.as_str(), json!({ "locked": locked, "denied": denied, "limits": limits }));
    }
    json!(rules)
}

/// JSON editor keys not a wire format: convert only the changed draft fields,
/// then serialize via edit_changes (including conflict/richtung inversion).
const EDIT_FIELDS: &[(&str, &str)] = &[
    ("name", "name"), ("direction", "direction"), ("trigger", "trigger"),
    ("intervalMin", "interval_min"), ("rtDebounceSecs", "rt_debounce_secs"),
    ("rtMaxLatencySecs", "rt_max_latency_secs"), ("rtPollSecs", "rt_poll_secs"),
    ("verifyIntervalSecs", "verify_interval_secs"), ("verifyTargetSecs", "verify_target_secs"),
    ("activeFromMin", "active_from_min"), ("activeToMin", "active_to_min"),
    ("catchUp", "catch_up"), ("conflict", "conflict"), ("deletePolicy", "delete_policy"),
    ("compare", "compare"), ("modifyWindowSec", "modify_window_sec"),
    ("versioning", "versioning_scheme"), ("retainDays", "retain_days"),
    ("retainCount", "retain_count"), ("includeHidden", "include_hidden"), ("ignore", "ignore"),
    ("moveFiles", "move_files"), ("maxDelete", "max_delete"), ("maxDeletePct", "max_delete_pct"),
    ("maxDeleteMin", "max_delete_min"), ("useRecycleBin", "use_recycle_bin"),
    ("filterMinSizeKb", "filter_min_size_kb"), ("filterMaxSizeKb", "filter_max_size_kb"),
    ("filterMaxAgeDays", "filter_max_age_days"), ("filterMinAgeDays", "filter_min_age_days"),
    ("bwlimitKbps", "bwlimit_kbps"), ("maxTransfers", "max_transfers"),
    ("atomicCopy", "atomic_copy"), ("verifyCopies", "verify"),
    ("retries", "retries"), ("retryDelaySecs", "retry_delay_secs"),
];

fn edit_basis(record: &PartnerRecord) -> String {
    // Running state can advance seq while the form is open. Do not treat
    // last-run time and the separate pause switch as configuration edits.
    let mut values = partner::key_values(&record.announced.settings);
    values.remove("last_run");
    values.remove("enabled");
    settings(&values)
}

pub(super) fn preview(args: &Value) -> Result<Value, ApiError> {
    let record = record_for(args)?;
    if let Some(reason) = project_lock(&record) {
        return Err(invalid(reason));
    }
    let base_seq = base_seq(args)?;
    let same_settings = || args.get("editBasis").and_then(Value::as_str)
        .is_some_and(|basis| basis == edit_basis(&record).as_str());
    if base_seq > record.seq || (base_seq != record.seq && !same_settings()) {
        return Err(ApiError::new("conflict", "Der Stand hat sich geändert. Bitte den Editor neu öffnen."));
    }
    let patch = args.get("job").and_then(Value::as_object)
        .ok_or_else(|| invalid("Änderungen fehlen."))?;
    let changes = draft_changes(&record, patch)?;
    match checked_edit(&record, &changes) {
        Ok(()) => Ok(json!({ "changes": changes })),
        Err(error) => Ok(json!({ "errors": { "edit": error.message } })),
    }
}

fn draft_changes(record: &PartnerRecord, patch: &Map<String, Value>) -> Result<Vec<KeyChange>, ApiError> {
    let announced = &record.announced;
    let base = partner::parse_view(&announced.settings, announced.own_side).map_err(invalid)?;
    let codec = crate::syncjobs::persistence_codec::serialize_kv(&base);
    let mut values = partner::key_values(&codec);
    let mut touched = std::collections::BTreeSet::new();
    for (field, value) in patch {
        if field == "calendar" {
            patch_calendar(&mut values, value)?;
            touched.extend(["cal_time_min", "cal_weekdays", "cal_monthday"]);
            continue;
        }
        let (_, key) = EDIT_FIELDS.iter().find(|(ui, _)| *ui == field.as_str())
            .ok_or_else(|| invalid(format!("{field}: nur auf {} änderbar.", label(record))))?;
        let text = if *key == "ignore" {
            value.as_array().and_then(|list| list.iter().map(Value::as_str).collect::<Option<Vec<_>>>())
                .filter(|list| list.iter().all(|line| !line.contains(['\n', '\r', '\0', '\t'])))
                .map(|list| list.join("\n"))
        } else {
            match value {
                Value::String(s) if !s.contains(['\n', '\r', '\0', '\t']) => Some(s.clone()),
                Value::Bool(flag) => Some(u8::from(*flag).to_string()),
                Value::Number(number) => Some(number.to_string()),
                _ => None,
            }
        }.ok_or_else(|| invalid(format!("{field}: ungültiger Wert.")))?;
        values.insert((*key).to_owned(), text);
        touched.insert(*key);
    }
    let view = partner::parse_view(&settings(&values), Side::A).map_err(invalid)?;
    Ok(partner::edit_changes(&announced.settings, announced.own_side, &view)
        .into_iter().filter(|change| touched.contains(change.key.as_str())).collect())
}

fn patch_calendar(values: &mut BTreeMap<String, String>, value: &Value) -> Result<(), ApiError> {
    let minute = value.get("minuteOfDay").and_then(Value::as_u64)
        .filter(|n| *n < 1440).ok_or_else(|| invalid("Ungültige Uhrzeit."))?;
    values.insert("cal_time_min".into(), minute.to_string());
    match value.get("kind").and_then(Value::as_str) {
        Some(super::job_json::CALENDAR_DAILY) => {
            values.insert("cal_weekdays".into(), "0".into());
            values.insert("cal_monthday".into(), "0".into());
        }
        Some(super::job_json::CALENDAR_WEEKLY) => {
            let weekdays = value.get("weekday").and_then(Value::as_u64)
                .filter(|n| (1..=127).contains(n)).ok_or_else(|| invalid("Wochentag fehlt."))?;
            values.insert("cal_weekdays".into(), weekdays.to_string());
            values.insert("cal_monthday".into(), "0".into());
        }
        Some(super::job_json::CALENDAR_MONTHLY) => {
            let day = value.get("monthday").and_then(Value::as_u64)
                .filter(|n| (1..=31).contains(n)).ok_or_else(|| invalid("Ungültiger Monatstag."))?;
            values.insert("cal_monthday".into(), day.to_string());
        }
        _ => return Err(invalid("Ungültiger Zeitplan.")),
    }
    Ok(())
}

fn settings(values: &BTreeMap<String, String>) -> String {
    let mut text = String::new();
    for (key, value) in values {
        if matches!(key.as_str(), "ignore" | "keep" | "fixed") {
            for line in value.lines() {
                text.push_str(&format!("{key}={line}\n"));
            }
        } else {
            text.push_str(&format!("{key}={value}\n"));
        }
    }
    text
}

/// Recheck submitted coordinator keys against the latest announcement before queueing.
fn checked_edit(record: &PartnerRecord, changes: &[KeyChange]) -> Result<(), ApiError> {
    let announced = &record.announced;
    let mut values = partner::key_values(&announced.settings);
    let mut seen = std::collections::BTreeSet::new();
    for change in changes {
        let key = change.key.as_str();
        let allowed = EDIT_FIELDS.iter().any(|(_, editable)| *editable == key)
            || matches!(key, "cal_time_min" | "cal_weekdays" | "cal_monthday");
        if !allowed || (!values.contains_key(key) && key != "ignore") {
            return Err(invalid(format!("{key}: nur auf {} änderbar.", label(record))));
        }
        if !seen.insert(key) || change.to.contains(['\r', '\0', '\t'])
            || (key != "ignore" && change.to.contains('\n')) {
            return Err(invalid(format!("{key}: ungültige oder doppelte Änderung.")));
        }
        if values.get(key).map_or("", String::as_str) != change.from.as_str() {
            return Err(ApiError::new("conflict", format!("{key} wurde inzwischen auf {} geändert.", label(record))));
        }
        values.insert(key.into(), change.to.clone());
    }
    let old = partner::parse_view(&announced.settings, announced.own_side).map_err(invalid)?;
    let new = partner::parse_view(&settings(&values), announced.own_side).map_err(invalid)?;
    permission(record, &old, &new).map_err(|(field, reason)| invalid(format!("{field}: {reason}")))?;
    // Setup validation on harmless distinct placeholders; the displays are not locators.
    let mut validation = new;
    validation.source = "/__se_counterpart_validation__/a".into();
    validation.target = "/__se_counterpart_validation__/b".into();
    validation.validate().map_err(invalid)
}

#[cfg(test)]
#[path = "sync_partner_tests.rs"]
mod tests;
