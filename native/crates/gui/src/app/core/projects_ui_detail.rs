//! Detail of the selected project in the window „Projekte“ (Project Sync M9, plan C7 „Desktop“).
//! Draws only the cached status; every engine call goes back to the window as a [`UiAsk`].
use super::prelude::*;
use super::projects_state::{
    allowed, folder_lines, parse_minutes, rule_lines, Drafts, Gates, ProjectAction as Act,
    ProjectJob, Running, UiAsk,
};
use crate::app::theme;
use crate::project::{
    ConflictRecord, FreezeState, HubAnswer, Keep, MemberSeen, ProjectStatus, Role, WorkState,
    MAX_CACHE_MINUTES, MIN_CACHE_MINUTES,
};
use std::sync::atomic::Ordering;

#[path = "projects_ui_text.rs"]
mod text;
use text::{
    answer_text, device_label, freeze_text, note, open_conflicts, seen_text, shown, state_text,
};
pub(in crate::app) use text::{contact_combo, line_edit, role_text, state_name_text, text_area};

type Ask = Option<UiAsk>;
type Ready = Result<(), &'static str>;

const OPEN_HINT: &str = "Neuer Tab mit der zusammengeführten Sicht aller Geräte \
(`project://<ID>/`): liest alle Geräte, schreibt nur in den Projektordner dieses Geräts.";
const FOLDER_HINT: &str = "Neuer Tab im Projektordner dieses Geräts – die lokale Dateiansicht mit \
Vorschau, Umbenennen und Papierkorb.";
const IDLE: &str = "Kein Auftrag – die Arbeitsordner gleichen laufend ab.";
const SUBMITTING: &str = "Abgabe läuft – Schreiben in die Arbeitsordner wartet auf ihr Ende.";
const SUBMITTED: &str = "Abgabe angefragt – das Hauptgerät antwortet.";
const SUBMIT_HALTED: &str = "Abgabe unterbrochen – Schreiben in die Arbeitsordner wartet, bis \
„Abgabe fortsetzen“ sie beendet.";
const CONFLICTS: &str = "Offene Konflikte – lösen, oder einen neuen Auftrag starten.";
const CONFLICTS_WAIT: &str = "Offene Konflikte – die Lösung wartet auf das Hauptgerät.";
const HOST_QUIET: &str = "Share-Host ruhig: kein anderes Gerät schreibt mehr hinein.";
const HOST_BUSY: &str = "Share-Host noch nicht ruhig: andere Geräte können noch schreiben.";
const GOAL_AND_REASON: &str = "Ziel und Grund angeben.";
const ORDER_HINT: &str = "Starten friert die Arbeitsordner dieses Geräts ein; die anderen Geräte \
schreiben bis zur Abgabe nicht hinein. Abgeben gleicht ab und meldet Konflikte.";
const KEEPS: [(Keep, &str, &str); 3] = [
    (Keep::This, "Diese Fassung behalten", KEEP_THIS),
    (Keep::Other, "Andere Fassung behalten", KEEP_OTHER),
    (Keep::Both, "Beide behalten", KEEP_BOTH),
];
const KEEP_THIS: &str = "Die Fassung dieses Geräts bleibt.";
const KEEP_OTHER: &str = "Die Fassung des anderen Geräts bleibt.";
const KEEP_BOTH: &str = "Eine Fassung bleibt unter dem Namen, die andere wird beidseitig zur \
Konfliktkopie.";
const REMOVE_HINT: &str = "Entfernt das Gerät mit seinen Sync-Setups aus dem Projekt.";
const MEMBER_FOLDER: &str = "Ordner des Mitglieds: share://direct/<Kontakt>/<Freigabe>/<Pfad> \
(leer = in seinen Freigaben suchen)";
const ADD_MEMBER_HINT: &str = "Das Mitglied tritt zuerst auf seinem Gerät bei („Beitreten“); \
hier wird seine Aufnahme bestätigt.";
const NO_CONTACTS: &str = "Keine angenommenen Direktkontakte – zuerst über „Share-Server \
verbinden“ einen Direktkontakt annehmen.";
const BLOCKED_HINT: &str = "Sicherheitsstopps bestätigt nur der Nutzer, im Fenster „Sync-Setups“.";
const UNCHANGED: &str = "Keine Änderung.";
const MEMBER_SETTINGS: &str = "Arbeitsordner, Regeln und Lesecache ändert das Hauptgerät.";
const CACHE_HINT: &str = "so lange gilt eine von einem anderen Gerät geholte Datei im Lesecache.";
const DISSOLVE_HINT: &str = "Löst das Projekt auf, auch für die Mitglieder: Sync-Setups und \
Marken werden entfernt, die Ordner bleiben unverändert, die Freigaben entfernt der Nutzer.";
const LEAVE_HINT: &str = "Dieses Gerät verlässt das Projekt; der Ordner bleibt unverändert.";

