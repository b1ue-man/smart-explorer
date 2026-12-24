//! Quick Share Desktop UI: settings panel (`Einstellungen → Verbindungen → Netzwerk`),
//! global incoming-offer consent banner/modal, and received-item rendering.

use crate::app::prelude::*;
use crate::app::{dialog_geometry, theme, App};
use crate::app::dialog_geometry::dialog_regions::clicked_for;
use crate::quickshare::{
    now_unix_secs, QsBleMode, QsBleStatus, QsOfferSummary, QsTransferDirection, QsTransferRecord,
    QsTransferState, QsVisibility,
};

impl App {
    /// Pumps off-thread Quick Share snapshots and discovery leases regardless of `show_share`.
    pub(in crate::app) fn drain_quickshare(&mut self) {
        let network_visible = self.settings.open
            && crate::app::settings_navigation::canonical(self.settings.page)
                == crate::app::settings_ui::SettingsPage::Connections
            && crate::app::settings_navigation::default_share_tab(
                crate::app::settings_ui::SettingsPage::Connections,
            ) == Some(self.share_tab);
        self.quickshare.drain(network_visible);
    }

    /// Global incoming-offer notification window rendered even when Settings are closed.
    pub(in crate::app) fn ui_quickshare_banner(&mut self, ctx: &egui::Context) {
        let offers = self.quickshare.snapshot.pending_offers.clone();
        if offers.is_empty() {
            return;
        }
        dialog_geometry::transient(
            ctx, egui::Id::new("quickshare_incoming_banner"), "Quick Share · Eingehende Übertragung",
        )
        .collapsible(false)
        .resizable(true)
        .default_width(380.0)
        .anchor(egui::Align2::RIGHT_TOP, [0.0, 0.0])
        .show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("qs_incoming_cards")
                .min_scrolled_height(0.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for offer in &offers {
                        ui.push_id(&offer.offer_id, |ui| self.render_offer_card(ui, offer));
                    }
                });
        });
    }

    /// Quick Share section inside `Einstellungen → Verbindungen → Netzwerk`.
    pub(in crate::app) fn ui_quickshare_devices(&mut self, ui: &mut egui::Ui) {
        let snap = self.quickshare.snapshot.clone();
        let now = now_unix_secs();

        // ─── Visibility & runtime status ───────────────────────────────
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Sichtbarkeit:").strong());
            let vis = snap.visibility.normalized_at(now);
            if ui
                .selectable_label(matches!(vis, QsVisibility::Off), "Aus")
                .clicked()
            {
                self.quickshare.set_visibility(QsVisibility::Off);
            }
            if ui
                .selectable_label(matches!(vis, QsVisibility::Everyone), "Für alle")
                .clicked()
            {
                self.quickshare.set_visibility(QsVisibility::Everyone);
            }
            if ui
                .selectable_label(matches!(vis, QsVisibility::Temporary { .. }), "10 Min.")
                .clicked()
            {
                self.quickshare.set_visibility(QsVisibility::Temporary {
                    until_unix: now.saturating_add(600),
                });
            }
            if ui.button("Dateien / Text senden…").clicked() {
                self.open_quickshare_send_to_peer(None);
            }
        });

        let port_text = match snap.bound_port {
            Some(port) => format!("TCP-Port {port}"),
            None => "nicht gebunden".into(),
        };
        let ble_text = match &snap.ble_status {
            QsBleStatus::Inactive => "BLE inaktiv".into(),
            QsBleStatus::Active { mode } => match mode {
                QsBleMode::Notify => "BLE aktiv (Benachrichtigen)".into(),
                QsBleMode::Silent => "BLE aktiv (Still)".into(),
            },
            QsBleStatus::Unavailable { reason } => format!("BLE nicht verfügbar ({reason})"),
        };
        ui.label(
            RichText::new(format!(
                "Status: {} · {} · {} · {}",
                if snap.running { "Aktiv" } else { "Ruhezustand" },
                snap.visibility.label(now),
                port_text,
                ble_text
            ))
            .small()
            .color(theme::muted(ui)),
        );

        if let Some(error) = self
            .quickshare
            .last_error
            .clone()
            .or_else(|| snap.last_error.clone())
        {
            ui.colored_label(theme::warning(ui), error);
        }

        // ─── Configuration form ────────────────────────────────────────
        egui::CollapsingHeader::new("Quick-Share-Einstellungen")
            .id_salt("quickshare_config_form")
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Gerätename:");
                    if ui
                        .text_edit_singleline(&mut self.quickshare.draft_device_name)
                        .changed()
                    {
                        self.quickshare.draft_dirty = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Download-Ordner:");
                    if ui
                        .text_edit_singleline(&mut self.quickshare.draft_download_dir)
                        .changed()
                    {
                        self.quickshare.draft_dirty = true;
                    }
                    if ui.button("Ordner…").clicked() {
                        if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                            self.quickshare.draft_download_dir =
                                folder.to_string_lossy().into_owned();
                            self.quickshare.draft_dirty = true;
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Fester TCP-Port (leer = automatisch):");
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut self.quickshare.draft_port)
                                .desired_width(90.0)
                                .hint_text("auto"),
                        )
                        .changed()
                    {
                        self.quickshare.draft_dirty = true;
                    }
                });
                if ui
                    .checkbox(
                        &mut self.quickshare.draft_ble_enabled,
                        "BLE Fast Initiation aktivieren (Android-Geräte automatisch aufwecken)",
                    )
                    .changed()
                {
                    self.quickshare.draft_dirty = true;
                }
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(
                            self.quickshare.draft_dirty,
                            egui::Button::new("Einstellungen speichern"),
                        )
                        .clicked()
                    {
                        self.quickshare.save_settings();
                    }
                    if crate::share::lan_firewall_repair_available()
                        && ui.button("Firewall freigeben / reparieren").clicked()
                    {
                        if let Err(error) = crate::share::start_lan_firewall_repair() {
                            self.error_msg = Some(format!("Firewall einrichten: {error}"));
                        }
                    }
                });
                if !snap.firewall_note.is_empty() {
                    ui.label(
                        RichText::new(&snap.firewall_note)
                            .small()
                            .color(theme::muted(ui)),
                    );
                }
            });

        // ─── Pending incoming offers ───────────────────────────────────
        if !snap.pending_offers.is_empty() {
            ui.separator();
            ui.label(RichText::new("Eingehende Angebote").strong());
            for offer in &snap.pending_offers {
                ui.push_id(&offer.offer_id, |ui| self.render_offer_card(ui, offer));
            }
        }

        // ─── Discovered LAN devices ────────────────────────────────────
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Gefundene Geräte im LAN").strong());
            if snap.discovering {
                ui.add(egui::Spinner::new().size(13.0));
            }
        });
        if snap.peers.is_empty() {
            ui.colored_label(
                theme::muted(ui),
                "Suche läuft … Auf Android oder einem anderen Rechner Quick Share für alle sichtbar schalten.",
            );
        } else {
            for peer in &snap.peers {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(&peer.name).strong());
                    ui.label(
                        RichText::new(format!(
                            "({}) · {}",
                            peer.device_type.label(),
                            peer.endpoint_id
                        ))
                        .small()
                        .color(theme::muted(ui)),
                    );
                    if ui.button("Senden…").clicked() {
                        self.open_quickshare_send_to_peer(Some(peer.endpoint_id.clone()));
                    }
                });
            }
        }

        // ─── Active & recent transfers ─────────────────────────────────
        if !snap.transfers.is_empty() {
            ui.separator();
            ui.label(RichText::new("Übertragungen").strong());
            for rec in snap.transfers.iter().rev().take(10) {
                self.render_transfer_card(ui, rec);
            }
        }
    }

    fn render_offer_card(&mut self, ui: &mut egui::Ui, offer: &QsOfferSummary) {
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(&offer.sender_name).strong());
                ui.label(
                    RichText::new(format!("({})", offer.sender_device_type.label()))
                        .small()
                        .color(theme::muted(ui)),
                );
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Bestätigungscode (PIN):");
                ui.label(
                    RichText::new(&offer.pin_code)
                        .monospace()
                        .strong()
                        .size(16.0)
                        .color(theme::accent(ui)),
                );
            });
            if !offer.files.is_empty() {
                let preview_names: Vec<&str> =
                    offer.files.iter().take(3).map(|f| f.name.as_str()).collect();
                let extra = offer.files.len().saturating_sub(preview_names.len());
                let suffix = if extra > 0 {
                    format!(" (+{extra} weitere)")
                } else {
                    String::new()
                };
                ui.label(format!(
                    "{} Datei(en) · {} — {}{suffix}",
                    offer.files.len(),
                    format_bytes(offer.total_bytes),
                    preview_names.join(", ")
                ));
            }
            if let Some(title) = &offer.text_title {
                ui.label(format!("Text / Link: {title}"));
            }
            if let Some(ssid) = &offer.wifi_ssid {
                let sec = offer.wifi_security.map(|s| s.label()).unwrap_or("Unbekannt");
                ui.label(format!("WLAN-Zugangsdaten: {ssid} ({sec})"));
            }
            ui.horizontal_wrapped(|ui| {
                if clicked_for(&ui.button("Annehmen"), (offer.offer_id.clone(), true)) {
                    self.quickshare.accept_offer(offer.offer_id.clone());
                }
                if clicked_for(&ui.button("Ablehnen"), (offer.offer_id.clone(), false)) {
                    self.quickshare.reject_offer(offer.offer_id.clone());
                }
            });
        });
    }

    fn render_transfer_card(&mut self, ui: &mut egui::Ui, rec: &QsTransferRecord) {
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let dir_label = match rec.direction {
                QsTransferDirection::Incoming => "Empfang",
                QsTransferDirection::Outgoing => "Gesendet",
            };
            let state_label = transfer_state_label(rec.state);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(format!("{dir_label} · {}", rec.peer_name)).strong());
                ui.label(RichText::new(state_label).small().color(theme::muted(ui)));
                if !rec.state.is_terminal() && ui.button("Abbrechen").clicked() {
                    self.quickshare.cancel_transfer(rec.transfer_id.clone());
                }
            });
            if matches!(rec.state, QsTransferState::WaitingForAccept) {
                if let Some(pin) = &rec.pin_code {
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Bestätigungscode (PIN):");
                        ui.label(
                            RichText::new(pin)
                                .monospace()
                                .strong()
                                .color(theme::accent(ui)),
                        );
                    });
                }
            }
            if matches!(rec.state, QsTransferState::InProgress) && rec.total_bytes > 0 {
                let frac = (rec.transferred_bytes as f32 / rec.total_bytes as f32).clamp(0.0, 1.0);
                ui.add(
                    egui::ProgressBar::new(frac).text(format!(
                        "{} / {}",
                        format_bytes(rec.transferred_bytes),
                        format_bytes(rec.total_bytes)
                    )),
                );
            }
            for path in rec.saved_paths.iter().take(5) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(path).small());
                    if ui.small_button("Im Ordner zeigen").clicked() {
                        self.open_in_explorer(path);
                    }
                });
            }
            for text in &rec.received_texts {
                ui.label(RichText::new(&text.preview).small());
                ui.horizontal_wrapped(|ui| {
                    let copy_label = if text.truncated {
                        "Vorschau kopieren"
                    } else {
                        "Text kopieren"
                    };
                    if ui.small_button(copy_label).clicked() {
                        ui.ctx().copy_text(text.preview.clone());
                    }
                    if let Some(url) = &text.safe_open_url {
                        if ui.small_button("Link öffnen").clicked() {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                        }
                    }
                    if let Some(saved) = &text.saved_path {
                        if ui.small_button("Gespeicherte .txt öffnen").clicked() {
                            self.open_path(saved);
                        }
                    }
                });
            }
            for (idx, wifi) in rec.received_wifi.iter().enumerate() {
                let key = format!("{}:{idx}", rec.transfer_id);
                let revealed = self.quickshare.revealed_wifi.contains(&key);
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("WLAN: {} ({})", wifi.ssid, wifi.security.label()));
                    let shown_pw = if revealed {
                        wifi.password.as_str()
                    } else {
                        "••••••••"
                    };
                    ui.monospace(shown_pw);
                    if ui
                        .small_button(if revealed { "Verbergen" } else { "Anzeigen" })
                        .clicked()
                    {
                        if revealed {
                            self.quickshare.revealed_wifi.remove(&key);
                        } else {
                            self.quickshare.revealed_wifi.insert(key);
                        }
                    }
                    if ui.small_button("Passwort kopieren").clicked() {
                        ui.ctx().copy_text(wifi.password.clone());
                    }
                });
            }
            if let Some(note) = &rec.note {
                ui.label(RichText::new(note).small().color(theme::muted(ui)));
            }
            if let Some(error) = &rec.error {
                ui.colored_label(theme::warning(ui), error);
            }
        });
    }
}

pub(in crate::app) fn transfer_state_label(state: QsTransferState) -> &'static str {
    match state {
        QsTransferState::Connecting => "Verbinde …",
        QsTransferState::WaitingForAccept => "Wartet auf Annahme",
        QsTransferState::InProgress => "Übertragung läuft",
        QsTransferState::Completed => "Abgeschlossen",
        QsTransferState::Rejected => "Abgelehnt",
        QsTransferState::Cancelled => "Abgebrochen",
        QsTransferState::TimedOut => "Zeitüberschreitung",
        QsTransferState::Failed => "Fehlgeschlagen",
    }
}
