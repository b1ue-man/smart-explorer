//! Quick Share draft, peers and status. Status and actions never scroll
//! with a multi-line draft or a snapshot of discovered devices.
use super::super::quickshare_state::{QsSendDialogState, QsSendMode};
use super::super::quickshare_ui::transfer_state_label;
use crate::app::dialog_geometry::dialog_regions::{self, clicked_for};
use super::SendCommand;
use crate::app::theme;
use crate::quickshare::{QsSnapshot, QsTransferRecord, QsTransferState};
use eframe::egui::{self, RichText};

fn payload(ui: &mut egui::Ui, dlg: &mut QsSendDialogState) {
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut dlg.mode, QsSendMode::Files, "Dateien / Ordner");
        ui.selectable_value(&mut dlg.mode, QsSendMode::Text, "Text");
        ui.selectable_value(&mut dlg.mode, QsSendMode::Url, "Link (URL)");
    });
    if dlg.mode == QsSendMode::Files {
        super::files(ui, dlg);
        return;
    }
    ui.horizontal(|ui| {
        ui.label("Titel (optional):");
        ui.add(egui::TextEdit::singleline(&mut dlg.title).desired_width(f32::INFINITY));
    });
    if dlg.mode == QsSendMode::Url {
        ui.horizontal(|ui| {
            ui.label("URL:");
            ui.add(egui::TextEdit::singleline(&mut dlg.url)
                .hint_text("https://example.org").desired_width(f32::INFINITY));
        });
        return;
    }
    // TextEdit scrolls the active caret rect to its enclosing scroll area.
    // The outer form follows the small editor, not its unbounded galley.
    let margin = egui::Margin::symmetric(4.0, 2.0);
    let height = 4.0 * ui.text_style_height(&egui::TextStyle::Body) + margin.sum().y;
    let editor = egui::ScrollArea::vertical()
        .id_salt("qs_send_text")
        .min_scrolled_height(height)
        .max_height(height)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add(egui::TextEdit::multiline(&mut dlg.text)
                .id_salt("qs_text_editor").margin(margin).hint_text("Text")
                .desired_rows(4).desired_width(f32::INFINITY))
        });
    if editor.inner.gained_focus() || editor.inner.changed() {
        ui.scroll_to_rect(editor.inner_rect, None);
    }
}

fn peers(ui: &mut egui::Ui, dlg: &mut QsSendDialogState, snap: &QsSnapshot) {
    ui.horizontal_wrapped(|ui| {
        ui.strong("Empfänger im LAN:");
        if snap.discovering {
            ui.add(egui::Spinner::new().size(13.0));
        }
    });
    if snap.peers.is_empty() {
        ui.colored_label(theme::muted(ui),
            "Suche nach Quick-Share-Geräten … Gerät auf Empfang / „Für alle“ stellen.");
        return;
    }
    let row = ui.spacing().interact_size.y + ui.spacing().item_spacing.y;
    egui::ScrollArea::vertical()
        .id_salt("qs_send_peers")
        .min_scrolled_height(row * 2.0)
        .max_height(row * 8.0)
        .show(ui, |ui| {
            for peer in &snap.peers {
                let selected = dlg.selected_target.as_deref() == Some(peer.endpoint_id.as_str());
                let label = format!(
                    "{} ({}) · {}", peer.name, peer.device_type.label(), peer.endpoint_id
                );
                let response = ui.selectable_label(selected, label);
                if clicked_for(&response, peer.endpoint_id.clone()) {
                    dlg.selected_target = Some(peer.endpoint_id.clone());
                }
            }
        });
}

fn line(ui: &mut egui::Ui, text: String) {
    ui.add(egui::Label::new(text.replace(['\r', '\n'], " ")).truncate()).on_hover_text(text);
}

