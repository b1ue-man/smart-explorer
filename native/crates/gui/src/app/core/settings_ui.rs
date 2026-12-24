use super::prelude::*;
use super::frame_keyboard::input_owner;
use super::ui_preferences::ColorMode;
use super::*;

/// Page „Maskenlisten“ (mask lists for AI agents).
#[path = "settings_masks.rs"]
pub(in crate::app) mod settings_masks;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum SettingsPage {
    Appearance,
    Connections,
    Updates,
    Storage,
    Integration,
    #[default]
    ThisDevice,
    Devices,
    Rooms,
    Sync,
    Vaults,
    Drives,
    Background,
    Diagnostics,
    /// „Sprachpakete“ of the text view.
    Languages,
    /// „Maskenlisten“ for AI agents.
    Masks,
}

#[derive(Default)]
pub(super) struct SettingsState {
    pub(super) open: bool,
    pub(super) page: SettingsPage,
    pub(super) ai_plugin: super::settings_ai_plugin::AiPluginPanel,
    pub(super) masks: settings_masks::MasksPage,
}

impl App {
    pub(super) fn open_settings(&mut self, page: SettingsPage) {
        self.settings.open = true;
        self.settings.page = page;
        if let Some(tab) = super::settings_navigation::default_share_tab(page) {
            self.share_tab = tab;
        }
    }

    pub(in crate::app) fn ui_settings(&mut self, ctx: &egui::Context) {
        let mut open = self.settings.open;
        let bounds = ctx.screen_rect().shrink(16.0);
        super::dialog_geometry::window(ctx, "settings_ui.0", "Einstellungen")
            .id(egui::Id::new("Einstellungen"))
            .open(&mut open)
            .collapsible(false)
            .default_size([756.0, 400.0])
            .vscroll(false)
            .max_size(theme::window_content_limit(ctx))
            .constrain_to(bounds)
            .show(ctx, |ui| {
                let selected = super::settings_navigation::canonical(self.settings.page);
                let count = self.open_share_request_count();
                let labels = super::settings_navigation::AREAS.map(|(page, name)| {
                    let name = if page == SettingsPage::Devices && count > 0 {
                        format!("{name} ({count})")
                    } else { name.to_owned() };
                    (page, name)
                });
                let nav = labels.iter().map(|(_, label)| {
                    super::shell_commands::command_labels::width(ui, label)
                }).fold(0.0, f32::max) + ui.spacing().scroll.bar_width + 12.0;
                let gap = ui.spacing().item_spacing.x;
                if ui.available_width() >= 572.0 && ui.available_width() - nav - gap >= 520.0 {
                    ui.horizontal_top(|ui| {
                        ui.allocate_ui_with_layout(egui::vec2(nav, ui.available_height()),
                            egui::Layout::top_down(egui::Align::Min), |ui| {
                                egui::ScrollArea::vertical().id_salt("settings.areas")
                                    .auto_shrink([false, false]).min_scrolled_height(0.0)
                                    .show(ui, |ui| self.settings_areas(ui, selected, &labels));
                            });
                        ui.vertical(|ui| self.settings_body(ui));
                    });
                } else {
                    let label = labels.iter().find(|(page, _)| *page == selected)
                        .map_or("Diagnose und Protokolle", |(_, label)| label.as_str());
                    egui::ComboBox::from_id_salt("settings_area").selected_text(label)
                        .show_ui(ui, |ui| self.settings_areas(ui, selected, &labels));
                    ui.separator();
                    self.settings_body(ui);
                }
            });
        super::licenses_ui::show_licenses_window(ctx);
        self.settings.open = open;
        if !open { input_owner::restore_focus(ctx, "settings"); }
    }

    fn settings_areas(&mut self, ui: &mut egui::Ui, selected: SettingsPage, labels: &[(SettingsPage, String)]) {
        for (page, label) in labels {
            let response = ui.selectable_label(selected == *page, label.as_str());
            if response.gained_focus() { response.scroll_to_me(None); }
            if response.clicked() && self.settings.page != *page { self.open_settings(*page); }
        }
    }

