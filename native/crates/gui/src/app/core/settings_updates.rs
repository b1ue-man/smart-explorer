use super::prelude::*;
use super::*;

/// The start notice of a failed or unfinished update (field failure
/// 2026-11-17: the helper's code alone, then nothing at all).
pub(super) fn failure_notice(failure: &crate::updater::UpdateFailure) -> String {
    let title = match failure.error {
        Some(_) => "Letztes Update fehlgeschlagen",
        None => "Update unterbrochen",
    };
    format!("{title}: {} {}", failure.reason, failure.next_action)
}

impl App {
    /// Reason, next step and the helper's own report, until a successful
    /// update removes the report or the person hides it.
    fn ui_update_failure(&mut self, ui: &mut egui::Ui) {
        let Some(failure) = self.update_failure.clone() else {
            return;
        };
        let title = match failure.error {
            Some(_) => "⚠ Letztes Update fehlgeschlagen",
            None => "⚠ Update unterbrochen",
        };
        ui.colored_label(theme::danger(ui), title);
        ui.label(RichText::new(&failure.reason).small());
        ui.label(RichText::new(format!("Nächster Schritt: {}", failure.next_action)).small());
        if let Some(error) = &failure.error {
            let report = format!("Meldung des Updaters: {error}");
            ui.label(RichText::new(report).small().color(theme::muted(ui)));
            if ui.small_button("Hinweis ausblenden").clicked() {
                let _ = crate::updater::take_updater_error();
                self.update_failure = crate::updater::last_update_failure();
            }
        }
        ui.add_space(4.0);
    }

