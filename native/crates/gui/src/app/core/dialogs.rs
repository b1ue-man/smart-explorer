use super::prelude::*;
use super::*;
use crate::app::theme;

use super::dialog_geometry::{dialog_regions, dialog_titles};
use super::shell_commands::command_labels;

pub(in crate::app) fn file_title(
    ctx: &egui::Context,
    id: egui::Id,
    short: &str,
    name: &str,
    default_width: f32,
) -> String {
    let frame = egui::Frame::window(&ctx.style());
    let width = ctx.memory(|m| m.area_rect(id)).map_or(default_width, |r|
        r.width() - frame.inner_margin.sum().x - frame.outer_margin.sum().x
    ).min(theme::window_content_limit(ctx).x);
    if short == "Ansicht" {
        let font = egui::TextStyle::Heading.resolve(&ctx.style());
        let suffix = " – Ansicht";
        let reserve = ctx.fonts(|f| f.layout_no_wrap(suffix.into(), font, Color32::WHITE).size().x);
        let value = dialog_titles::fit(ctx, "", name, width - reserve);
        if !value.is_empty() { return format!("{value}{suffix}"); }
    } else {
        let prefix = format!("{short}:");
        let value = dialog_titles::fit(ctx, &prefix, name, width);
        if value != prefix { return value; }
    }
    short.to_owned()
}

/// The unabridged value also supplies a selectable, accessible name.
pub(in crate::app) fn original(ui: &mut egui::Ui, name: &str) {
    egui::ScrollArea::vertical().id_salt("original_name")
        .min_scrolled_height(0.0).max_height(45.0).show(ui, |ui| {
            ui.add(egui::Label::new(name).selectable(true).wrap());
        });
}

