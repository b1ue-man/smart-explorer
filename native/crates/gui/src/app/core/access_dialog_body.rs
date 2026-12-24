//! Same layout and press/release contract for a device and room members.
//! Only the callers own grant application and the revision-checked worker.
use super::super::programs_ui::{controls, notes};
use super::AccessDraft;
use crate::app::dialog_geometry::dialog_regions;
use crate::app::theme;
use crate::share::ExecProviderStatus;
use eframe::egui::{self, RichText};

pub(in super::super) enum Choice {
    Apply,
    Cancel,
    None,
}

type Member<'a> = (&'a str, &'a str, u64);

fn label(draft: &AccessDraft, user: &str, members: Option<&[Member<'_>]>) -> String {
    let Some(members) = members else {
        return draft.confirm_label(user);
    };
    let count = members.len();
    let allows = draft.decisions.iter()
        .any(|(capability, decision)| !capability.requires_context() && decision.is_on());
    if allows {
        format!("Gewählte Befehls- und Bildschirmrechte für {count} Mitglieder erlauben")
    } else {
        format!("Befehle, Terminal und Bildschirmrechte für {count} Mitglieder entziehen")
    }
}

pub(in super::super) fn show(
    ui: &mut egui::Ui,
    draft: &mut AccessDraft,
    provider: &ExecProviderStatus,
    active: bool,
    members: Option<&[Member<'_>]>,
    now: i64,
) -> Choice {
    let title = label(draft, &provider.user_label, members);
    let footer = dialog_regions::actions_height(ui, &[&title, "Abbrechen"]);
    let key = egui::Id::new(("access_controls", &draft.key));
    dialog_regions::show(ui, key, 0.0, footer, |ui, regions| {
        let blocked = regions.body(ui, |_| (), |ui, ()| {
            ui.strong(&draft.title);
            if let Some(members) = members {
                let names: Vec<_> = members.iter().map(|m| m.1).collect();
                ui.label(format!(
                    "Gilt für {} zugelassene Mitglieder: {}.", names.len(), names.join(", ")
                ));
                let scope = "Jedes Mitglied erhält ein eigenes Recht. Später zugelassene Mitglieder erhalten nichts.";
                ui.label(RichText::new(scope).small().color(theme::muted(ui)));
            }
            controls(ui, draft, &provider.user_label, crate::share::exec_run_as_supported());
            ui.separator();
            let subject = if members.is_some() { "Jedes Mitglied" } else { &draft.title };
            for note in notes(draft, subject, provider, now) {
                ui.colored_label(theme::danger(ui), note);
            }
            let problem = if members.is_some() {
                ui.label("Laufende Befehle eines Mitglieds enden, wenn die Änderung seine Rechte einschränkt.");
                draft.problem(provider, active, now)
            } else {
                draft.blocker(provider, active, now)
            };
            if let Some(reason) = &problem {
                ui.label(RichText::new(reason).color(theme::muted(ui)));
            }
            if members.is_none() {
                crate::app::settings_form::status(ui, false, None, draft.save_error.as_deref());
            }
            problem.is_some() || members.is_some_and(|m| m.is_empty())
        });
        let current = label(draft, &provider.user_label, members);
        let mut choice = Choice::None;
        let actions = |ui: &mut egui::Ui| {
            let confirm = egui::Button::new(RichText::new(&current).strong()).wrap();
            let response = ui.add_enabled(!blocked && current == title, confirm);
            // Normalize relative hours to a constant epoch. The real expiry
            // is still evaluated exactly once by the caller at confirmation.
            let recipients: Vec<_> = members.unwrap_or_default().iter()
                .map(|&(key, _, revision)| (key.to_owned(), revision)).collect();
            let scope = (draft.key.clone(), draft.revision, recipients, draft.change(0));
            if dialog_regions::clicked_for(&response, scope) {
                choice = Choice::Apply;
            }
            if ui.button("Abbrechen").clicked() {
                choice = Choice::Cancel;
            }
        };
        if footer > ui.spacing().interact_size.y {
            ui.vertical(actions);
        } else {
            ui.horizontal(actions);
        }
        choice
    })
}

pub(in super::super) fn reload(ui: &mut egui::Ui, available: bool) -> bool {
    let footer = dialog_regions::actions_height(ui, &["Neu laden"]);
    dialog_regions::show(ui, "access_reload", 0.0, footer, |ui, regions| {
        regions.body(ui, |_| (), |ui, ()| {
            ui.colored_label(theme::warning(ui), "Das Recht wurde inzwischen geändert.");
            if !available {
                ui.label("Der Raum ist nicht aktiv oder kein gewähltes Mitglied ist mehr zugelassen.");
            }
        });
        ui.add_enabled(available, egui::Button::new("Neu laden")).clicked()
    })
}