fn status(
    ui: &mut egui::Ui,
    dlg: &QsSendDialogState,
    snap: &QsSnapshot,
    record: Option<&QsTransferRecord>,
    progress: Option<f32>,
) {
    let target = dlg.selected_target.as_deref().map_or_else(
        || "nicht gewählt".to_owned(),
        |id| snap.peers.iter().find(|peer| peer.endpoint_id == id)
            .map_or_else(|| id.to_owned(), |peer| format!("{} · {id}", peer.name)),
    );
    ui.horizontal(|ui| line(ui, format!("Ziel: {target}")));
    if let Some(record) = record {
        ui.horizontal(|ui| {
            if let Some(pin) = &record.pin_code {
                ui.label("PIN:");
                ui.label(RichText::new(pin).monospace().strong().size(18.0).color(theme::accent(ui)));
            }
            line(ui, format!("{} · an {}", transfer_state_label(record.state), record.peer_name));
        });
    }
    if let Some(fraction) = progress {
        ui.add(egui::ProgressBar::new(fraction).show_percentage());
    }
}

pub(super) fn show(
    ui: &mut egui::Ui,
    dlg: &mut QsSendDialogState,
    snap: &QsSnapshot,
) -> (bool, Option<SendCommand>) {
    let active = dlg.active_transfer_id.as_ref().and_then(|id| {
        snap.transfers.iter().find(|t| t.transfer_id == *id)
    });
    let busy = active.filter(|record| !record.state.is_terminal());
    let progress = active.filter(|record| {
        matches!(record.state, QsTransferState::InProgress) && record.total_bytes > 0
    }).map(|record| (record.transferred_bytes as f32 / record.total_bytes as f32).clamp(0.0, 1.0));
    let buttons: &[&str] = if busy.is_some() {
        &["Senden", "Abbrechen", "Schließen"]
    } else {
        &["Senden", "Schließen"]
    };
    let gap = ui.spacing().item_spacing.y;
    let row = ui.spacing().interact_size.y;
    let pin_height = ui.fonts(|f| f.row_height(&egui::FontId::monospace(18.0)));
    let mut footer = dialog_regions::actions_height(ui, buttons) + row + gap;
    if active.is_some() {
        footer += row.max(pin_height) + gap;
    }
    if progress.is_some() {
        footer += row + gap;
    }
    let mut command = None;
    let mut close = false;
    dialog_regions::show(ui, "qs_send_body", 0.0, footer, |ui, regions| {
        regions.body(ui, |_| (), |ui, ()| {
            let validation_id = ui.make_persistent_id("qs_validation");
            let validation = dlg.validation_error.as_deref().map(egui::Id::new);
            let changed = ui.data_mut(|d| {
                let previous = d.get_temp::<Option<egui::Id>>(validation_id);
                d.insert_temp(validation_id, validation);
                previous != Some(validation)
            });
            if let Some(error) = &dlg.validation_error {
                let warning = ui.colored_label(theme::warning(ui), error);
                if changed {
                    warning.scroll_to_me(Some(egui::Align::Min));
                }
            }
            if let Some(record) = active {
                if let Some(note) = &record.note {
                    ui.label(RichText::new(note).small().color(theme::muted(ui)));
                }
                if let Some(error) = &record.error {
                    ui.colored_label(theme::warning(ui), error);
                }
            }
            payload(ui, dlg);
            peers(ui, dlg, snap);
        });
        status(ui, dlg, snap, active, progress);
        ui.horizontal_wrapped(|ui| {
            let can_send = busy.is_none() && dlg.selected_target.is_some();
            let submit = ui.add_enabled(can_send, egui::Button::new("Senden"));
            if clicked_for(&submit, dlg.selected_target.clone()) {
                command = Some(SendCommand::Send);
            }
            if let Some(record) = busy {
                let abort = ui.button("Abbrechen");
                if clicked_for(&abort, record.transfer_id.clone()) {
                    command = Some(SendCommand::Cancel(record.transfer_id.clone()));
                }
            }
            close = clicked_for(&ui.button("Schließen"), "qs_close");
        });
    });
    (close, command)
}
