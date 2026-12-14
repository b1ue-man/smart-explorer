//! Output of `se project` (plan C7 „CLI“): `--json` prints the engine's
//! report unchanged as pretty JSON; the text is a short German summary of
//! the same report, one fact per line.
use std::io::Write;

use serde::Serialize;

use crate::project::cleanup::CleanupReport;
use crate::project::members::{JoinReport, LeaveReport, MemberReport};
use crate::project::{
    ConflictRecord, FreezeState, HubAnswer, PairFreeze, ProjectRecord, ProjectStatus,
    ProjectSummary, RequestResult, ResolveReport, Role, ShareCheck, StartReport, SubmitReport,
    WorkState,
};

/// The answer of `list` without projects.
const NO_PROJECTS: &str =
    "Keine Projekte – `se project create` legt eines an, `se project join` tritt einem bei.";
/// Prefix of a safety stop: only the user confirms it (`project wait`).
const BLOCKED: &str = "Sicherheitsstopp (nur der Nutzer bestätigt ihn)";

/// Prints `report` as pretty JSON, or the lines `text` makes of it.
pub(super) fn emit<T: Serialize>(
    out: &mut dyn Write,
    json: bool,
    report: &T,
    text: impl FnOnce(&T) -> Vec<String>,
) -> Result<(), String> {
    let printed = if json {
        serde_json::to_string_pretty(report).map_err(|error| error.to_string())?
    } else {
        text(report).join("\n")
    };
    writeln!(out, "{printed}").map_err(|error| format!("Ausgabe nicht schreibbar: {error}"))
}

/// `list`: one tab-separated line per project.
pub(super) fn list_lines(projects: &[ProjectSummary]) -> Vec<String> {
    if projects.is_empty() {
        return vec![NO_PROJECTS.into()];
    }
    projects
        .iter()
        .map(|project| {
            let mut line = format!(
                "{}\t{}\t{}\t{}\t{}\t{}",
                project.name,
                project.id,
                role_text(project.role),
                state_name_text(&project.state),
                devices_text(project.devices),
                project.folder
            );
            if let Some(goal) = &project.goal {
                line.push_str(&format!("\tAuftrag: {goal}"));
            }
            line
        })
        .collect()
}

/// `status`.
pub(super) fn status_lines(status: &ProjectStatus) -> Vec<String> {
    let mut lines = vec![
        format!(
            "Projekt {} ({}) – {}",
            status.name,
            status.id,
            role_text(status.role)
        ),
        format!("Ordner: {}", status.folder),
        format!("Hauptgerät: {}", status.hub),
        format!("Zustand: {}", state_text(&status.state)),
        format!("Arbeitsordner: {}", joined(&status.work_folders)),
    ];
    if !status.rules.is_empty() {
        lines.push(format!("Regeln: {}", status.rules.join(", ")));
    }
    lines.push(format!("Lesecache: {} min", status.cache_minutes));
    if status.state.is_active() {
        lines.push(quiet_text(status.host_quiet).into());
    }
    for device in &status.devices {
        lines.push(format!(
            "Gerät {} ({}){}: {}",
            device.label,
            device.device_id,
            if device.hub { ", Hauptgerät" } else { "" },
            device.connection
        ));
    }
    lines.extend(status.pairs.iter().map(pair_text));
    lines.extend(status.hub_answer.as_ref().map(answer_text));
    lines.extend(status.results.iter().map(result_text));
    lines.extend(status.conflicts.iter().map(conflict_text));
    lines.extend(prefixed("Setups des Hauptgeräts", &status.hub_setups));
    lines.extend(prefixed(BLOCKED, &status.blocked));
    lines.extend(share_lines(&status.shares));
    lines.extend(prefixed("Mehrdeutiger Ausschluss", &status.ambiguous));
    lines.extend(prefixed("Überlappendes Sync-Setup", &status.overlapping));
    lines.extend(prefixed("Abgelehnt", &status.refused));
    lines.extend(prefixed("Warnung", &status.warnings));
    lines
}