impl App {
    pub(in crate::app) fn ui_rename_dialog(&mut self, ctx: &egui::Context) {
        let mut confirm = false;
        let mut cancel = false;
        let mut focus = self.rename_focus;
        if let Some((path, draft)) = self.rename_open.as_mut() {
            let title = path.rsplit('/').next().unwrap_or("").to_string();
            let id = egui::Id::new("dialogs.0");
            let caption = file_title(ctx, id, "Umbenennen", &title, 440.0);
            let mut open = true;
            super::dialog_geometry::window(ctx, "dialogs.0", caption)
                .id(id).open(&mut open).vscroll(false)
                .default_size([440.0, 140.0])
                .collapsible(false)
                .resizable(true)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    let footer = dialog_regions::actions_height(ui, &["Umbenennen", "Abbrechen"]);
                    dialog_regions::show(ui, "rename.fields", 0.0, footer, |ui, regions| {
                        regions.body(ui, |_| (), |ui, ()| {
                            original(ui, &title);
                            let edit = ui.add(egui::TextEdit::singleline(draft).desired_width(f32::INFINITY));
                            if focus {
                                edit.request_focus();
                                edit.scroll_to_me(None);
                                focus = false;
                            }
                            if edit.lost_focus() && !ui.memory(|m| m.any_popup_open())
                                && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                confirm = true;
                            }
                        });
                        if !ui.memory(|m| m.any_popup_open())
                            && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                            cancel = true;
                        }
                        ui.horizontal_wrapped(|ui| {
                            if ui.button(RichText::new("Umbenennen").strong()).clicked() {
                                confirm = true;
                            }
                            if ui.button("Abbrechen").clicked() { cancel = true; }
                        });
                    });
                });
            cancel |= !open;
        }
        self.rename_focus = focus;
        if confirm {
            self.confirm_rename();
        } else if cancel {
            self.rename_open = None;
        }
    }

    pub(in crate::app) fn ui_update_dialog(&mut self, ctx: &egui::Context) {
        let ready = match self.update_ready.clone() {
            Some(ready) if self.show_update_dialog => ready,
            None => return,
            Some(_) => return,
        };
        let version = ready.version().to_string();
        let mut restart = false;
        let mut later = false;
        let mut discard = false;
        super::dialog_geometry::window(ctx, "dialogs.1", "Update bereit")
            .id(egui::Id::new("Update bereit"))
            .collapsible(false)
            .resizable(true)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                let message = match &ready {
                    ReadyUpdate::Staged(_) => format!(
                        "Version {version} wurde geprüft und bereitgestellt. Installiert wird sie erst nach Ihrer Bestätigung."
                    ),
                    ReadyUpdate::InstalledRollback { .. } => format!(
                        "Version {version} wurde für den Rollback eingesetzt. Zum Übernehmen ist ein Neustart nötig."
                    ),
                };
                ui.label(message);
                // E12: a bundle without valid release signature says so.
                if let ReadyUpdate::Staged(bundle) = &ready {
                    if let Some(unsigned) = bundle.unsigned() {
                        ui.colored_label(
                            theme::warning(ui),
                            format!("Unsigniert: {}", unsigned.explanation()),
                        );
                    }
                }
                ui.colored_label(
                    theme::muted(ui),
                    "„Später“ behält das Update; es installiert sich beim Schließen dieses Fensters, ohne erneute Frage.",
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button(RichText::new("Jetzt neu starten").strong()).clicked() {
                        restart = true;
                    }
                    if ui.button("Später").clicked() {
                        later = true;
                    }
                    if matches!(&ready, ReadyUpdate::Staged(_))
                        && ui.button("Verwerfen").clicked()
                    {
                        discard = true;
                    }
                });
            });
        if restart {
            if self.desktop_sync_active() {
                self.request_sync_exit(super::sync_exit_gate::ExitIntent::Update);
            } else {
                self.apply_ready_update(ctx, ready);
            }
        } else if discard {
            let ReadyUpdate::Staged(bundle) = &ready else {
                return;
            };
            match crate::updater::discard_staged_update(bundle) {
                Ok(()) => {
                    self.update_ready = None;
                    self.show_update_dialog = false;
                    self.notice = Some((
                        format!("Gestagtes Update v{version} verworfen"),
                        std::time::Instant::now(),
                    ));
                }
                Err(error) => {
                    self.error_msg = Some(format!("Gestagtes Update verwerfen: {error}"));
                }
            }
        } else if later {
            self.show_update_dialog = false;
            if matches!(ready, ReadyUpdate::InstalledRollback { .. }) {
                self.update_ready = None;
            }
            self.notice = Some((
                format!("Update v{version} bleibt für später bereit"),
                std::time::Instant::now(),
            ));
        }
    }

    /// First-run liability notice. Modal-ish (foreground, dimmed backdrop);
    /// must be acknowledged once. The acceptance is recorded in appdata so it
    /// doesn't reappear.
    pub(in crate::app) fn ui_disclaimer(&mut self, ctx: &egui::Context) {
        if !self.show_disclaimer {
            return;
        }
        // Fill the viewport even though the main layout is intentionally not
        // rendered while this first-run gate is open.
        egui::Area::new(egui::Id::new("disclaimer_backdrop"))
            .order(egui::Order::Background)
            .show(ctx, |ui| {
                let r = ui.ctx().screen_rect();
                ui.painter()
                    .rect_filled(r, 0.0, Color32::from_black_alpha(200));
            });
        let mut accept = false;
        super::dialog_geometry::window(ctx, "dialogs.2", "Hinweis & Haftungsausschluss")
            .id(egui::Id::new("Hinweis & Haftungsausschluss"))
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(true)
            .default_size([560.0, 480.0])
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .min_scrolled_height(0.0)
                    .max_height(super::dialog_geometry::remaining_height(ui, 2.0))
                    .show(ui, |ui| {
                        ui.label(DISCLAIMER_TEXT);
                    });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui
                        .button(
                            RichText::new("Verstanden — auf eigenes Risiko fortfahren").strong(),
                        )
                        .clicked()
                    {
                        accept = true;
                    }
                    if ui.button("Beenden").clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
            });
        if accept {
            if let Err(error) = std::fs::write(appdata_file("disclaimer_ack.txt"), "1") {
                self.error_msg = Some(format!(
                    "Haftungshinweis konnte nicht dauerhaft bestätigt werden: {error}"
                ));
            }
            self.show_disclaimer = false;
        }
    }

    pub(in crate::app) fn ui_help_dialog(&mut self, ctx: &egui::Context) {
        let mut open = self.show_help;
        super::dialog_geometry::window(ctx, "dialogs.3", "Tastenkürzel")
            .id(egui::Id::new("Tastenkürzel"))
            .open(&mut open)
            .resizable(true)
            .default_size([600.0, 520.0])
            .max_size(theme::window_content_limit(ctx))
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().min_scrolled_height(0.0).auto_shrink([false, false]).max_height(super::dialog_geometry::remaining_height(ui, 1.0))
                    .show(ui, |ui| {
                    let groups: &[(&str, &[(&str, &str)])] = &[
                        (
                            "Navigation",
                            &[
                                ("Alt+←/→", "Zurück / Vor"),
                                ("Alt+↑  ·  Rücktaste", "Eine Ebene hoch"),
                                ("Eingabe", "Öffnen (Ordner betreten / Datei öffnen)"),
                                ("F5", "Aktualisieren"),
                                ("Strg+L", "Pfad bearbeiten"),
                                ("Strg+R", "Rekursiv umschalten"),
                                ("Strg+F  ·  F3", "Suchleiste (Filter / Pfad / Befehl); F3 bei einer gewählten Datei: Ansehen"),
                                ("Strg+Umschalt+O", "Ordnersuche (alle indizierten Ordner)"),
                                (
                                    "Suchleiste",
                                    "Tippen filtert · Pfad oder C:\\… öffnen · .. (…) hoch · ›  für Befehle",
                                ),
                                ("↑/↓ in der Leiste", "Vorschläge (Wurzeln, Ordnersprünge, Befehle)"),
                                (
                                    "Leiste → Eingabe",
                                    "1 Treffer: öffnen/betreten (Leiste bleibt aktiv); mehrere: in die Liste springen",
                                ),
                                (
                                    "Liste → Eingabe",
                                    "Öffnen; bei Ordner aus der Suche zurück zur Leiste",
                                ),
                                ("·  ›Analyse", "Speicher-Analyse: Treemap, größte Ordner/Dateien"),
                            ],
                        ),
                        (
                            "Suche in Dateien und Ansicht",
                            &[
                                ("Strg+Umschalt+F", "In Dateien suchen (Notepad++-Felder, Regex, Ordnerpfad-Regex)"),
                                command_labels::REPLACE_HELP,
                                ("F4 / Umschalt+F4", "Nächster / voriger Treffer der Suchergebnisse"),
                                ("Doppelklick / Eingabe im Ergebnis", "Textansicht an der Trefferzeile"),
                                ("F3 (Datei gewählt)", "Datei in der Textansicht"),
                                ("In der Ansicht: Strg+F", "In der Datei suchen; F3 / Umschalt+F3 nächster / voriger"),
                                ("In der Ansicht: Strg+G", "Gehe zu Zeile"),
                                ("In der Ansicht: Strg+C", "Ausgewählte Zeilen kopieren (Zeilennummern anklicken)"),
                            ],
                        ),
                        (
                            "Tabs",
                            &[
                                ("Strg+T", "Neuer Tab"),
                                ("Strg+W", "Tab schließen"),
                                ("Strg+Tab / Strg+Umschalt+Tab", "Nächster / vorheriger Tab"),
                                ("Alt+1 bis Alt+8", "Tab 1 bis 8"),
                                ("Alt+9", "letzter Tab"),
                                ("Alt, dann 1 bis 9", "Tab 1 bis 9"),
                                ("F6 · Alt, dann S", "Zwei Bereiche"),
                                (
                                    "Alt (tippen)",
                                    "Tastenkürzel einblenden: Buchstabe/Ziffer wählt das Bedienelement (Esc schließt)",
                                ),
                            ],
                        ),
                        (
                            "Auswahl",
                            &[
                                ("Klick / Ziehen", "Auswählen / Rechteck-Auswahl"),
                                ("Strg+Klick", "Einzeln hinzufügen/entfernen"),
                                ("Umschalt+Klick / Umschalt+Pfeile", "Bereich auswählen"),
                                ("Strg+A", "Alles auswählen"),
                                ("Strg+I", "Auswahl umkehren"),
                                ("Esc", "Auswahl aufheben"),
                                ("↑/↓ · Bild ↑/↓ · Pos1/Ende", "Cursor bewegen"),
                                ("Tippen", "Zum Eintrag springen"),
                            ],
                        ),
                        (
                            "Dateiaktionen",
                            &[
                                ("Strg+C / Strg+X / Strg+V", "Kopieren / Ausschneiden / Einfügen"),
                                ("Strg+Umschalt+C", "Pfade als Text kopieren"),
                                (
                                    "Entf",
                                    "Papierkorb, sofern verfügbar; sonst endgültig mit Bestätigung",
                                ),
                                (
                                    "Umschalt+Entf",
                                    "Endgültig löschen, sofern die Quelle dies unterstützt",
                                ),
                                ("F2", "Umbenennen"),
                                ("Strg+Umschalt+N", "Neuer Ordner"),
                                ("Alt+Eingabe", "Eigenschaften"),
                                ("Strg+Umschalt+E", "Im Explorer anzeigen"),
                                ("Strg+B", "Aktuellen Ordner zu Favoriten"),
                            ],
                        ),
                        ("Sonstiges", &[("F1", "Diese Hilfe")]),
                    ];
                    for (title, rows) in groups {
                        ui.add_space(4.0);
                        ui.label(RichText::new(*title).strong().color(theme::accent(ui)));
                        if ui.available_width() < 560.0 {
                            for (k, d) in *rows {
                                ui.add(egui::Label::new(format!("{k} — {d}")).wrap());
                            }
                            continue;
                        }
                        egui::Grid::new(*title)
                            .num_columns(2)
                            .striped(true)
                            .spacing([16.0, 2.0])
                            .show(ui, |ui| {
                                for (k, d) in *rows {
                                    ui.label(RichText::new(*k).monospace());
                                    ui.add(egui::Label::new(*d).wrap());
                                    ui.end_row();
                                }
                            });
                    }
                });
            });
        self.show_help = open;
    }
}