/// What the detail draws besides the drafts.
pub(in crate::app) struct DetailInput<'a> {
    pub(in crate::app) status: &'a ProjectStatus,
    pub(in crate::app) gates: Gates<'a>,
    pub(in crate::app) contacts: &'a [(String, String)],
    pub(in crate::app) running: Option<&'a Running>,
    pub(in crate::app) stale: bool,
}

/// Draws the detail; returns what the user asked for.
pub(in crate::app) fn detail(ui: &mut egui::Ui, input: &DetailInput, drafts: &mut Drafts) -> Ask {
    let mut ask = None;
    header(ui, input, &mut ask);
    order(ui, input, drafts, &mut ask);
    conflicts(ui, input, &mut ask);
    devices(ui, input, drafts, &mut ask);
    hints(ui, input.status, &mut ask);
    settings(ui, input, drafts, &mut ask);
    leave(ui, input, drafts, &mut ask);
    ask
}

fn header(ui: &mut egui::Ui, input: &DetailInput, ask: &mut Ask) {
    let status = input.status;
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(&status.name).strong().size(16.0));
        ui.colored_label(theme::muted(ui), role_text(status.role));
        if input.stale {
            ui.spinner();
            ui.colored_label(theme::muted(ui), "wird aktualisiert …");
        }
    });
    note(ui, format!("Projektordner: {}", status.folder));
    if status.role == Role::Member {
        note(ui, format!("Hauptgerät: {}", status.hub));
    }
    ui.horizontal_wrapped(|ui| {
        let view = gated(ui, &input.gates, Act::Open, "Projekt öffnen", Ok(()));
        if view.on_hover_text(OPEN_HINT).clicked() {
            *ask = Some(UiAsk::OpenView);
        }
        let folder = gated(ui, &input.gates, Act::Open, "Ordner öffnen", Ok(()));
        if folder.on_hover_text(FOLDER_HINT).clicked() {
            *ask = Some(UiAsk::OpenFolder(status.folder.clone()));
        }
    });
    if let Some(run) = input.running {
        ui.horizontal_wrapped(|ui| {
            ui.spinner();
            ui.label(format!("{} läuft …", run.label));
            if let Some(cancel) = &run.cancel {
                let asked = cancel.load(Ordering::Acquire);
                let stop = ui.add_enabled(!asked, egui::Button::new("Abbrechen"));
                if stop.clicked() {
                    cancel.store(true, Ordering::Release);
                }
            }
        });
    }
}