/// `create`, `remove-member`, `folders`, `rules`, `cache`: the project as
/// this device keeps it now.
pub(super) fn record_lines(headline: &str, record: &ProjectRecord) -> Vec<String> {
    let mut lines = vec![
        format!("{headline}: {} ({})", record.name, record.id),
        format!("Ordner: {}", record.root),
        format!("Rolle: {}", role_text(record.role)),
        format!("Arbeitsordner: {}", joined(record.work_folders())),
    ];
    if record.protection.is_active() {
        lines.push(format!("Schutz: {}", record.protection.label()));
    }
    if let Some(shared) = &record.shared {
        if !shared.rules.is_empty() {
            lines.push(format!("Regeln: {}", shared.rules.join(", ")));
        }
        lines.push(format!("Lesecache: {} min", shared.cache_minutes));
    }
    if record.is_hub() {
        let members: Vec<String> = record
            .members
            .iter()
            .map(|member| format!("{} ({})", member.label, member.device_id))
            .collect();
        lines.push(format!("Mitglieder: {}", joined(&members)));
    } else {
        let hub = record
            .shared
            .as_ref()
            .map(|shared| shared.hub_label.clone())
            .unwrap_or_else(|| record.hub_device_id.clone());
        lines.push(format!("Hauptgerät: {hub}"));
    }
    lines
}

/// `join`.
pub(super) fn join_lines(report: &JoinReport) -> Vec<String> {
    let mut lines = record_lines("Beigetreten", &report.record);
    lines.extend(share_lines(&report.shares));
    lines.extend(prefixed("Hinweis", &report.hints));
    lines
}

/// `add-member`.
pub(super) fn member_lines(report: &MemberReport) -> Vec<String> {
    let mut lines = record_lines("Mitglied aufgenommen", &report.record);
    lines.extend(share_lines(&report.shares));
    lines.extend(prefixed("Hinweis", &report.hints));
    lines
}

/// `leave`.
pub(super) fn leave_lines(project: &str, report: &LeaveReport) -> Vec<String> {
    let mut lines = vec![
        if report.dissolved {
            format!("Projekt {project} aufgelöst")
        } else {
            format!("Projekt {project} verlassen")
        },
        format!("Sync-Setups entfernt: {}", report.removed_setups),
        "Die Projektordner bleiben unverändert.".to_owned(),
    ];
    lines.extend(prefixed("Hinweis", &report.hints));
    lines
}

/// `cleanup`.
pub(super) fn cleanup_lines(report: &CleanupReport) -> Vec<String> {
    let mut lines = Vec::new();
    lines.extend(prefixed("Sync-Setup entfernt", &report.removed_setups));
    lines.extend(prefixed("Marke entfernt", &report.removed_marks));
    lines.extend(prefixed("Hinweis", &report.notes));
    if lines.is_empty() {
        lines.push("Nichts aufzuräumen.".into());
    }
    lines
}

/// `start`.
pub(super) fn start_lines(report: &StartReport) -> Vec<String> {
    let project = &report.project;
    let mut lines = vec![
        if report.joined {
            format!("Projekt {project}: dem laufenden Auftrag beigetreten")
        } else {
            format!("Projekt {project}: Auftrag gestartet")
        },
        format!("Zustand: {}", state_text(&report.state)),
        quiet_text(report.host_quiet).into(),
    ];
    lines.extend(report.pairs.iter().map(pair_text));
    lines.extend(report.hub_answer.as_ref().map(answer_text));
    lines.extend(prefixed("Abgewartet", &report.awaited_holders));
    lines.extend(prefixed("Hinweis", &report.notes));
    lines.push(format!("Hinweis: {}", report.reread_hint));
    lines
}

/// `submit`.
pub(super) fn submit_lines(report: &SubmitReport) -> Vec<String> {
    let mut lines = vec![
        format!("Projekt {}: abgegeben", report.project),
        format!("Zustand: {}", state_text(&report.state)),
    ];
    for run in &report.runs {
        lines.push(format!(
            "Abgleich {} mit {}: {}",
            run.folder, run.device_id, run.text
        ));
        if let Some(stop) = &run.blocked {
            lines.push(format!("{BLOCKED}: {stop}"));
        }
    }
    lines.extend(prefixed("Nicht abgeglichen", &report.skipped));
    lines.extend(prefixed(BLOCKED, &report.blocked));
    lines.extend(report.conflicts.iter().map(conflict_text));
    lines.extend(report.result.as_ref().map(result_text));
    lines.extend(prefixed("Hinweis", &report.notes));
    lines
}