    fn settings_body(&mut self, ui: &mut egui::Ui) {
        let pending = self.open_share_request_count();
        if pending > 0 {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(theme::warning(ui), format!("{pending} offene Zugriffsanfrage(n)"));
                if ui.button("Anfragen beantworten …").clicked() {
                    self.settings.page = SettingsPage::Devices;
                    self.share_tab = 6;
                }
            });
        }
        egui::ScrollArea::vertical().min_scrolled_height(0.0)
            .id_salt(("settings_page", self.settings.page as u8))
            .auto_shrink([false, false])
            .max_height(super::dialog_geometry::remaining_height(ui, 1.0))
            .show(ui, |ui| match self.settings.page {
                SettingsPage::Appearance => self.ui_settings_appearance(ui),
                SettingsPage::Connections => {
                    self.ui_settings_share(ui);
                    let add = ui.button("Gespeicherte Verbindung hinzufügen …");
                    if add.clicked() {
                        input_owner::remember_focus(&add, "connect");
                        self.show_connect = true;
                    }
                    for connection in self.saved_connections.clone() {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(&connection.label);
                            let edit = ui.button("Bearbeiten …");
                            if edit.clicked() {
                                input_owner::remember_focus(&edit, "connect");
                                self.open_connection_edit(&connection);
                            }
                        });
                    }
                    self.ui_share_settings_content(ui);
                    egui::CollapsingHeader::new("Google Drive")
                        .id_salt("settings_cloud_v2")
                        .show(ui, |ui| self.ui_menu_cloud(ui));
                }
                SettingsPage::Updates => self.ui_settings_updates(ui),
                SettingsPage::Storage => {
                    self.ui_settings_search(ui);
                    ui.separator();
                    self.ui_temp_recovery(ui);
                }
                SettingsPage::Integration => {
                    self.ui_settings_integration(ui);
                    self.ui_settings_ai_plugin(ui);
                    self.ui_desktop_settings(ui);
                }
                SettingsPage::ThisDevice | SettingsPage::Devices | SettingsPage::Rooms => {
                    self.ui_share_settings_content(ui);
                }
                SettingsPage::Sync => {
                    ui.label("Gespeicherte Sync-Setups, Zeitpläne und laufende Synchronisationen.");
                    if ui.button("Sync-Setups verwalten …").clicked() { self.show_sync_jobs = true; }
                    for job in &self.sync_jobs { ui.label(&job.name); }
                    self.ui_settings_hash_cache(ui);
                }
                SettingsPage::Vaults => self.ui_settings_vaults(ui),
                SettingsPage::Drives => {
                    self.ui_settings_devices(ui);
                    if ui.button("Laufwerke verwalten …").clicked() { self.open_mount_manager(); }
                }
                SettingsPage::Background => self.ui_settings_background(ui),
                SettingsPage::Languages => self.ui_settings_languages(ui),
                SettingsPage::Masks => self.ui_settings_masks(ui),
                SettingsPage::Diagnostics => {
                    self.ui_share_settings_content(ui);
                    if ui.button("Hintergrundprotokoll öffnen").clicked() { self.show_daemon_log = true; }
                    self.ui_settings_search(ui);
                    self.ui_temp_recovery(ui);
                }
            });
    }

    /// Forgets the device's file digests of the sync compare (the same clear
    /// as `se doctor --clear-hash-cache` and the Android settings); a process
    /// that could not be reached is named in the message.
    fn ui_settings_hash_cache(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        ui.label("Gespeicherte Dateiprüfsummen des Abgleichs. Nach dem Leeren liest der nächste Abgleich die Dateien neu.");
        if ui
            .button("Prüfsummen-Cache leeren")
            .on_hover_text("Leert den Cache dieser App und des Hintergrunddienstes dieses Kontos. Ein Dienst, der nicht erreichbar ist, wird genannt.")
            .clicked()
        {
            let report = crate::daemon::clear_hash_cache();
            if report.complete() {
                self.notice = Some((report.summary(), std::time::Instant::now()));
            } else {
                self.error_msg = Some(report.summary());
            }
        }
    }

    fn ui_settings_vaults(&mut self, ui: &mut egui::Ui) {
        // The frame owns vault window driving; this page only opens its
        // existing actions, so the same windows are never drawn twice.
        ui.horizontal_wrapped(|ui| {
            if ui.button("Tresor erstellen …").clicked() {
                super::vault_create_ui::open_create();
            }
            if ui.button("Vorhandenen Tresor hinzufügen …").clicked() {
                super::vault_create_ui::open_add(None);
            }
        });
        let rows = Self::vault_rows(ui.ctx());
        if rows.is_empty() {
            ui.label("Die aktuelle Tresorübersicht enthält keine Einträge.");
        }
        for row in rows {
            ui.horizontal_wrapped(|ui| {
                ui.label(&row.label);
                ui.label(match row.state {
                    super::vault_models::RowState::Unlocked => "Entsperrt",
                    super::vault_models::RowState::Locked => "Gesperrt",
                    super::vault_models::RowState::Locking => "Wird gesperrt",
                    super::vault_models::RowState::Unavailable => "Nicht verfügbar",
                });
                if ui.button("Eigenschaften und Rechte …").clicked() {
                    super::vault_settings_ui::open(&row.site);
                }
            });
            if let Some(reason) = row.reason {
                ui.colored_label(theme::warning(ui), reason);
            }
        }
    }

    fn ui_settings_appearance(&mut self, ui: &mut egui::Ui) {
        theme::section(ui, "Farbschema");
        let previous = self.appearance;
        ui.horizontal_wrapped(|ui| {
            ui.radio_value(&mut self.appearance.mode, ColorMode::Light, "Hell");
            ui.radio_value(&mut self.appearance.mode, ColorMode::Dark, "Dunkel");
            ui.radio_value(
                &mut self.appearance.mode,
                ColorMode::System,
                "Wie im System",
            );
        });
        ui.label(
            RichText::new("Wird sofort auf alle Ansichten angewendet.").color(theme::muted(ui)),
        );
        theme::section(ui, "Dateiliste");
        ui.checkbox(&mut self.appearance.compact, "Kompakte Zeilen");
        ui.checkbox(
            &mut self.appearance.detailed_columns,
            "Pfad, Erstelldatum und Tiefe zusätzlich anzeigen",
        );
        ui.label(
            RichText::new("Bei einer Suche in Unterordnern erscheint der Pfad automatisch.")
                .color(theme::muted(ui)),
        );
        if self.appearance != previous {
            ui.ctx().set_theme(self.appearance.mode.preference());
            self.save_ui_state();
        }
    }

    fn ui_settings_search(&mut self, ui: &mut egui::Ui) {
        theme::section(ui, "Ordnersuche");
        ui.label("Der Index findet Ordner über die Suchleiste. Mit / beginnend suchen.");
        ui.horizontal_wrapped(|ui| {
            if self.index_building {
                ui.spinner();
                ui.label(format!("{} Ordner erfasst", self.index_progress));
                if ui.button("Abbrechen").clicked() {
                    self.cancel_index_build();
                }
            } else {
                ui.label(format!("{} Ordner im Index", self.folder_index.len()));
                if ui
                    .button(if self.folder_index.is_empty() {
                        "Index erstellen"
                    } else {
                        "Index aktualisieren"
                    })
                    .clicked()
                {
                    self.start_index_build();
                }
            }
        });
    }
}