fn order(ui: &mut egui::Ui, input: &DetailInput, drafts: &mut Drafts, ask: &mut Ask) {
    let status = input.status;
    theme::section(ui, "AUFTRAG");
    // A hub's `Submitting` that no process runs (Tor 2 R4-B-02).
    let state = match status.submit_interrupted {
        true => SUBMIT_HALTED.to_owned(),
        false => state_text(&status.state),
    };
    ui.label(state);
    if status.state.is_active() {
        let quiet = status.host_quiet;
        let text = if quiet { HOST_QUIET } else { HOST_BUSY };
        shown(ui, (quiet, text.to_owned()));
    }
    if let Some(answer) = &status.hub_answer {
        shown(ui, answer_text(answer, "Auftrag beim Hauptgerät"));
    }
    // The fields wherever starting is offered, also with open conflicts (A-29,
    // Tor 2 W-9); a running action only locks the button.
    if allowed(status, Act::Start).is_ok() {
        line_edit(ui, &mut drafts.goal, "Ziel des Auftrags (Pflicht)");
        line_edit(ui, &mut drafts.reason, "Grund des Auftrags (Pflicht)");
    }
    ui.horizontal_wrapped(|ui| {
        let missing = drafts.goal.trim().is_empty() || drafts.reason.trim().is_empty();
        let ready = need(missing, GOAL_AND_REASON);
        let start = gated(ui, &input.gates, Act::Start, "Auftrag starten", ready);
        if start.clicked() {
            *ask = Some(UiAsk::Run(ProjectJob::Start {
                goal: drafts.goal.trim().to_owned(),
                reason: drafts.reason.trim().to_owned(),
            }));
        }
        let label = match status.submit_interrupted {
            true => "Abgabe fortsetzen",
            false => "Abgeben",
        };
        let submit = gated(ui, &input.gates, Act::Submit, label, Ok(()));
        if submit.clicked() {
            *ask = Some(UiAsk::Run(ProjectJob::Submit));
        }
    });
    note(ui, ORDER_HINT);
    // The last results, newest first (a member's submit and resolve end here).
    for result in status.results.iter().rev().take(3) {
        let kind = match result.kind.as_str() {
            "submit" => "Abgabe",
            "resolve" => "Lösung",
            other => other,
        };
        let waiting = if result.waiting { " (wartet)" } else { "" };
        let line = format!("{kind}{waiting}: {}", result.text);
        shown(ui, (result.ok, line));
    }
}

fn conflicts(ui: &mut egui::Ui, input: &DetailInput, ask: &mut Ask) {
    let open = open_conflicts(input.status);
    if open.is_empty() {
        return;
    }
    theme::section(ui, &format!("KONFLIKTE ({})", open.len()));
    for conflict in open {
        ui.group(|ui| {
            ui.label(RichText::new(conflict.project_path()).strong());
            let other = format!("mit {} · {}", conflict.device_label, conflict.detail);
            note(ui, other);
            if let Some(choice) = &conflict.interrupted {
                let text = format!("Unterbrochene Lösung „{choice}“ – erneut lösen.");
                ui.colored_label(theme::warning(ui), text);
            }
            ui.horizontal_wrapped(|ui| {
                for (keep, label, hint) in KEEPS {
                    let button = gated(ui, &input.gates, Act::Resolve, label, Ok(()));
                    if button.on_hover_text(hint).clicked() {
                        *ask = Some(UiAsk::Run(ProjectJob::Resolve {
                            path: conflict.project_path(),
                            keep,
                            device: conflict.device_id.clone(),
                        }));
                    }
                }
            });
        });
    }
}

fn devices(ui: &mut egui::Ui, input: &DetailInput, drafts: &mut Drafts, ask: &mut Ask) {
    let status = input.status;
    let hub = status.role == Role::Hub;
    theme::section(ui, "GERÄTE");
    if status.devices.is_empty() {
        note(ui, "Noch keine weiteren Geräte.");
    }
    for device in &status.devices {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(&device.label).strong());
            if device.hub {
                ui.colored_label(theme::muted(ui), "Hauptgerät");
            }
            let connected = device.connection == "verbunden";
            shown(ui, (connected, device.connection.clone()));
            if let Some(seen) = device.seen.as_ref().and_then(seen_text) {
                shown(ui, seen);
            }
            if let Some(answer) = &device.answer {
                shown(ui, answer_text(answer, "Auftrag des Mitglieds"));
            }
            if hub && !device.hub {
                remove_member(ui, &input.gates, drafts, &device.device_id, ask);
            }
        });
    }
    if !status.pairs.is_empty() {
        ui.label(RichText::new("Paare des Auftrags").small().strong());
    }
    for pair in &status.pairs {
        ui.horizontal_wrapped(|ui| {
            let other = device_label(status, &pair.device_id);
            ui.label(format!("{} ⇄ {other}", pair.folder));
            shown(ui, freeze_text(&pair.state));
        });
    }
    if hub {
        add_member(ui, input, drafts, ask);
    }
}