/// `resolve`.
pub(super) fn resolve_lines(report: &ResolveReport) -> Vec<String> {
    let device = report
        .device
        .as_ref()
        .map(|device| format!(", Gerät {device}"))
        .unwrap_or_default();
    let mut lines = vec![
        format!(
            "Projekt {}: {} (keep {}{device}) – {}",
            report.project,
            report.path,
            report.keep.name(),
            if report.ok {
                "gelöst"
            } else {
                "nicht gelöst"
            }
        ),
        report.text.clone(),
        format!("Zustand: {}", state_text(&report.state)),
    ];
    lines.extend(report.conflicts.iter().map(conflict_text));
    lines
}

fn role_text(role: Role) -> &'static str {
    match role {
        Role::Hub => "Hauptgerät",
        Role::Member => "Mitglied",
    }
}

fn devices_text(count: usize) -> String {
    if count == 1 {
        "1 Gerät".into()
    } else {
        format!("{count} Geräte")
    }
}

/// The state name of `list` (`WorkState::name`).
fn state_name_text(name: &str) -> &str {
    match name {
        "idle" => "kein Auftrag",
        "active" => "Auftrag läuft",
        "submitting" => "Abgabe läuft",
        "submitted" => "Abgabe angefragt",
        "conflicts" => "Konflikte offen",
        other => other,
    }
}

fn state_text(state: &WorkState) -> String {
    match state {
        WorkState::Idle => "kein Auftrag".into(),
        WorkState::Active { goal, reason, .. } => {
            format!("Auftrag läuft – Ziel: {goal}; Grund: {reason}")
        }
        WorkState::Submitting { .. } => "Abgabe läuft".into(),
        WorkState::Submitted { .. } => "Abgabe angefragt, das Hauptgerät antwortet".into(),
        WorkState::Conflicts {
            conflicts,
            waiting_for_hub,
        } => format!(
            "offene Konflikte: {}{}",
            conflicts.len(),
            if *waiting_for_hub {
                " – eine Lösung wartet auf das Ende des Auftrags des Hauptgeräts"
            } else {
                ""
            }
        ),
    }
}

fn quiet_text(quiet: bool) -> &'static str {
    if quiet {
        "Andere Geräte schreiben nicht mehr in die Arbeitsordner."
    } else {
        "Eine Übertragung eines anderen Geräts in einen Arbeitsordner läuft noch."
    }
}

fn pair_text(pair: &PairFreeze) -> String {
    let state = match &pair.state {
        FreezeState::Confirmed => "eingefroren".to_owned(),
        FreezeState::Pending { cause } => format!("ausstehend – {cause}"),
    };
    format!(
        "Paar {} ({}, Arbeitsordner {}): {state}",
        pair.job_id, pair.device_id, pair.folder
    )
}

fn answer_text(answer: &HubAnswer) -> String {
    if answer.confirmed {
        "Antwort des Hauptgeräts: bestätigt".into()
    } else if answer.cause.is_empty() {
        "Antwort des Hauptgeräts: ausstehend".into()
    } else {
        format!("Antwort des Hauptgeräts: ausstehend – {}", answer.cause)
    }
}

fn result_text(result: &RequestResult) -> String {
    format!(
        "Ergebnis {}: {} – {}{}",
        result.kind,
        if result.ok {
            "erfolgreich"
        } else {
            "abgelehnt"
        },
        result.text,
        if result.waiting {
            " (wartet auf das Ende des Auftrags des Hauptgeräts)"
        } else {
            ""
        }
    )
}

fn conflict_text(conflict: &ConflictRecord) -> String {
    let interrupted = conflict
        .interrupted
        .as_ref()
        .map(|choice| format!(", unterbrochene Lösung: {choice}"))
        .unwrap_or_default();
    format!(
        "Konflikt: {} mit {} ({}{interrupted})",
        conflict.project_path(),
        conflict.device_label,
        conflict.detail
    )
}

fn share_lines(shares: &ShareCheck) -> Vec<String> {
    let mut lines = Vec::new();
    lines.extend(prefixed("Freigabe", &shares.missing));
    lines.extend(prefixed("Schreibt ebenfalls", &shares.other_writers));
    lines.extend(prefixed("Liest, kein Mitglied", &shares.other_readers));
    lines.extend(prefixed("Warnung", &shares.warnings));
    lines
}

/// One line „<label>: <item>“ per item.
fn prefixed<'a>(label: &'a str, items: &'a [String]) -> impl Iterator<Item = String> + 'a {
    items.iter().map(move |item| format!("{label}: {item}"))
}

fn joined(items: &[String]) -> String {
    if items.is_empty() {
        "keine".into()
    } else {
        items.join(", ")
    }
}
