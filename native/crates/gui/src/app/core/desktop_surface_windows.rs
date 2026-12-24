//! Input arbitration for both hosts. Remember the owner on *both* sides
//! of the upper layers: closing a menu or accepting an edit must not pass
//! the very same event down to a file operation.
use crate::app::share_apps_ui::surface_catalog_frame::{surface_input, SurfaceInput};
use super::{Cx, MARGIN};
use crate::desktop::os::open_target;
use eframe::egui::{self, Color32, Rect, Vec2};

pub(super) fn popup(ctx: &egui::Context) -> bool {
    ctx.is_context_menu_open() || ctx.memory(|m| m.any_popup_open())
}

#[derive(Clone, Copy, Default)]
pub(super) struct Snapshot {
    pub catalog: SurfaceInput,
    pub blocked: bool,
    pub room: bool,
}

impl Snapshot {
    pub fn read(ctx: &egui::Context, state: &super::SurfaceState) -> Self {
        Self {
            catalog: surface_input(ctx),
            blocked: state.rename.is_some()
                || popup(ctx)
                || ctx.wants_keyboard_input()
                || !ctx.input(|i| i.focused),
            room: state.open_room.is_some(),
        }
    }
}

#[derive(Default)]
pub(super) struct Ownership {
    catalog_active: bool,
    pub grid_clicked: bool,
}

impl Ownership {
    pub fn events(
        &mut self,
        ctx: &egui::Context,
        before: Snapshot,
        after: Snapshot,
        transition: bool,
    ) -> Vec<egui::Event> {
        let clicked = std::mem::take(&mut self.grid_clicked);
        let catalog_changed = before.catalog.open != after.catalog.open;
        self.catalog_active = after.catalog.open
            && (after.catalog.owns_input
                || (!clicked && (self.catalog_active || before.catalog.owns_input || catalog_changed)));
        if !clicked
            && !transition
            && !catalog_changed
            && !self.catalog_active
            && !before.catalog.owns_input
            && !after.catalog.owns_input
            && !before.blocked
            && !after.blocked
            && before.room == after.room
        {
            ctx.input(|i| i.events.clone())
        } else {
            Vec::new()
        }
    }
}

/// Draw the asynchronous resolver first. Its own windows block the surface
/// even without a text cursor. Inspect this pass, not stale window geometry;
/// catalog windows painted afterwards have their own explicit ownership.
pub(super) fn show(ctx: &egui::Context) -> bool {
    crate::app::family_picker::notifications(ctx);
    let layers = ctx.memory(|memory| {
        memory.layer_ids().filter(|id| id.order == egui::Order::Middle).collect::<Vec<_>>()
    });
    let blocking = ctx.graphics(|graphics| {
        layers.iter().any(|&id| graphics.get(id).is_some_and(|paint| !paint.is_empty()))
    });
    crate::app::share_apps_ui::surface_windows(ctx);
    blocking
}

/// Connection state, "Verbinden", unreadable profiles, vaults without data
/// and the messages of finished handlings, at the work area's bottom right.
pub(super) fn status_panel(ctx: &egui::Context, area: Rect, cx: &mut Cx<'_>) {
    let lines = cx.view.status_lines();
    let offers_connect = cx.view.offers_connect();
    let profiles_broken = cx
        .view
        .model()
        .is_some_and(|model| model.tiles.profiles_error.is_some());
    if lines.is_empty() && cx.state.notices.is_empty() {
        return;
    }
    egui::Area::new(egui::Id::new("se-desktop-status"))
        .order(egui::Order::Foreground)
        .pivot(egui::Align2::RIGHT_BOTTOM)
        .fixed_pos(area.right_bottom() - Vec2::splat(MARGIN))
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                for line in &lines {
                    ui.label(line.as_str());
                }
                if offers_connect && ui.button("Verbinden").clicked() {
                    cx.view.connect();
                }
                if profiles_broken && ui.button("Geräte & Freigaben öffnen").clicked() {
                    cx.actions.open(open_target::share_page());
                }
                for (notice, _) in &cx.state.notices {
                    ui.colored_label(Color32::from_rgb(255, 154, 158), notice.as_str());
                }
            });
        });
}
