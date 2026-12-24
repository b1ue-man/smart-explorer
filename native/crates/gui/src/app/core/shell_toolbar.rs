use super::prelude::*;
use super::*;

use crate::app::dialog_geometry::dialog_titles;
use crate::app::shell_commands::command_labels::{self, Bar};

pub(in crate::app) fn drop_text(
    ctx: &egui::Context, text: String, color: Color32, width: f32, height: f32,
) -> std::sync::Arc<egui::Galley> {
    let font = egui::FontId::proportional(22.0);
    let row_height = ctx.fonts(|f| f.row_height(&font));
    let mut job = egui::text::LayoutJob::simple(text, font, color, width);
    job.wrap.max_rows = (height / row_height).floor().max(1.0) as usize;
    ctx.fonts(|f| f.layout_job(job))
}

impl App {
    /// Full-window hint shown while files are dragged over the app.
    pub(in crate::app) fn ui_drop_overlay(&self, ctx: &egui::Context) {
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("drop_overlay"),
        ));
        let rect = ctx.screen_rect();
        painter.rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(0, 0, 0, 200));
        let hint = self.external_drop_overlay_hint(ctx.input(|i| i.modifiers.shift));
        let color = if hint.blocked { Color32::from_rgb(255, 185, 120) }
            else { Color32::from_rgb(150, 220, 255) };
        let width = (rect.width() - 32.0).max(1.0);
        let font = egui::FontId::proportional(22.0);
        let secondary = hint.secondary.map(|line| painter.layout(line, font.clone(), color, width));
        let footer = secondary.as_ref().map_or(0.0, |g| g.size().y + 6.0);
        let primary = drop_text(ctx, hint.primary, color, width, rect.height() - 24.0 - footer);
        let y = rect.center().y - (primary.size().y + footer) * 0.5;
        let bottom = y + primary.size().y + 6.0;
        painter.galley(egui::pos2(rect.center().x - primary.size().x * 0.5, y), primary, color);
        if let Some(line) = secondary {
            painter.galley(egui::pos2(rect.center().x - line.size().x * 0.5, bottom), line, color);
        }
    }

    pub(in crate::app) fn ui_toolbar(&mut self, ui: &mut egui::Ui) {
        let bar = Bar::measure(ui);
        egui::menu::bar(ui, |ui| {
            for (label, enabled, key, action, tip) in [
                ("◀", !self.history.is_empty(), 'B', AccelAct::Back, "Zurück (Alt+←)"),
                ("▶", !self.forward.is_empty(), 'N', AccelAct::Forward, "Vor (Alt+→)"),
                ("↑", !self.root_path.is_empty(), 'U', AccelAct::Up, "Eine Ebene hoch (Alt+↑)"),
            ] {
                let response = ui.add_enabled(enabled,
                    egui::Button::new(label).min_size(egui::vec2(22.0, 22.0)))
                    .on_hover_text(tip);
                self.accel_push(key, response.rect, action);
                if response.clicked() {
                    match action {
                        AccelAct::Back => self.navigate_back(),
                        AccelAct::Forward => self.navigate_forward(),
                        _ => self.navigate_up(),
                    }
                }
            }
            let pick = ui.add_sized([22.0, 22.0], egui::Button::new("…"))
                .on_hover_text("Ordner auswählen");
            self.accel_push('O', pick.rect, AccelAct::PickFolder);
            if pick.clicked() {
                let initial = self.root_path.clone();
                self.open_picker(PickerPurpose::ScanFolder, &initial);
            }

            self.ui_toolbar_path(ui, bar.remaining);
            if ui.add_sized([22.0, 22.0], egui::Button::new("✎"))
                .on_hover_text("Pfad bearbeiten (Strg+L)").clicked() {
                self.path_edit_mode = true;
                self.path_edit_focus = true;
            }
            if self.scan_running {
                if ui.add_sized([22.0, 22.0], egui::Button::new("■"))
                    .on_hover_text("Scan abbrechen").clicked() { self.cancel_scan(); }
            } else if ui.add_sized([22.0, 22.0], egui::Button::new("⟳"))
                .on_hover_text(command_labels::BACKGROUND[3]).clicked() { self.rescan(); }
            let starred = !self.root_path.is_empty()
                && self.is_favorite(&self.location_key(&self.root_path));
            if ui.add_enabled(!self.root_path.is_empty(),
                egui::Button::new(if starred { "★" } else { "☆" })
                    .min_size(egui::vec2(22.0, 22.0)))
                .on_hover_text("Ordner als Favorit speichern (Strg+B)").clicked() {
                self.star_current_folder();
            }
            if !bar.separate { self.ui_commandbar(ui, bar.direct); }
        });
        if bar.separate {
            egui::menu::bar(ui, |ui| self.ui_commandbar(ui, bar.direct));
        }
    }

    fn ui_toolbar_path(&mut self, ui: &mut egui::Ui, width: f32) {
        if self.path_edit_mode {
            if self.path_edit_focus {
                self.path_edit_draft = self.root_path.clone();
            }
            let response = ui.add_sized([width, 22.0],
                egui::TextEdit::singleline(&mut self.path_edit_draft).hint_text("Pfad eingeben…"));
            if self.path_edit_focus {
                response.request_focus();
                self.path_edit_focus = false;
            }
            if response.lost_focus() {
                self.path_edit_mode = false;
                if ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                    let draft = self.path_edit_draft.clone();
                    self.navigate_typed_path(&draft);
                }
            }
            return;
        }
        let mut destination = None;
        let colors = theme::palette(ui);
        let preserve_backslashes = self.remote.is_some() || !local_names_follow_win32_rules();
        egui::Frame::none().fill(colors.surface)
            .stroke(egui::Stroke::new(1.0_f32, colors.control_border))
            .rounding(1.0).inner_margin(egui::Margin::symmetric(4.0, 0.0))
            .show(ui, |ui| {
                let content_width = (width - 10.0).max(1.0);
                ui.set_width(content_width);
                let crumbs = navigation_path::breadcrumbs_for(&self.root_path, preserve_backslashes);
                let full: f32 = crumbs.iter().map(|crumb|
                    command_labels::width(ui, &crumb.label) + command_labels::width(ui, "›")).sum();
                if self.root_path.is_empty() {
                    ui.add_sized([content_width, 22.0],
                        egui::Label::new(RichText::new("Startseite").color(colors.muted)).truncate());
                } else if full > content_width {
                    let display = self.root_path.replace(['\r', '\n'], " ");
                    let compact = dialog_titles::shorten("…", "", &display,
                        |s| command_labels::width(ui, s) <= content_width);
                    ui.menu_button(compact, |ui| {
                        ui.set_width((ui.ctx().screen_rect().width() - 48.0).clamp(1.0, 520.0));
                        egui::ScrollArea::vertical().min_scrolled_height(0.0)
                            .max_height((ui.ctx().screen_rect().height() - 110.0).max(22.0))
                            .show(ui, |ui| {
                                if ui.button("Pfad kopieren").clicked() {
                                    ui.ctx().copy_text(self.root_path.clone());
                                    ui.close_menu();
                                }
                                for crumb in &crumbs {
                                    if ui.button(&crumb.path).clicked() {
                                        destination = Some(crumb.path.clone());
                                        ui.close_menu();
                                    }
                                }
                            });
                    }).response.on_hover_text(&self.root_path);
                } else {
                    ui.horizontal(|ui| {
                        for (index, crumb) in crumbs.iter().enumerate() {
                            if index > 0 { ui.label(RichText::new("›").color(colors.muted)); }
                            if ui.add(egui::Button::new(&crumb.label).frame(false))
                                .on_hover_text(&crumb.path).clicked() {
                                destination = Some(crumb.path.clone());
                            }
                        }
                    });
                }
            });
        if let Some(path) = destination {
            self.navigate_in_current_backend(&path);
        }
    }
}
