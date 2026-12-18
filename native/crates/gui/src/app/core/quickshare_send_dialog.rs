//! Modal Quick Share send dialog: files/folders or text/URL with live 4-digit Sender-PIN.

use crate::app::prelude::*;
use crate::app::{theme, App};
use crate::quickshare::{validate_safe_http_url, QsSendPayload, QsTransferState};

use super::quickshare_state::QsSendMode;
use super::quickshare_ui::transfer_state_label;

impl App {
    /// Opens Quick Share send dialog for currently selected local Explorer entries.
    /// Callers must ensure `self.remote.is_none()` (enforced in `shell_commands.rs`).
    pub(in crate::app) fn open_quickshare_send_selected(&mut self) {
        if self.remote.is_some() {
            self.error_msg =
                Some("Quick Share unterstützt nur lokale Dateien und Ordner".into());
            return;
        }
        let paths: Vec<String> = self
            .entries
            .iter()
            .filter(|e| self.selection.contains(&e.key()))
            .map(|e| e.path.replace('/', std::path::MAIN_SEPARATOR_STR))
            .collect();
        let dlg = &mut self.quickshare.send_dialog;
        dlg.open = true;
        dlg.mode = QsSendMode::Files;
        dlg.paths = paths;
        dlg.active_transfer_id = None;
        dlg.validation_error = None;
    }

    pub(in crate::app) fn open_quickshare_send_to_peer(&mut self, endpoint_id: Option<String>) {
        let dlg = &mut self.quickshare.send_dialog;
        dlg.open = true;
        if let Some(ep) = endpoint_id {
            dlg.selected_target = Some(ep);
        }
        dlg.active_transfer_id = None;
        dlg.validation_error = None;
    }