fn remove_member(ui: &mut egui::Ui, gates: &Gates, drafts: &mut Drafts, id: &str, ask: &mut Ask) {
    if drafts.confirm_remove.as_deref() != Some(id) {
        let remove = gated(ui, gates, Act::RemoveMember, "Entfernen …", Ok(()));
        if remove.on_hover_text(REMOVE_HINT).clicked() {
            drafts.confirm_remove = Some(id.to_owned());
        }
        return;
    }
    let confirm = gated(ui, gates, Act::RemoveMember, "Wirklich entfernen", Ok(()));
    if confirm.clicked() {
        let device = id.to_owned();
        *ask = Some(UiAsk::Run(ProjectJob::RemoveMember { device }));
    }
    if ui.small_button("Nein").clicked() {
        drafts.confirm_remove = None;
    }
}

fn add_member(ui: &mut egui::Ui, input: &DetailInput, drafts: &mut Drafts, ask: &mut Ask) {
    ui.label(RichText::new("Mitglied hinzufügen").small().strong());
    contact_combo(ui, "projects_member", &mut drafts.contact, input.contacts);
    line_edit(ui, &mut drafts.member_folder, MEMBER_FOLDER);
    let ready = need(drafts.contact.is_empty(), "Direktkontakt wählen.");
    let add = gated(ui, &input.gates, Act::AddMember, "Hinzufügen", ready);
    if add.clicked() {
        let folder = drafts.member_folder.trim();
        *ask = Some(UiAsk::Run(ProjectJob::AddMember {
            contact: drafts.contact.clone(),
            folder: (!folder.is_empty()).then(|| folder.to_owned()),
        }));
    }
    note(ui, ADD_MEMBER_HINT);
}

fn hints(ui: &mut egui::Ui, status: &ProjectStatus, ask: &mut Ask) {
    if !status.hub_setups.is_empty() {
        theme::section(ui, "SETUPS DES HAUPTGERÄTS");
        for line in &status.hub_setups {
            ui.label(line);
        }
        if ui.button("Gegenstücke verwalten").clicked() {
            *ask = Some(UiAsk::SyncSetups);
        }
    }
    if !status.blocked.is_empty() {
        theme::section(ui, "SICHERHEITSSTOPPS");
        for line in &status.blocked {
            ui.colored_label(theme::warning(ui), line);
        }
        let open = ui.button("Sync-Setups öffnen").on_hover_text(BLOCKED_HINT);
        if open.clicked() {
            *ask = Some(UiAsk::SyncSetups);
        }
    }
    let shares = &status.shares;
    let named = [
        (
            "In den Projektordner schreiben auch: ",
            &shares.other_writers,
        ),
        ("Den Projektordner sehen auch: ", &shares.other_readers),
        (
            "Sync-Setups ohne Projekt in Arbeitsordnern: ",
            &status.overlapping,
        ),
    ];
    let mut lines = shares.missing.clone();
    for (lead, names) in named.into_iter().filter(|(_, names)| !names.is_empty()) {
        lines.push(format!("{lead}{}", names.join(", ")));
    }
    // Each entry carries its own rule to include it again.
    for entry in &status.ambiguous {
        lines.push(format!("Ausgeschlossen mit mehrdeutigem Namen: {entry}"));
    }
    let rest = [&shares.warnings, &status.refused, &status.warnings];
    lines.extend(rest.into_iter().flatten().cloned());
    if !lines.is_empty() {
        theme::section(ui, "FREIGABEN UND HINWEISE");
    }
    for line in lines {
        ui.colored_label(theme::warning(ui), line);
    }
}

