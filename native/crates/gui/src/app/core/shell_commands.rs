use super::prelude::*;
use super::*;

#[path = "command_labels.rs"]
pub(in crate::app) mod command_labels;

use command_labels::{Command, ORDER};
use super::frame_keyboard::input_owner;

fn menu_body(ui: &mut egui::Ui, width: f32, render: impl FnOnce(&mut egui::Ui)) {
    let client = ui.ctx().screen_rect();
    ui.set_width(width.min((client.width() - 36.0).max(1.0)));
    egui::ScrollArea::vertical()
        .min_scrolled_height(0.0)
        .max_height((client.height() - 96.0).max(22.0))
        .show(ui, render);
}

impl App {
    pub(in crate::app) fn share_button(&self, ui: &mut egui::Ui) -> egui::Response {
        let label = self.share_target_label();
        let response = ui.button(command_labels::SHARE);
        command_labels::accessible(&response, format!("{} · {label}", command_labels::SHARE));
        response.on_hover_text(label)
    }

    pub(in crate::app) fn ui_commandbar(&mut self, ui: &mut egui::Ui, direct: usize) {
        let (inline, more) = ORDER.split_at(direct);
        let mut split_anchor = None;
        for &cmd in inline {
            let response = self.draw_command(ui, cmd, false);
            if cmd == Command::View { split_anchor = Some(response.rect); }
        }
        let overflow = ui.menu_button("»", |ui| {
            menu_body(ui, 320.0, |ui| {
                for &cmd in more {
                    self.draw_command(ui, cmd, true);
                }
                if !more.is_empty() { ui.separator(); }
                self.ui_file_menu(ui);
            });
        }).response.on_hover_text("Weitere Befehle");
        self.accel_push('S', split_anchor.unwrap_or(overflow.rect), AccelAct::Split);
    }

    fn draw_command(&mut self, ui: &mut egui::Ui, cmd: Command, nested: bool) -> egui::Response {
        let label = cmd.label();
        let response = ui.push_id(("explorer.command", cmd), |ui| match cmd {
            Command::Recursive => {
                let r = ui.toggle_value(&mut self.recursive, label)
                    .on_hover_text("Unterordner durchsuchen (Strg+R) · mit aktivem Filter werden nur Treffer behalten");
                if r.changed() && !self.root_path.is_empty() { self.rescan(); }
                r
            }
            Command::Settings | Command::Share => {
                let r = if cmd == Command::Settings { ui.button(label) } else { self.share_button(ui) };
                if r.clicked() {
                    input_owner::remember_focus(&r, "settings");
                    if cmd == Command::Share {
                        self.show_share = true;
                    } else {
                        self.settings.open = !self.settings.open;
                    }
                    if nested { ui.close_menu(); }
                }
                r
            }
            Command::New | Command::Connect | Command::Sync | Command::View => {
                let enabled = cmd != Command::New || !self.root_path.is_empty();
                ui.add_enabled_ui(enabled, |ui| {
                    let contents = |ui: &mut egui::Ui| match cmd {
                        Command::New => self.ui_new_menu(ui),
                        Command::Connect => {
                            self.ui_menu_connect(ui);
                            if crate::mount::drive_mount_supported() && ui.button("Remote-Laufwerke…").clicked() {
                                self.open_mount_manager();
                                ui.close_menu();
                            }
                        }
                        Command::Sync => self.ui_menu_sync(ui),
                        _ => self.ui_view_menu(ui),
                    };
                    if nested {
                        // Expand in the same bounded scroller. A second flyout
                        // cannot fit next to » on a half-width client.
                        egui::CollapsingHeader::new(label).id_salt(cmd)
                            .show(ui, contents).header_response
                    } else {
                        ui.menu_button(label, |ui| menu_body(ui, 320.0, contents)).response
                    }
                }).inner
            }
        }).inner;
        if response.gained_focus() { response.scroll_to_me(None); }
        response
    }

    fn ui_new_menu(&mut self, ui: &mut egui::Ui) {
        if ui.button("Ordner").clicked() {
            self.create_new_folder();
            ui.close_menu();
        }
        ui.separator();
        for (label, base, ext) in [
            ("Textdatei", "Neue Textdatei", "txt"),
            ("Markdown", "Neue Notiz", "md"),
            ("CSV-Tabelle", "Neue Tabelle", "csv"),
            ("JSON", "Neue Datei", "json"),
            ("HTML", "Neue Seite", "html"),
            ("Rust-Datei", "Neue Datei", "rs"),
        ] {
            if ui.button(label).clicked() {
                self.create_new_file(base, ext);
                ui.close_menu();
            }
        }
    }