    pub(in crate::app) fn ui_quickshare_send_dialog(&mut self, ctx: &egui::Context) {
        if !self.quickshare.send_dialog.open {
            return;
        }
        let mut open = self.quickshare.send_dialog.open;
        let bounds = ctx.screen_rect().shrink(16.0);
        egui::Window::new("Über Quick Share senden")
            .id(egui::Id::new("quickshare_send_dialog"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_size([480.0, 400.0])
            .constrain_to(bounds)
            .show(ctx, |ui| {
                self.render_send_dialog_body(ui);
            });
        self.quickshare.send_dialog.open = open;
    }

    fn render_send_dialog_body(&mut self, ui: &mut egui::Ui) {
        let peers = self.quickshare.snapshot.peers.clone();
        let discovering = self.quickshare.snapshot.discovering;
        let active_record = self
            .quickshare
            .send_dialog
            .active_transfer_id
            .as_ref()
            .and_then(|tid| {
                self.quickshare
                    .snapshot
                    .transfers
                    .iter()
                    .find(|t| &t.transfer_id == tid)
                    .cloned()
            });

        // ─── Payload mode tabs ─────────────────────────────────────────
        ui.horizontal_wrapped(|ui| {
            let dlg = &mut self.quickshare.send_dialog;
            ui.selectable_value(&mut dlg.mode, QsSendMode::Files, "Dateien / Ordner");
            ui.selectable_value(&mut dlg.mode, QsSendMode::Text, "Text");
            ui.selectable_value(&mut dlg.mode, QsSendMode::Url, "Link (URL)");
        });
        ui.separator();

        match self.quickshare.send_dialog.mode {
            QsSendMode::Files => {
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Dateien hinzufügen…").clicked() {
                        if let Some(files) = rfd::FileDialog::new().pick_files() {
                            for file in files {
                                let p = file.to_string_lossy().into_owned();
                                if !self.quickshare.send_dialog.paths.contains(&p) {
                                    self.quickshare.send_dialog.paths.push(p);
                                }
                            }
                        }
                    }
                    if ui.button("Ordner hinzufügen…").clicked() {
                        if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                            let p = folder.to_string_lossy().into_owned();
                            if !self.quickshare.send_dialog.paths.contains(&p) {
                                self.quickshare.send_dialog.paths.push(p);
                            }
                        }
                    }
                    if !self.quickshare.send_dialog.paths.is_empty()
                        && ui.button("Liste leeren").clicked()
                    {
                        self.quickshare.send_dialog.paths.clear();
                    }
                });
                if self.quickshare.send_dialog.paths.is_empty() {
                    ui.colored_label(
                        theme::muted(ui),
                        "Noch keine Dateien oder Ordner ausgewählt.",
                    );
                } else {
                    egui::ScrollArea::vertical()
                        .id_salt("qs_send_files")
                        .max_height(100.0)
                        .show(ui, |ui| {
                            let mut remove_idx = None;
                            for (i, path) in self.quickshare.send_dialog.paths.iter().enumerate() {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(path).small());
                                    if ui.small_button("✕").clicked() {
                                        remove_idx = Some(i);
                                    }
                                });
                            }
                            if let Some(idx) = remove_idx {
                                self.quickshare.send_dialog.paths.remove(idx);
                            }
                        });
                }
            }
            QsSendMode::Text => {
                ui.horizontal(|ui| {
                    ui.label("Titel (optional):");
                    ui.text_edit_singleline(&mut self.quickshare.send_dialog.title);
                });
                ui.label("Text:");
                ui.add(
                    egui::TextEdit::multiline(&mut self.quickshare.send_dialog.text)
                        .desired_rows(4)
                        .desired_width(f32::INFINITY),
                );
            }
            QsSendMode::Url => {
                ui.horizontal(|ui| {
                    ui.label("Titel (optional):");
                    ui.text_edit_singleline(&mut self.quickshare.send_dialog.title);
                });
                ui.horizontal(|ui| {
                    ui.label("URL:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.quickshare.send_dialog.url)
                            .hint_text("https://example.org")
                            .desired_width(f32::INFINITY),
                    );
                });
            }
        }

        // ─── Target device selection ───────────────────────────────────
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Empfänger im LAN:").strong());
            if discovering {
                ui.add(egui::Spinner::new().size(13.0));
            }
        });
        if peers.is_empty() {
            ui.colored_label(
                theme::muted(ui),
                "Suche nach Quick-Share-Geräten … Gerät auf Empfang / „Für alle“ stellen.",
            );
        } else {
            for peer in &peers {
                let selected = self
                    .quickshare
                    .send_dialog
                    .selected_target
                    .as_deref()
                    == Some(peer.endpoint_id.as_str());
                let label = format!(
                    "{} ({}) · {}",
                    peer.name,
                    peer.device_type.label(),
                    peer.endpoint_id
                );
                if ui.selectable_label(selected, label).clicked() {
                    self.quickshare.send_dialog.selected_target = Some(peer.endpoint_id.clone());
                }
            }
        }

        // ─── Live outgoing transfer status & prominent Sender-PIN ──────
        if let Some(rec) = &active_record {
            ui.separator();
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "Übertragung an {}: {}",
                            rec.peer_name,
                            transfer_state_label(rec.state)
                        ))
                        .strong(),
                    );
                    if !rec.state.is_terminal() && ui.button("Abbrechen").clicked() {
                        self.quickshare.cancel_transfer(rec.transfer_id.clone());
                    }
                });
                if let Some(pin) = &rec.pin_code {
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Sender-Bestätigungscode (PIN):");
                        ui.label(
                            RichText::new(pin)
                                .monospace()
                                .strong()
                                .size(18.0)
                                .color(theme::accent(ui)),
                        );
                    });
                }
                if matches!(rec.state, QsTransferState::InProgress) && rec.total_bytes > 0 {
                    let frac =
                        (rec.transferred_bytes as f32 / rec.total_bytes as f32).clamp(0.0, 1.0);
                    ui.add(egui::ProgressBar::new(frac).show_percentage());
                }
                if let Some(note) = &rec.note {
                    ui.label(RichText::new(note).small().color(theme::muted(ui)));
                }
                if let Some(err) = &rec.error {
                    ui.colored_label(theme::warning(ui), err);
                }
            });
        }

        if let Some(err) = &self.quickshare.send_dialog.validation_error {
            ui.colored_label(theme::warning(ui), err);
        }

        // ─── Action footer ─────────────────────────────────────────────
        ui.separator();
        let busy = active_record.as_ref().is_some_and(|r| !r.state.is_terminal());
        ui.horizontal(|ui| {
            let can_send = !busy && self.quickshare.send_dialog.selected_target.is_some();
            if ui.add_enabled(can_send, egui::Button::new("Senden")).clicked() {
                self.submit_quickshare_send();
            }
            if ui.button("Schließen").clicked() {
                self.quickshare.send_dialog.open = false;
            }
        });
    }

    fn submit_quickshare_send(&mut self) {
        let Some(target) = self.quickshare.send_dialog.selected_target.clone() else {
            self.quickshare.send_dialog.validation_error =
                Some("Bitte zuerst ein Zielgerät auswählen".into());
            return;
        };
        let opt_title = {
            let t = self.quickshare.send_dialog.title.trim();
            (!t.is_empty()).then(|| t.to_string())
        };
        let payload = match self.quickshare.send_dialog.mode {
            QsSendMode::Files => {
                if self.quickshare.send_dialog.paths.is_empty() {
                    self.quickshare.send_dialog.validation_error =
                        Some("Bitte mindestens eine Datei oder einen Ordner auswählen".into());
                    return;
                }
                QsSendPayload::Files {
                    paths: self.quickshare.send_dialog.paths.clone(),
                }
            }
            QsSendMode::Text => {
                if self.quickshare.send_dialog.text.trim().is_empty() {
                    self.quickshare.send_dialog.validation_error =
                        Some("Text darf nicht leer sein".into());
                    return;
                }
                QsSendPayload::Text {
                    text: self.quickshare.send_dialog.text.clone(),
                    title: opt_title,
                }
            }
            QsSendMode::Url => {
                let raw = self.quickshare.send_dialog.url.trim();
                let Some(safe) = validate_safe_http_url(raw) else {
                    self.quickshare.send_dialog.validation_error =
                        Some("Nur gültige http://- oder https://-URLs sind erlaubt".into());
                    return;
                };
                QsSendPayload::Url {
                    url: safe,
                    title: opt_title,
                }
            }
        };
        self.quickshare.start_send(target, payload);
    }
}
