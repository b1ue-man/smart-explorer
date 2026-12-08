//! Inputs and status texts of the detail in the window „Projekte“ (Project
//! Sync M9): split from `projects_ui_detail.rs` to keep it under 500 lines.
use super::*;

/// A one-line input over the whole width.
pub(in crate::app) fn line_edit(ui: &mut egui::Ui, text: &mut String, hint: &str) {
    let edit = egui::TextEdit::singleline(text).hint_text(hint);
    ui.add(edit.desired_width(f32::INFINITY));
}

/// A three-line input over the whole width.
pub(in crate::app) fn text_area(ui: &mut egui::Ui, text: &mut String) {
    let edit = egui::TextEdit::multiline(text).desired_rows(3);
    ui.add(edit.desired_width(f32::INFINITY));
}

/// A small muted line.
pub(super) fn note(ui: &mut egui::Ui, text: impl Into<String>) {
    let muted = theme::muted(ui);
    ui.label(RichText::new(text).small().color(muted));
}

/// A line in the success or the warning colour.
pub(super) fn shown(ui: &mut egui::Ui, (good, text): (bool, String)) {
    let color = match good {
        true => theme::success(ui),
        false => theme::warning(ui),
    };
    ui.colored_label(color, text);
}

/// A choice among the accepted direct contacts (C1 „Nur Direktkontakte“).
pub(in crate::app) fn contact_combo(
    ui: &mut egui::Ui,
    id: &str,
    selected: &mut String,
    contacts: &[(String, String)],
) {
    if contacts.is_empty() {
        ui.colored_label(theme::warning(ui), NO_CONTACTS);
        return;
    }
    let current = contacts
        .iter()
        .find(|(contact, _)| contact.as_str() == selected.as_str())
        .map_or("Direktkontakt wählen …", |(_, name)| name.as_str());
    egui::ComboBox::from_id_salt(id)
        .selected_text(current)
        .show_ui(ui, |ui| {
            for (contact, name) in contacts {
                let text = format!("{name} ({contact})");
                ui.selectable_value(selected, contact.clone(), text);
            }
        });
}

pub(in crate::app) fn role_text(role: Role) -> &'static str {
    match role {
        Role::Hub => "Hauptgerät",
        Role::Member => "Mitglied",
    }
}

/// A state name of the project list (`WorkState::name`).
pub(in crate::app) fn state_name_text(name: &str) -> &str {
    match name {
        "idle" => "kein Auftrag",
        "active" => "Auftrag läuft",
        "submitting" => "Abgabe läuft",
        "submitted" => "Abgabe angefragt",
        "conflicts" => "Konflikte",
        other => other,
    }
}

pub(super) fn state_text(state: &WorkState) -> String {
    match state {
        WorkState::Idle => IDLE.into(),
        WorkState::Active { goal, reason, .. } => {
            format!("Auftrag läuft – Ziel: {goal}; Grund: {reason}")
        }
        WorkState::Submitting { .. } => SUBMITTING.into(),
        WorkState::Submitted { .. } => SUBMITTED.into(),
        // `holds_sessions` is false while a resolve waits for the hub.
        WorkState::Conflicts { .. } if state.holds_sessions() => CONFLICTS.into(),
        WorkState::Conflicts { .. } => CONFLICTS_WAIT.into(),
    }
}

/// The open conflicts of a status: the known list, else those of the work state.
pub(super) fn open_conflicts(status: &ProjectStatus) -> &[ConflictRecord] {
    match &status.state {
        WorkState::Conflicts { conflicts, .. } if status.conflicts.is_empty() => conflicts,
        _ => &status.conflicts,
    }
}

pub(super) fn device_label<'a>(status: &'a ProjectStatus, id: &'a str) -> &'a str {
    status
        .devices
        .iter()
        .find(|device| device.device_id == id)
        .map_or(id, |device| device.label.as_str())
}

/// What the hub last read of a member, when it matters.
pub(super) fn seen_text(seen: &MemberSeen) -> Option<(bool, String)> {
    match (seen.left, seen.frozen, seen.ever_valid) {
        (true, ..) => Some((false, "hat das Projekt verlassen".into())),
        (_, true, _) => Some((true, format!("Auftrag läuft: {}", seen.goal))),
        (.., false) => Some((false, "noch kein gültiger Zustand gelesen".into())),
        _ => None,
    }
}

pub(super) fn freeze_text(state: &FreezeState) -> (bool, String) {
    match state {
        FreezeState::Confirmed => (true, "bestätigt".into()),
        FreezeState::Pending { cause } => (false, format!("ausstehend: {cause}")),
    }
}

/// The hub's answer to the order `who` names.
pub(super) fn answer_text(answer: &HubAnswer, who: &str) -> (bool, String) {
    match (answer.confirmed, answer.cause.as_str()) {
        (true, _) => (true, format!("{who}: bestätigt")),
        (false, "") => (false, format!("{who}: ausstehend")),
        (false, cause) => (false, format!("{who}: ausstehend – {cause}")),
    }
}
