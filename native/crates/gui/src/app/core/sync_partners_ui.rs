//! Counterparts never enter the own-setup list or its local run/save paths.
use super::sync_partner_editor as editor;
use super::sync_partners_model::{self as model, coordinator, Row, Snapshot};
use crate::partner::{self, PartnerAction, PartnerRecord, RunCauseWire};
use eframe::egui;

pub(super) enum Intent {
    Send(PartnerRecord, PartnerAction),
    Review(Review),
    Forget(PartnerRecord, String),
}

#[derive(Clone)]
pub(super) struct Review {
    record: PartnerRecord,
    action: PartnerAction,
    detail: String,
}

fn time(ms: i64) -> String {
    if ms > 0 {
        super::fmt_ms(ms)
    } else {
        "noch nie".into()
    }
}

fn action_label(action: &PartnerAction) -> &'static str {
    match action {
        PartnerAction::Run { .. } => "Ausführen",
        PartnerAction::Cancel => "Abbrechen",
        PartnerAction::SetEnabled { enabled: true } => "Fortsetzen",
        PartnerAction::SetEnabled { enabled: false } => "Pausieren",
        PartnerAction::Edit { .. } => "Ändern",
        PartnerAction::Delete => "Löschen",
        PartnerAction::ConfirmBlock { .. } => "Sicherheitsstopp bestätigen",
        PartnerAction::Unknown => "Unbekannter Befehl",
    }
}

fn button(ui: &mut egui::Ui, label: &str, reason: Option<&str>) -> bool {
    let response = ui.add_enabled(reason.is_none(), egui::Button::new(label));
    if let Some(reason) = reason {
        response.on_disabled_hover_text(reason);
        false
    } else {
        response.clicked()
    }
}

pub(super) fn render(ui: &mut egui::Ui, data: &Snapshot, intent: &mut Option<Intent>) {
    ui.separator();
    ui.heading("Von anderen Geräten geführt");
    if !data.ready {
        ui.label("Gegenstücke werden geladen…");
    } else if data.rows.is_empty() && data.errors.is_empty() {
        ui.label("Keine Gegenstücke vorhanden.");
    }
    for error in &data.errors {
        ui.colored_label(super::theme::warning(ui), error);
    }
    for row in &data.rows {
        let rec = &row.record;
        ui.push_id((&rec.coordinator.device_id, &rec.job_id), |ui| {
            ui.group(|ui| render_row(ui, row, intent));
        });
    }
}

fn render_row(ui: &mut egui::Ui, row: &Row, intent: &mut Option<Intent>) {
    let rec = &row.record;
    let announced = &rec.announced;
    let status = &announced.status;
    let name = coordinator(rec);
    if let Ok(view) = &row.view {
        ui.strong(&view.name);
        ui.label(format!("Richtung: {}", view.direction.label()));
    } else {
        ui.strong(&rec.job_id);
    }
    ui.label(format!(
        "Geführt von {name} · Stand vom {}",
        time(rec.received_ms)
    ));
    ui.label(format!(
        "Eigener Ordner (A): {}",
        rec.own_physical.as_deref().unwrap_or(&announced.own_place)
    ));
    ui.label(format!("Andere Seite (B): {}", announced.other.display));
    ui.label(if status.running {
        "Läuft"
    } else if status.enabled {
        "Aktiv"
    } else {
        "Pausiert"
    });
    if let Some(reason) = &row.hold {
        ui.colored_label(super::theme::warning(ui), reason);
    }
    ui.label(format!(
        "Letzter Lauf: {}",
        time(status.last_run.saturating_mul(1000))
    ));
    if status.last_when > 0 {
        ui.label(format!(
            "Ergebnis vom {}: {} nach A, {} nach B, {} gelöscht · {} Konflikte · {} Fehler",
            time(status.last_when.saturating_mul(1000)),
            status.last_to_own,
            status.last_to_other,
            status.last_deleted,
            status.last_conflicts,
            status.last_errors,
        ));
    }
    if let Some(failure) = &status.last_failure {
        ui.colored_label(
            super::theme::warning(ui),
            format!("Letzter Fehler: {failure}"),
        );
    }
    if let Some(detail) = row.block_description() {
        ui.colored_label(super::theme::warning(ui), &detail);
        if let Some(block) = &status.blocked {
            let reason = row.hold.clone().or_else(|| row.confirm_denial());
            if button(ui, "Trotzdem ausführen…", reason.as_deref()) {
                *intent = Some(Intent::Review(Review {
                    record: rec.clone(),
                    action: PartnerAction::ConfirmBlock {
                        block: block.clone(),
                    },
                    detail,
                }));
            }
        }
    }
    match &row.pending {
        Ok(commands) => {
            for command in commands {
                ui.label(format!(
                    "{} · wartet auf {name}",
                    action_label(&command.action)
                ));
            }
        }
        Err(error) => {
            ui.colored_label(
                super::theme::warning(ui),
                format!("Offene Befehle nicht lesbar: {error}"),
            );
        }
    }
    for result in &row.results {
        ui.label(format!(
            "{}: {}",
            if result.ok { "Erledigt" } else { "Abgelehnt" },
            result.message
        ));
    }
    for hint in row.excluded() {
        ui.label(hint);
    }
    let project = model::managed_reason(rec);
    ui.horizontal_wrapped(|ui| {
        let run_denial = row.hold.as_deref()
            .or_else(|| (!status.enabled).then_some("Das Setup ist pausiert."))
            .or_else(|| status.blocked.is_some().then_some("Der Sicherheitsstopp muss bestätigt werden."));
        if status.running {
            if ui.button("Abbrechen").clicked() {
                *intent = Some(Intent::Send(rec.clone(), PartnerAction::Cancel));
            }
        } else if button(ui, "Jetzt ausführen", run_denial) {
            *intent = Some(Intent::Send(rec.clone(), PartnerAction::Run { cause: RunCauseWire::Manual }));
        }
        let mut enabled = status.enabled;
        if ui.checkbox(&mut enabled, "Aktiv").changed() {
            *intent = Some(Intent::Send(rec.clone(), PartnerAction::SetEnabled { enabled }));
        }
        let edit_denial = project.as_deref().or_else(|| row.view.as_ref().err().map(String::as_str));
        if button(ui, "Bearbeiten…", edit_denial) {
            if let Ok(view) = &row.view {
                editor::open(ui.ctx(), rec, view);
            }
        }
        if button(ui, "Löschen…", project.as_deref()) {
            *intent = Some(Intent::Review(Review {
                record: rec.clone(),
                action: PartnerAction::Delete,
                detail: format!("Setup auf {name} löschen? Zustand und gespeicherte Versionen bleiben dort erhalten."),
            }));
        }
        if button(ui, "Hier entfernen", row.forget_denial()) {
            *intent = Some(Intent::Forget(rec.clone(), row.forget_notice()));
        }
    });
}