    pub(super) fn ui_settings_updates(&mut self, ui: &mut egui::Ui) {
        // ─── Update ───────────────────────────────────────────────────
        ui.add_space(12.0);
        ui.label(RichText::new("App-Updates").small().color(theme::muted(ui)));
        ui.colored_label(
            theme::muted(ui),
            format!("Version {}", env!("CARGO_PKG_VERSION")),
        );
        super::licenses_ui::licenses_button(ui);
        self.ui_update_failure(ui);
        if !self.show_update_dialog {
            if let Some(ReadyUpdate::Staged(bundle)) = self.update_ready.as_ref() {
                let version = bundle.version().to_string();
                if ui
                    .small_button(format!("Gestagtes Update v{version} anzeigen"))
                    .clicked()
                {
                    self.show_update_dialog = true;
                }
            }
        }
        if ui.button("Jetzt nach Updates suchen").clicked() {
            self.check_updates_manual();
        }
        let mut startup_check = crate::updater::startup_check_enabled();
        if ui
            .checkbox(&mut startup_check, "Automatisch aktualisieren")
            .on_hover_text(
                "Prüft beim Start und dann stündlich die Updatequelle, lädt ein neueres \
                 Update und installiert es, sobald kein Fenster offen ist und nichts läuft, \
                 oder beim Schließen dieses Fensters (wie `se update --startup-check`).",
            )
            .changed()
        {
            if let Err(error) = crate::updater::set_startup_check(startup_check) {
                self.error_msg = Some(format!("Update-Einstellung speichern: {error}"));
            }
        }
        egui::CollapsingHeader::new("Updatequelle ändern")
            .id_salt("settings_update_source_v2")
            .show(ui, |ui| {
                let update_payload = update_payload_name();
                let mut form = crate::app::settings_form::Form::new(
                    ui,
                    "update_source_form",
                    &["Updatequelle"],
                );
                form.row_labelled(ui, "Updatequelle", |ui, field_label| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.update_feed_draft)
                            .hint_text("Feed-Ordner oder Git/HTTPS-URL…")
                            .desired_width(f32::INFINITY),
                    )
                    .labelled_by(field_label)
                    .on_hover_text(format!(
                        "Quelle mit version.txt und {update_payload}. Entweder ein Ordner \
             (lokal/Netzlaufwerk) ODER eine https-URL bzw. ein GitHub-Repo-Link \
             (z. B. https://github.com/b1ue-man/smart-explorer) — dann updatet \
             sich die App direkt aus dem Git. Beim Start wird automatisch geprüft."
                    ));
                });
                ui.horizontal(|ui| {
                    if ui.small_button("Speichern").clicked() {
                        match crate::updater::set_update_source(&self.update_feed_draft) {
                            Ok(_) => {
                                self.notice = Some((
                                    "✓ Update-Feed gespeichert".to_string(),
                                    std::time::Instant::now(),
                                ));
                            }
                            Err(e) => self.error_msg = Some(format!("Feed speichern: {}", e)),
                        }
                    }
                });
            });

        // Rollback to a previously-installed version + pause/resume auto-update.
        if let Some(pinned) = crate::updater::pinned_version() {
            ui.colored_label(
                theme::warning(ui),
                format!("⏸ Auto-Update pausiert (zurückgerollt auf v{})", pinned),
            );
            if ui.small_button("Auf neueste aktualisieren").clicked() {
                let (tx, rx) = unbounded();
                match crate::updater::update_to_latest_async(tx) {
                    Ok(()) => {
                        self.update_rx = Some(rx);
                        self.notice = Some((
                            "Suche neueste Version…".to_string(),
                            std::time::Instant::now(),
                        ));
                    }
                    Err(error) => {
                        self.update_rx = None;
                        self.error_msg =
                            Some(format!("Update konnte nicht gestartet werden: {error}"));
                    }
                }
            }
        }
        // Rollback section. Primary source = the actual RELEASES on the GitHub
        // feed (so you see every previous version, not just what you happened to
        // archive locally); locally-archived binaries are the offline fallback.
        ui.add_space(2.0);
        self.fetch_remote_versions(); // one-time, cached
        let current = env!("CARGO_PKG_VERSION");
        let downloading = self.rollback_rx.is_some();
        let mut dl_version: Option<String> = None; // older release → download+rollback
        let mut install_version: Option<String> = None; // newer release → download+install
        let mut revert_local: Option<(String, PathBuf)> = None;

        // A newer release than the running version → offer it as an update right
        // here (auto-discovered, so no "Jetzt prüfen" needed, and independent of
        // the main-branch feed version).
        if let Some(newest) = self.update_release_available.clone() {
            ui.colored_label(theme::success(ui), format!("Update verfügbar: v{newest}"));
            if ui
                .add_enabled(!downloading, egui::Button::new("Installieren"))
                .on_hover_text("Diese neuere Version laden und installieren (Neustart)")
                .clicked()
            {
                install_version = Some(newest);
            }
            ui.add_space(4.0);
        }

        egui::CollapsingHeader::new("Frühere Version wiederherstellen")
            .id_salt("settings_rollback_v2").show(ui, |ui| {
        ui.label(
            RichText::new("Frühere Versionen (Releases)")
                .small()
                .color(theme::muted(ui)),
        );
        if self.remote_versions_rx.is_some() {
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().size(13.0));
                ui.label(
                    RichText::new("lade Release-Liste…")
                        .small()
                        .color(theme::muted(ui)),
                );
            });
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(250));
        } else if let Some(list) = self.remote_versions.clone() {
            // Only OLDER versions are rollback targets; a newer one is offered as
            // an update by the banner above.
            let list: Vec<String> = list
                .into_iter()
                .filter(|v| v != current && !crate::updater::is_newer(v, current))
                .collect();
            if list.is_empty() {
                ui.colored_label(
                    theme::muted(ui),
                    "(keine — Feed ist kein GitHub-Repo, oder offline)",
                );
            } else {
                egui::ScrollArea::vertical().min_scrolled_height(0.0)
                    .id_salt("rollback_remote")
                    .max_height(super::dialog_geometry::remaining_height(ui, 2.0))
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for ver in &list {
                            ui.horizontal(|ui| {
                                ui.label(format!("v{}", ver));
                                if ui
                                    .add_enabled(!downloading, egui::Button::new("↩ Zurück").small())
                                    .on_hover_text("Diese veröffentlichte Version laden und zurückrollen (Neustart)")
                                    .clicked()
                                {
                                    dl_version = Some(ver.clone());
                                }
                            });
                        }
                    });
            }
        }
        if downloading {
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().size(13.0));
                ui.label(
                    RichText::new("lade Version…")
                        .small()
                        .color(theme::muted(ui)),
                );
            });
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(250));
        }

        // Locally-archived binaries (instant; also lets you go forward again
        // after a rollback, and works offline).
        let archived: Vec<(String, PathBuf)> = crate::updater::list_archived_versions()
            .into_iter()
            .filter(|(v, _)| v != current)
            .collect();
        if !archived.is_empty() {
            ui.add_space(4.0);
            ui.label(
                RichText::new("Lokal gesichert")
                    .small()
                    .color(theme::muted(ui)),
            );
            egui::ScrollArea::vertical().min_scrolled_height(0.0)
                .id_salt("rollback_local")
                .max_height(super::dialog_geometry::remaining_height(ui, 2.0))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for (ver, path) in &archived {
                        ui.horizontal(|ui| {
                            ui.label(format!("v{}", ver));
                            if ui
                                .small_button("↩ Zurück")
                                .on_hover_text(
                                    "Auf diese (lokal gesicherte) Version zurückrollen (Neustart)",
                                )
                                .clicked()
                            {
                                revert_local = Some((ver.clone(), path.clone()));
                            }
                        });
                    }
                });
        }

            });

        if let Some(ver) = install_version {
            self.start_install_download(ver);
        }
        if let Some(ver) = dl_version {
            self.start_rollback_download(ver);
        }
        if let Some((ver, path)) = revert_local {
            match crate::updater::revert_to(&path, &ver) {
                Ok(executable) => {
                    self.update_ready = Some(ReadyUpdate::InstalledRollback {
                        version: ver,
                        executable,
                    });
                    self.show_update_dialog = true;
                }
                Err(e) => self.error_msg = Some(format!("Zurückrollen: {}", e)),
            }
        }
    }
}