fn settings(ui: &mut egui::Ui, input: &DetailInput, drafts: &mut Drafts, ask: &mut Ask) {
    let status = input.status;
    let gates = &input.gates;
    theme::section(ui, "EINSTELLUNGEN");
    if status.role == Role::Member {
        note(ui, MEMBER_SETTINGS);
        let folders = status.work_folders.join(", ");
        note(ui, format!("Arbeitsordner: {folders}"));
        note(ui, format!("Regeln: {}", status.rules.join(" · ")));
        note(ui, format!("Lesecache: {} min", status.cache_minutes));
        return;
    }
    ui.label("Arbeitsordner – eine Zeile je Ordner, „.“ = ganzer Projektordner");
    text_area(ui, &mut drafts.work_folders);
    let folders = folder_lines(&drafts.work_folders);
    let ready = need(folders == status.work_folders, UNCHANGED);
    let save = gated(ui, gates, Act::WorkFolders, "Speichern", ready);
    if save.clicked() {
        *ask = Some(UiAsk::Run(ProjectJob::WorkFolders(folders)));
    }
    ui.label("Regeln – gitignore-Form, eine Zeile je Regel");
    text_area(ui, &mut drafts.rules);
    let rules = rule_lines(&drafts.rules);
    let ready = need(rules == status.rules, UNCHANGED);
    if gated(ui, gates, Act::Rules, "Speichern", ready).clicked() {
        *ask = Some(UiAsk::Run(ProjectJob::Rules(rules)));
    }
    ui.horizontal_wrapped(|ui| {
        ui.label("Lesecache (Minuten)");
        let edit = egui::TextEdit::singleline(&mut drafts.cache_minutes);
        let edit = edit.desired_width(60.0);
        let range = format!("{MIN_CACHE_MINUTES}–{MAX_CACHE_MINUTES} min: {CACHE_HINT}");
        ui.add(edit).on_hover_text(range);
        let minutes = parse_minutes(&drafts.cache_minutes);
        let same = minutes == Ok(status.cache_minutes);
        let ready = minutes.and(need(same, UNCHANGED));
        let save = gated(ui, gates, Act::CacheMinutes, "Speichern", ready);
        if let (true, Ok(value)) = (save.clicked(), minutes) {
            *ask = Some(UiAsk::Run(ProjectJob::CacheMinutes(value)));
        }
    });
}

fn leave(ui: &mut egui::Ui, input: &DetailInput, drafts: &mut Drafts, ask: &mut Ask) {
    let gates = &input.gates;
    let (label, warning) = match input.status.role {
        Role::Hub => ("Projekt auflösen …", DISSOLVE_HINT),
        Role::Member => ("Projekt verlassen …", LEAVE_HINT),
    };
    ui.separator();
    if !drafts.confirm_leave {
        if gated(ui, gates, Act::Leave, label, Ok(())).clicked() {
            drafts.confirm_leave = true;
        }
        return;
    }
    ui.colored_label(theme::warning(ui), warning);
    ui.horizontal(|ui| {
        let confirm = gated(ui, gates, Act::Leave, "Ja, ausführen", Ok(()));
        if confirm.clicked() {
            *ask = Some(UiAsk::Run(ProjectJob::Leave));
        }
        if ui.button("Abbrechen").clicked() {
            drafts.confirm_leave = false;
        }
    });
}

/// The button of `act`, disabled with the reason when gate or `ready` refuse.
fn gated(ui: &mut egui::Ui, gates: &Gates, act: Act, label: &str, ready: Ready) -> egui::Response {
    let check = gates.check(act).and(ready);
    let response = ui.add_enabled(check.is_ok(), egui::Button::new(label));
    match check {
        Ok(()) => response,
        Err(reason) => response.on_disabled_hover_text(reason),
    }
}

fn need(missing: bool, reason: &'static str) -> Ready {
    (!missing).then_some(()).ok_or(reason)
}
