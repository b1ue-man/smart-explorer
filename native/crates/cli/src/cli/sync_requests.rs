//! CLI mutation paths for counterpart requests and the local worker (C5/C7).
use serde_json::json;

use crate::partner::{self, PartnerAction, PartnerRecord, Rights, RunAction, RunCauseWire, Side};
use crate::syncjobs::{self, editor::JobEditor};

use super::options::JobOptions;
use super::partners::{device, one_line, selector, Selected};
use super::{pretty, refuse_while_running};

pub(super) fn emit(value: serde_json::Value) -> Result<i32, String> {
    println!("{}", pretty(&value)?);
    Ok(0)
}

pub(super) fn run(selected: Selected, action: RunAction, json: bool) -> Result<i32, String> {
    match selected {
        Selected::Own(job) => {
            partner::request_local(&job, action)?;
            if json {
                let action = match action {
                    RunAction::Run => "run",
                    RunAction::Cancel => "cancel",
                };
                return emit(json!({"job_id": job.id, "requested": action}));
            }
            let label = match action {
                RunAction::Run => "Lauf",
                RunAction::Cancel => "Abbruch",
            };
            println!("{label} angefordert: {}", job.id);
            Ok(0)
        }
        Selected::Partner(record) => queue(&record, run_action(action), json),
    }
}

pub(super) fn run_action(action: RunAction) -> PartnerAction {
    match action {
        RunAction::Run => PartnerAction::Run {
            cause: RunCauseWire::Manual,
        },
        RunAction::Cancel => PartnerAction::Cancel,
    }
}

pub(super) fn confirm(selected: Selected, json: bool) -> Result<i32, String> {
    match selected {
        Selected::Own(job) => {
            let state = syncjobs::load_job_state(&job.id)
                .map_err(|error| format!("load the state of {}: {error}", job.id))?;
            let blocked = state
                .blocked
                .filter(|blocked| !blocked.confirmed)
                .ok_or("Kein Sicherheitsstopp zur Bestätigung vorhanden")?;
            syncjobs::confirm_block(&job.id, &blocked.kind).map_err(|error| error.to_string())?;
            if json {
                return emit(json!({"job_id":job.id,"confirmed":true}));
            }
            println!(
                "Sicherheitsstopp für den nächsten Lauf bestätigt: {}",
                job.id
            );
            Ok(0)
        }
        Selected::Partner(record) => queue(&record, confirm_action(&record)?, json),
    }
}

pub(super) fn confirm_action(record: &PartnerRecord) -> Result<PartnerAction, String> {
    // It may be inverted for the display but is compared at the coordinator.
    record
        .announced
        .status
        .blocked
        .clone()
        .map(|block| PartnerAction::ConfirmBlock { block })
        .ok_or_else(|| "Kein Sicherheitsstopp zur Bestätigung vorhanden".into())
}

pub(super) fn remove(selected: Selected, local: bool, json: bool) -> Result<i32, String> {
    match selected {
        Selected::Own(_) if local => {
            Err("--local requires a counterpart selector @<device>/<id>".into())
        }
        Selected::Own(job) => {
            refuse_while_running(&job)?;
            syncjobs::remove(&job.id)
                .map_err(|error| format!("remove sync setup {}: {error}", job.id))?;
            if json {
                return emit(json!({"job_id":job.id,"removed":true}));
            }
            println!("Removed sync setup {}\t{}", job.id, job.name);
            Ok(0)
        }
        Selected::Partner(record) if local => {
            partner::forget_local(&record)?;
            if json {
                return emit(json!({"selector":selector(&record),"local":true,"removed":true}));
            }
            let coordinator = device(&record);
            println!("Hier entfernt; {coordinator} legt das Gegenstück bei der nächsten Verbindung wieder an, solange das Setup dort besteht");
            Ok(0)
        }
        Selected::Partner(record) => queue(&record, PartnerAction::Delete, json),
    }
}

pub(super) fn set_enabled(
    record: &PartnerRecord,
    enabled: bool,
    json: bool,
) -> Result<i32, String> {
    queue(record, PartnerAction::SetEnabled { enabled }, json)
}

pub(super) fn edit(record: &PartnerRecord, options: JobOptions, json: bool) -> Result<i32, String> {
    if let Some(action) = edit_action(record, options)? {
        queue(record, action, json)
    } else {
        if json {
            println!(
                "{}",
                pretty(&json!({ "selector": selector(record), "queued": false }))?
            );
        } else {
            println!("Keine Änderungen: {}", one_line(&selector(record)));
        }
        Ok(0)
    }
}

pub(super) fn edit_action(
    record: &PartnerRecord,
    options: JobOptions,
) -> Result<Option<PartnerAction>, String> {
    let announced = &record.announced;
    let coordinator = device(record);
    if announced.project.is_some() || record.job_id.starts_with("prj-") {
        return Err(format!(
            "Projekt-Setup – auf {coordinator} über `se project` ändern"
        ));
    }
    options.check_partner_fields(&coordinator)?;
    let cur = partner::parse_view(&announced.settings, announced.own_side)?;

    // The advertised sides are display strings, not locators. Validate
    // the same editor options with two lexical placeholders, then restore
    // both sides before checking rights or computing any wire changes.
    let mut draft = JobEditor::from_job(&cur);
    options.apply(&mut draft)?;
    if draft.name.trim().is_empty() {
        draft.name = announced
            .own_place
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .filter(|name| !name.is_empty())
            .unwrap_or("Sync")
            .into();
    }
    draft.source = "sftp://sync-view.invalid/a".into();
    draft.target = "sftp://sync-view.invalid/b".into();
    let mut new = draft.build_sync_job(Some(&cur))?;
    new.source.clone_from(&cur.source);
    new.target.clone_from(&cur.target);
    let need = partner::required_rights(&cur, &new, Side::B)
        .map_err(|field| format!("{field}: nur auf {coordinator} änderbar"))?;
    if need.rights > announced.rights {
        let right = if need.rights == Rights::Write {
            "Schreibrecht"
        } else {
            "Leserecht"
        };
        return Err(format!(
            "{}: braucht {right} auf {}",
            need.field.unwrap_or("Einstellung"),
            one_line(&announced.other.display)
        ));
    }
    let changes = partner::edit_changes(&announced.settings, announced.own_side, &new);
    Ok((!changes.is_empty()).then_some(PartnerAction::Edit {
        base_seq: record.seq,
        changes,
    }))
}

fn queue(record: &PartnerRecord, action: PartnerAction, json: bool) -> Result<i32, String> {
    let command = partner::send_action(record, action)?;
    if json {
        println!(
            "{}",
            pretty(&json!({
                "selector": selector(record),
                "queued": true,
                "request_id": command.request_id,
            }))?
        );
    } else {
        println!(
            "Auf {} angefordert: {} ({})",
            device(record),
            one_line(&selector(record)),
            command.request_id
        );
    }
    Ok(0)
}