    fn ui_file_menu(&mut self, ui: &mut egui::Ui) {
        let selected = !self.selection.is_empty();
        ui.strong("Öffnen und anzeigen");
        // Also the way to the search and the view where the local Windows
        // shell menu and Linux (no local context menu) have no own entry.
        if ui
            .add_enabled(
                !self.root_path.is_empty(),
                egui::Button::new(command_labels::FIND),
            )
            .on_hover_text("Volltextsuche im aktuellen Ordner (wie Notepad++)")
            .clicked()
        {
            self.open_find_in_files(None);
            ui.close_menu();
        }
        if ui
            .add_enabled(
                !self.root_path.is_empty(),
                egui::Button::new(command_labels::REPLACE),
            )
            .on_hover_text("Text in Dateien des aktuellen Ordners ersetzen (wie Notepad++)")
            .clicked()
        {
            self.open_replace_in_files(None);
            ui.close_menu();
        }
        let file = self.single_selected_file();
        if ui
            .add_enabled(file.is_some(), egui::Button::new("Ansehen   F3"))
            .on_hover_text("Ausgewählte Datei in der Textansicht öffnen")
            .clicked()
        {
            if let Some(index) = file {
                let ctx = ui.ctx().clone();
                self.open_text_view_entry(&ctx, index);
            }
            ui.close_menu();
        }
        ui.separator();
        ui.strong("Kopieren und verschieben");
        for (label, cut) in [
            ("Kopieren   Strg+C", false),
            ("Ausschneiden   Strg+X", true),
        ] {
            if ui.add_enabled(selected, egui::Button::new(label)).clicked() {
                self.clipboard_copy_files(cut);
                ui.close_menu();
            }
        }
        if ui
            .add_enabled(
                !self.root_path.is_empty(),
                egui::Button::new("Einfügen   Strg+V"),
            )
            .clicked()
        {
            self.clipboard_paste_files();
            ui.close_menu();
        }
        ui.separator();
        ui.strong("Freigeben");
        if ui
            .add_enabled(
                selected && self.remote.is_none(),
                egui::Button::new("Über Quick Share senden…"),
            )
            .on_hover_text("Ausgewählte lokale Dateien oder Ordner per Quick Share im LAN senden")
            .clicked()
        {
            self.open_quickshare_send_selected();
            ui.close_menu();
        }
        ui.separator();
        ui.strong("Verwalten");
        if ui.add_enabled(self.selection.len() == 1, egui::Button::new("Umbenennen   F2")).clicked() {
            self.open_rename();
            ui.close_menu();
        }
        ui.separator();
        let disposition = self
            .remote
            .as_ref()
            .map(|remote| remote.backend.delete_disposition());
        let (label, tip) = match disposition {
            Some(crate::vfs::DeleteDisposition::Permanent) => (
                "Löschen…",
                "Server löscht endgültig; Bestätigung erforderlich",
            ),
            Some(crate::vfs::DeleteDisposition::Unsupported) => {
                ("Löschen", "Diese Quelle ist schreibgeschützt")
            }
            _ => (
                "In Papierkorb",
                "Ausgewählte Einträge in den Papierkorb verschieben",
            ),
        };
        if ui
            .add_enabled(
                selected && disposition != Some(crate::vfs::DeleteDisposition::Unsupported),
                egui::Button::new(label),
            )
            .on_hover_text(tip)
            .clicked()
        {
            self.trash_selected();
            ui.close_menu();
        }
    }

    fn ui_view_menu(&mut self, ui: &mut egui::Ui) {
        let split = ui.selectable_label(self.split, command_labels::SPLIT);
        command_labels::accessible(&split, command_labels::split_action(self.split).to_owned());
        if split.clicked() {
            self.toggle_split();
            ui.close_menu();
        }
        if ui
            .checkbox(&mut self.show_summary, "Zusammenfassung")
            .changed()
        {
            self.save_ui_state();
        }
        if ui
            .checkbox(&mut self.appearance.detailed_columns, "Zusätzliche Spalten")
            .on_hover_text("Pfad, Erstelldatum und Verzeichnistiefe anzeigen")
            .changed()
        {
            self.save_ui_state();
        }
        if ui
            .checkbox(&mut self.appearance.compact, "Kompakte Dateizeilen")
            .changed()
        {
            self.save_ui_state();
        }
        ui.separator();
        if ui.checkbox(&mut self.dirs_first, "Ordner zuerst").changed() {
            if !self.root_path.is_empty() {
                self.dir_sort
                    .insert(self.location_key(&self.root_path), self.dirs_first);
                if let Err(error) = save_dir_sort(&self.dir_sort) {
                    self.error_msg = Some(format!("Ordnersortierung speichern: {error}"));
                }
            }
            self.recompute_view();
        }
        if ui
            .selectable_label(self.show_analytics, "Speicheranalyse…")
            .clicked()
        {
            self.show_analytics = !self.show_analytics;
            if !self.show_analytics {
                self.cancel_analytics_scan();
                self.cancel_reclaim_scan();
            }
            ui.close_menu();
        }
        let has_results = !self.text_tools.results.records.is_empty();
        ui.add_enabled(
            has_results,
            egui::Checkbox::new(&mut self.text_tools.panel.visible, "Suchergebnisse"),
        );
        if ui.button("Tastenkürzel   F1").clicked() {
            self.show_help = true;
            ui.close_menu();
        }
    }
}
