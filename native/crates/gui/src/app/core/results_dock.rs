//! A constrained panel must never turn its projected height into a wish.
use super::{PanelAction, ResultsPanel, SearchResults};
use crate::app::frame_layout::workspace_budget::{self, Section};
use crate::app::{dialog_geometry::dialog_regions, theme};
use eframe::egui;

#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub(in crate::app) enum Dock {
    #[default]
    Hidden,
    Below(f32),
    Instead(f32),
}

impl Dock {
    pub(in crate::app) fn plan(rest: f32, reserve: f32, minimum: f32, page: Section) -> Self {
        let maximum = (rest - reserve).max(0.0);
        match page {
            Section::Files if maximum >= minimum => Self::Below(maximum),
            Section::Results => Self::Instead(rest.max(0.0)),
            _ => Self::Hidden,
        }
    }

    pub(in crate::app) fn prepare(ctx: &egui::Context, reserve: f32, page: Section) -> Self {
        let spacing = &ctx.style().spacing;
        let min = 3.0 * spacing.interact_size.y + 6.0 * spacing.item_spacing.y + 12.0;
        let dock = Self::plan(ctx.available_rect().height(), reserve, min, page);
        let id = workspace_budget::key(ctx).with("dock");
        ctx.data_mut(|d| d.insert_temp(id, dock));
        dock
    }
}

impl ResultsPanel {
    pub(in crate::app) fn show(
        &mut self,
        ctx: &egui::Context,
        results: &mut SearchResults,
        running: bool,
    ) -> Vec<PanelAction> {
        let mut actions = Vec::new();
        let id = workspace_budget::key(ctx).with("dock");
        let dock = ctx.data(|d| d.get_temp::<Dock>(id)).unwrap_or_default();
        let wish_id = id.with("height");
        let wish = ctx.data(|d| d.get_temp::<f32>(wish_id)).unwrap_or_else(|| {
            let previous = egui::containers::panel::PanelState::load(ctx,
                egui::Id::new("content_search_results")).map_or(220.0, |p| p.size().y);
            let initial = previous.max(96.0);
            ctx.data_mut(|d| d.insert_temp(wish_id, initial));
            initial
        });
        let (height, resizable) = match dock {
            Dock::Hidden => {
                self.rect = None;
                self.show_within(ctx, &mut actions);
                return actions;
            }
            Dock::Below(max) => (wish.min(max), true),
            Dock::Instead(rest) => (rest, false),
        };
        let panel = egui::TopBottomPanel::bottom(id.with("projection"))
            .exact_height(height)
            .show(ctx, |ui| {
                ui.set_clip_rect(ui.clip_rect().intersect(ui.max_rect()));
                if resizable {
                    let top = ui.max_rect().top();
                    let (_, handle) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 5.0), egui::Sense::drag(),
                    );
                    let handle = handle.on_hover_cursor(egui::CursorIcon::ResizeVertical);
                    ui.painter().hline(handle.rect.x_range(), handle.rect.center().y,
                        egui::Stroke::new(1.0, theme::palette(ui).border));
                    if handle.dragged() {
                        if let Some(pos) = handle.interact_pointer_pos() {
                            let available = (height + top + 2.5 - pos.y).max(96.0);
                            ctx.data_mut(|d| d.insert_temp(wish_id, available));
                            ctx.request_repaint();
                        }
                    }
                }
                ui.horizontal(|ui| {
                    if ui.button("×").on_hover_text("Ausblenden").clicked() {
                        self.visible = false;
                        if !resizable { workspace_budget::files(ctx); }
                    }
                    if running && ui.button("Abbrechen").clicked() {
                        actions.push(PanelAction::CancelRuns);
                    }
                    if !resizable && ui.button("Dateien").clicked() {
                        workspace_budget::files(ctx);
                    }
                    ui.add(egui::Label::new(egui::RichText::new("Suchergebnisse").strong()).truncate());
                });
                let row = ui.spacing().interact_size.y;
                let wanted = dialog_regions::actions_height(ui, &["Leeren", "Rückgängig"])
                    + self.notice.as_ref().map_or(0.0, |n| dialog_regions::label_height(ui, n) + 3.0);
                let cap = (ui.available_height() - row - 6.0).max(0.0);
                egui::ScrollArea::vertical().id_salt("results.details")
                    .min_scrolled_height(0.0).max_height(wanted.min(cap))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("Leeren").clicked() { actions.push(PanelAction::Clear); }
                            if let Some((search, label)) = self.undo_target(results) {
                                if ui.button("Rückgängig").on_hover_text(label).clicked() {
                                    actions.push(PanelAction::Undo(search));
                                }
                            }
                        });
                        if let Some(notice) = &self.notice {
                            ui.add(egui::Label::new(egui::RichText::new(notice).color(theme::danger(ui))).wrap());
                        }
                    });
                ui.scope(|ui| self.body(ui, results, running, &mut actions));
            });
        self.rect = self.visible.then_some(panel.response.rect.intersect(ctx.screen_rect()));
        self.show_within(ctx, &mut actions);
        actions
    }
}
