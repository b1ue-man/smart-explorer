//! Resolution and display of sync counterparts (C9).
use std::io::{self, IsTerminal, Write};

use serde_json::{json, Value};

use crate::partner::{self, PartnerCommand, PartnerRecord, PartnerResult, PartnerStore};
use crate::syncjobs::SyncJob;

use super::{output, pretty};

/// Exact id, then exact name, then an id prefix of at least four characters;
/// several matches are refused with their ids.
pub(super) fn select_job(jobs: &[SyncJob], selector: &str) -> Result<Option<SyncJob>, String> {
    let selector = selector.trim();
    if selector.is_empty() {
        return Err("the sync setup selector must not be empty".into());
    }
    let rules: [&dyn Fn(&SyncJob) -> bool; 3] = [
        &|job: &SyncJob| job.id == selector,
        &|job: &SyncJob| job.name == selector,
        &|job: &SyncJob| selector.len() >= 4 && job.id.starts_with(selector),
    ];
    for rule in rules {
        let found: Vec<&SyncJob> = jobs.iter().filter(|job| rule(*job)).collect();
        match found.as_slice() {
            [] => continue,
            [job] => return Ok(Some((*job).clone())),
            many => {
                return Err(format!(
                    "sync setup selector {selector:?} is ambiguous: {}",
                    many.iter()
                        .map(|job| job.id.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ))
            }
        }
    }
    Ok(None)
}

pub(super) enum Selected {
    Own(SyncJob),
    Partner(PartnerRecord),
}

impl Selected {
    pub(super) fn own_for(self, feature: &str) -> Result<SyncJob, String> {
        match self {
            Self::Own(job) => Ok(job),
            Self::Partner(record) => Err(format!("{feature} auf {}", device(&record))),
        }
    }
}

pub(super) fn find(selector: &str) -> Result<Selected, String> {
    let jobs = crate::syncjobs::load_report()
        .map_err(|error| format!("load sync setups: {error}"))?
        .jobs;
    resolve(&jobs, selector, || {
        PartnerStore::open_default().load().records
    })
}

pub(super) fn resolve(
    jobs: &[SyncJob],
    selector: &str,
    load: impl FnOnce() -> Vec<PartnerRecord>,
) -> Result<Selected, String> {
    if let Some(job) = select_job(jobs, selector)? {
        return Ok(Selected::Own(job));
    }
    let selector = selector.trim();
    let mut hint = "`se sync list` shows the saved setups";
    if let Some((device, id)) = selector.strip_prefix('@').and_then(|s| s.rsplit_once('/')) {
        hint = "`se sync partners` shows the counterparts";
        if !device.is_empty() && partner::valid_job_id(id) {
            let records = load();
            let matches = |by_id: bool| {
                records.iter().filter(move |r| {
                    r.job_id == id
                        && if by_id {
                            r.coordinator.device_id == device
                        } else {
                            r.coordinator.label == device
                        }
                })
            };
            let mut candidates = matches(true).peekable();
            if candidates.peek().is_none() {
                candidates = matches(false).peekable();
            }
            if let Some(record) = candidates.next() {
                if candidates.next().is_some() {
                    return Err(format!("counterpart selector {selector:?} is ambiguous; use the coordinator's device id"));
                }
                return Ok(Selected::Partner(record.clone()));
            }
        }
    }
    Err(format!("sync setup not found: {selector}; {hint}"))
}

/// Stable even when several coordinators share a display label. Use their
/// labels for humans and their ids in the selector that can be copied.
pub(super) fn selector(record: &PartnerRecord) -> String {
    format!("@{}/{}", record.coordinator.device_id, record.job_id)
}

pub(super) fn device(record: &PartnerRecord) -> String {
    let label = &record.coordinator.label;
    one_line(if label.is_empty() {
        &record.coordinator.device_id
    } else {
        label
    })
}

pub(super) fn one_line(text: &str) -> String {
    text.replace(char::is_control, " ")
}

pub(super) fn hint() {
    if let Some(line) = hint_line(io::stderr().is_terminal(), || {
        PartnerStore::open_default().load().records.len()
    }) {
        eprintln!("{line}");
    }
}

pub(super) fn hint_line(
    stderr_terminal: bool,
    load_count: impl FnOnce() -> usize,
) -> Option<String> {
    if !stderr_terminal {
        return None;
    }
    let count = load_count();
    (count != 0).then(|| format!("{count} Setups von anderen Geräten: se sync partners"))
}

pub(super) fn list(json: bool) -> Result<i32, String> {
    let store = PartnerStore::open_default();
    let mut load = store.load();
    load.records.sort_by_cached_key(selector);
    for (_, error) in load.broken {
        eprintln!("se: Gegenstück nicht lesbar: {}", one_line(&error));
    }
    if json {
        // Do not hold the outboxes and formatted settings of every
        // counterpart in memory at once.
        let mut out = io::stdout().lock();
        write!(out, "[").map_err(|error| error.to_string())?;
        for (index, record) in load.records.iter().enumerate() {
            let row = read_row(&store, record)
                .unwrap_or_else(|error| json!({"selector": selector(record), "error": error}));
            if index != 0 {
                write!(out, ",").map_err(|error| error.to_string())?;
            }
            serde_json::to_writer(&mut out, &row).map_err(|error| error.to_string())?;
        }
        writeln!(out, "]").map_err(|error| error.to_string())?;
    } else {
        for record in &load.records {
            match read_row(&store, record) {
                Ok(row) => {
                    for line in summary_lines(&row) {
                        println!("{line}");
                    }
                }
                Err(error) => {
                    eprintln!("se: {}: {}", one_line(&selector(record)), one_line(&error))
                }
            }
        }
        if load.records.is_empty() {
            println!("Gegenstücke\t0");
        }
    }
    Ok(0)
}

pub(super) fn show(record: &PartnerRecord, json: bool) -> Result<i32, String> {
    let row = read_row(&PartnerStore::open_default(), record)?;
    if json {
        println!("{}", pretty(&row)?);
    } else {
        for line in summary_lines(&row) {
            println!("{line}");
        }
        println!("Stand (Unix-ms)\t{}", row["received_ms"]);
        println!(
            "Recht auf andere Seite\t{}",
            record.announced.rights.as_str()
        );
        if let Some(project) = record.announced.project.as_deref() {
            println!("Projekt\t{}", one_line(project));
        }
        if row["can_forget"] == true {
            println!(
                "Hier entfernen\tse sync remove {} --local",
                one_line(&selector(record))
            );
        }
        for line in output::show_lines(&row["settings"]) {
            if let Some((key, value)) = line.split_once('\t') {
                println!("{key}\t{}", one_line(value));
            }
        }
    }
    Ok(0)
}

fn read_row(store: &PartnerStore, record: &PartnerRecord) -> Result<Value, String> {
    let id = &record.coordinator.device_id;
    let pending = partner::pending(store, id, &record.job_id)
        .map_err(|error| format!("{}: offene Befehle nicht lesbar: {error}", selector(record)))?;
    let results = partner::results(store, id, &record.job_id);
    let hold = partner::record_hold(record);
    row_value(
        record,
        &pending,
        &results,
        hold,
        partner::can_forget(record),
    )
}

pub(super) fn row_value(
    record: &PartnerRecord,
    pending: &[PartnerCommand],
    results: &[PartnerResult],
    hold: Option<String>,
    can_forget: bool,
) -> Result<Value, String> {
    let announced = &record.announced;
    let mut view = partner::parse_view(&announced.settings, announced.own_side)?;
    // The own place is a local display, not an endpoint for CLI operations.
    view.source = record
        .own_physical
        .as_ref()
        .unwrap_or(&announced.own_place)
        .clone();
    view.target = announced.other.display.clone();
    let mut status = announced.status.clone(); // Counts already use the local view.
    status.blocked = status
        .blocked
        .as_ref()
        .map(|block| partner::block_for_display(block, announced.own_side));
    let coordinator = device(record);
    Ok(json!({
        "selector": selector(record),
        "coordinator": record.coordinator,
        "coordinator_name": coordinator,
        "job_id": record.job_id,
        "received_ms": record.received_ms,
        "own_place": announced.own_place,
        "settings": output::partner_settings(&view),
        "status": status,
        "rights": announced.rights,
        "project": announced.project,
        "has_commands": announced.has_commands,
        "hold": hold,
        "can_forget": can_forget,
        "pending": pending,
        "results": results,
        "notes": [
            format!("Protokoll auf {coordinator}"),
            format!("Vergleichen und Schnellspiegel auf {coordinator}"),
            format!("Versionen auf {coordinator}"),
            format!("Konflikte auf {coordinator} lösen"),
        ],
    }))
}

pub(super) fn summary_lines(row: &Value) -> Vec<String> {
    let text = |value: &Value| one_line(value.as_str().unwrap_or("-"));
    let setup = &row["settings"];
    let status = &row["status"];
    let mut lines = vec![format!(
        "{}\t{}\tgeführt von {}\t{}\tA: {}\tB: {}\t{}",
        text(&row["selector"]),
        text(&setup["name"]),
        text(&row["coordinator_name"]),
        text(&setup["direction"]),
        text(&setup["source"]),
        text(&setup["target"]),
        if status["running"] == true {
            "läuft"
        } else if status["enabled"] == true {
            "aktiv"
        } else {
            "pausiert"
        },
    )];
    if let Some(reason) = row["hold"].as_str() {
        lines.push(format!("  {}", one_line(reason)));
    }
    if !status["blocked"].is_null() {
        lines.push(format!("  Sicherheitsstopp: {}", status["blocked"]));
    }
    if status["last_when"].as_i64().is_some_and(|when| when > 0) {
        lines.push(format!(
            "  Letzter Lauf: {} · hierher {} · zur anderen Seite {} · gelöscht {} · Fehler {} · Konflikte {}",
            status["last_when"], status["last_to_own"], status["last_to_other"],
            status["last_deleted"], status["last_errors"], status["last_conflicts"],
        ));
    }
    if let Some(failure) = status["last_failure"].as_str() {
        lines.push(format!("  Letzter Fehler: {}", one_line(failure)));
    }
    if let Some(pending) = row["pending"].as_array() {
        for command in pending {
            lines.push(format!(
                "  Offen: {} ({})",
                text(&command["action"]["kind"]),
                text(&command["request_id"])
            ));
        }
    }
    if let Some(results) = row["results"].as_array() {
        for result in results {
            lines.push(format!(
                "  Ergebnis {} ({}): {}",
                text(&result["request_id"]),
                if result["ok"] == true {
                    "OK"
                } else {
                    "abgelehnt"
                },
                text(&result["message"]),
            ));
        }
    }
    if let Some(notes) = row["notes"].as_array() {
        lines.push(format!(
            "  {}",
            notes.iter().map(text).collect::<Vec<_>>().join(" · ")
        ));
    }
    lines
}

pub(super) fn candidates() -> Vec<clap_complete::CompletionCandidate> {
    let own = super::job_candidates();
    let records = PartnerStore::open_default().load().records;
    with_partners(own, &records)
}

pub(super) fn with_partners(
    mut own: Vec<clap_complete::CompletionCandidate>,
    records: &[PartnerRecord],
) -> Vec<clap_complete::CompletionCandidate> {
    own.extend(
        records
            .iter()
            .map(|record| clap_complete::CompletionCandidate::new(selector(record))),
    );
    own
}