fn review_key() -> egui::Id {
    egui::Id::new("desktop-sync-partner-review")
}

pub(super) fn finish(
    app: &mut super::App,
    ctx: &egui::Context,
    intent: Option<Intent>,
    open: bool,
) {
    if !open {
        ctx.data_mut(|data| data.remove::<Review>(review_key()));
        editor::close(ctx);
        return;
    }
    let outcome = match intent {
        Some(Intent::Send(record, action)) => Some(send(&record, action)),
        Some(Intent::Forget(record, notice)) => {
            Some(partner::forget_local(&record).map(|_| notice))
        }
        Some(Intent::Review(review)) => {
            ctx.data_mut(|data| data.insert_temp(review_key(), review));
            None
        }
        None => None,
    };
    let outcome = outcome.or_else(|| show_review(ctx));
    if let Some(outcome) = outcome {
        super::sync_jobs::refresh_partners(ctx);
        match outcome {
            Ok(message) => app.notice = Some((message, std::time::Instant::now())),
            Err(error) => app.error_msg = Some(error),
        }
    }
    if let Some(message) = editor::show(ctx) {
        app.notice = Some((message, std::time::Instant::now()));
    }
}

fn send(record: &PartnerRecord, action: PartnerAction) -> Result<String, String> {
    let label = action_label(&action);
    partner::send_action(record, action)
        .map(|_| format!("{label} · wartet auf {}", coordinator(record)))
}

fn show_review(ctx: &egui::Context) -> Option<Result<String, String>> {
    let review = ctx.data(|data| data.get_temp::<Review>(review_key()))?;
    let delete = matches!(&review.action, PartnerAction::Delete);
    let mut open = true;
    let mut approved = false;
    let mut cancel = false;
    super::dialog_geometry::window(
        ctx,
        "sync_partner_review",
        if delete {
            "Setup auf dem Koordinator löschen"
        } else {
            "Sicherheitsstopp bestätigen"
        },
    )
    .id(review_key())
    .open(&mut open)
    .collapsible(false)
    .show(ctx, |ui| {
        ui.label(&review.detail);
        if !delete {
            let announced = &review.record.announced;
            ui.label(format!(
                "A (hier): {}\nB (andere Seite): {}",
                announced.own_place, announced.other.display
            ));
            ui.label(
                "Dies bestätigt nur den angezeigten Stopp. Geänderte Sperren bleiben geschützt.",
            );
        }
        ui.horizontal(|ui| {
            approved = ui
                .button(if delete {
                    "Setup löschen"
                } else {
                    "Trotzdem ausführen"
                })
                .clicked();
            cancel = ui.button("Zurück").clicked();
        });
    });
    if approved || cancel || !open {
        ctx.data_mut(|data| data.remove::<Review>(review_key()));
    }
    approved.then(|| send(&review.record, review.action.clone()))
}
