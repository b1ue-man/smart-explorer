//! Adaptive layout shared by local and coordinator-owned drafts.
//! Values and validation remain in the editor and its edit policy.
use super::JobEditorPage::{self, *};
use crate::app::dialog_geometry::dialog_regions;
use crate::app::theme;
use eframe::egui;

pub(in crate::app) fn target(message: &str) -> (JobEditorPage, &'static str) {
    // Match the existing validation vocabulary in the same order as the
    // page links. The second component identifies a control, never a value.
    const RULES: &[(&str, JobEditorPage, &str)] = &[
        ("aktiven Zeit", Schedule, "active_from"),
        ("Intervall", Schedule, "Intervall (min)"),
        ("Uhrzeit", Schedule, "cal_time"),
        ("Tag im Monat", Schedule, "Tag im Monat"),
        ("Verzögerung", Schedule, "Verzögerung (s)"),
        ("Höchstwartezeit", Schedule, "Höchstwartezeit (s)"),
        ("Abfrageintervall", Schedule, "Abfrageintervall (s)"),
        ("Kontroll-Lauf", Schedule, "Kontroll-Lauf (s)"),
        ("Vollprüfung", Schedule, "Vollprüfung des Ziels (s)"),
        ("Zeit-Toleranz", Versions, "Zeit-Toleranz (s)"),
        ("Aufbewahrung", Versions, "Aufbewahrung (Tage)"),
        ("Versionen behalten", Versions, "Versionen behalten"),
        ("Mindestzahl an Löschungen", Versions, "max_delete_min"),
        ("Lösch-Schutz", Versions, "max_delete"),
        ("Ignoriermuster", Filter, "ignore"),
        ("Maximalgröße", Filter, "filter_max_size_kb"),
        ("größe", Filter, "filter_min_size_kb"),
        ("Mindestalter", Filter, "filter_min_age_days"),
        ("Maximales Alter", Filter, "filter_max_age_days"),
        ("Bandbreite", Transfer, "bwlimit_kbps"),
        ("Parallele Übertragungen", Transfer, "max_transfers"),
        ("Wiederholungspause", Transfer, "retry_delay_secs"),
        ("Wiederholung", Transfer, "retries"),
        ("Quelle", General, "source"),
        ("Ziel", General, "target"),
    ];
    let (page, field) = RULES.iter().find(|(needle, _, _)| message.contains(needle))
        .map_or((General, "name"), |&(_, page, field)| (page, field));
    match field {
        "max_delete" if message.contains('%') || message.contains("Prozent") =>
            (page, "max_delete_pct"),
        "active_from" if message.contains("Ende") => (page, "active_to"),
        "retries" if message.contains("Pause") => (page, "retry_delay_secs"),
        _ => (page, field),
    }
}

fn jump_id(ui: &egui::Ui) -> egui::Id {
    egui::Id::new((ui.layer_id(), "job_error_field"))
}

pub(in crate::app) fn edit(ui: &mut egui::Ui, name: &str, widget: egui::TextEdit<'_>) {
    let id = egui::Id::new((ui.layer_id(), "job_setting", name));
    let response = ui.add(widget.id(id));
    let jump = jump_id(ui);
    if response.enabled() && ui.data(|d| d.get_temp::<&'static str>(jump)) == Some(name) {
        response.request_focus();
        response.scroll_to_me(Some(egui::Align::Center));
    }
}

pub(super) fn page(
    ui: &mut egui::Ui,
    page: JobEditorPage,
    render: impl FnOnce(&mut egui::Ui),
) {
    let label = match page {
        General => "Eigener Ordner (A)",
        Schedule => "Vollprüfung des Ziels (s)",
        Versions => "Aufbewahrung (Tage)",
        Filter => "Eingehängte Dateisysteme",
        Transfer => "Befehl bei Abbruch",
    };
    let label = egui::WidgetText::from(label).into_galley(
        ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Body,
    );
    // 360 is the desired width of the longest text fields on the pages.
    if ui.available_width() < label.size().x + 10.0 + 360.0 {
        ui.vertical(render);
    } else {
        egui::Grid::new(("job_editor_grid", page as u8))
            .num_columns(2)
            .spacing([10.0, 8.0])
            .show(ui, render);
    }
}

/// Run the page (including its validation) once, before interpreting Save.
/// Even with several wrapped messages the error jump and actions stay put.
pub(in crate::app) fn form<T>(
    ui: &mut egui::Ui,
    page: &mut JobEditorPage,
    save: &str,
    notice: Option<(&str, egui::Color32)>,
    enabled: bool,
    render: impl FnOnce(&mut egui::Ui, JobEditorPage) -> Result<T, String>,
) -> (Option<T>, bool) {
    let header = dialog_regions::actions_height(ui, &JobEditorPage::ALL.map(|p| p.label()));
    let gap = ui.spacing().item_spacing.y;
    let row = ui.spacing().interact_size.y;
    let footer = row + gap + dialog_regions::actions_height(ui, &[save, "Abbrechen"]);
    let mut selected = *page;
    let result = dialog_regions::show(ui, ("job_editor_scroll", *page as u8), header, footer,
        |ui, regions| {
            let validation = regions.body(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for candidate in JobEditorPage::ALL {
                        ui.selectable_value(&mut selected, candidate, candidate.label());
                    }
                });
                selected
            }, |ui, active| {
                let validation = render(ui, active);
                let jump = jump_id(ui);
                ui.data_mut(|d| d.remove::<&'static str>(jump));
                if let Err(message) = &validation {
                    let link = format!("→ {}", JobEditorPage::for_error(message).label());
                    let link_width = egui::WidgetText::from(link).into_galley(
                        ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Button,
                    ).size().x + 2.0 * ui.spacing().button_padding.x + ui.spacing().item_spacing.x;
                    let message_width = egui::WidgetText::from(message.as_str()).into_galley(
                        ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Body,
                    ).size().x;
                    if dialog_regions::label_height(ui, message) > row
                        || link_width + message_width > ui.available_width()
                    {
                        ui.colored_label(theme::danger(ui), message);
                    }
                }
                if let Some((text, color)) = notice {
                    ui.colored_label(color, text);
                }
                validation
            });
            ui.horizontal(|ui| {
                let issue = validation.as_ref().err();
                if let Some(error) = issue.filter(|e| e.as_str() != "Keine Änderungen.") {
                    let target_page = JobEditorPage::for_error(error);
                    if ui.button(format!("→ {}", target_page.label())).clicked() {
                        selected = target_page;
                        let jump = jump_id(ui);
                        ui.data_mut(|d| d.insert_temp(jump, target(error).1));
                        ui.ctx().request_repaint();
                    }
                }
                let detail = issue.map(|e| (e.as_str(), theme::danger(ui))).or(notice);
                if let Some((text, color)) = detail {
                    ui.add(egui::Label::new(egui::RichText::new(text).color(color)).truncate())
                        .on_hover_text(text);
                }
            });
            ui.horizontal_wrapped(|ui| {
                let commit = ui.add_enabled(
                    enabled && validation.is_ok(), egui::Button::new(save),
                ).clicked();
                let cancel = ui.button("Abbrechen").clicked();
                (if commit { validation.ok() } else { None }, cancel)
            }).inner
        },
    );
    *page = selected;
    result
}
