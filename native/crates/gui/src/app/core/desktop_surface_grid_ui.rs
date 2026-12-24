//! The surface view (DSK-M4, C4.2, C4.6, C4.7), written against
//! `egui::Context` only, so the eframe window and the layer backend of
//! DSK-M7 drive it alike: wallpaper, the grid of this monitor's arrangement
//! with every tile, selection by click and frame, dragging to arrange (over
//! the window's edge onto another monitor, Annahme A31), rooms opening as a
//! group of their member devices, the keys (arrows, Enter, F2, Del, Esc,
//! Ctrl+A/C/X/V, F5), files dropped from programs into the desktop folder
//! and the status panel with "Verbinden".
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke};

use super::desktop_surface_actions::{DesktopOp, SurfaceActions};
use super::desktop_surface_host::desktop_surface_metrics::Metrics;
use super::desktop_surface_host::{self as host_ui, SurfaceHost};
use super::desktop_surface_input_ui as input;
use super::desktop_surface_menu_ui::{self as menu, Cx};
use super::desktop_surface_rename_ui::{Rename, RenameOutcome};
use super::desktop_surface_tile_ui::{self as tile_ui, TileState, CELL};
use super::desktop_surface_view_model::{ItemRef, ViewModel};
use super::desktop_surface_wallpaper_ui::Wallpaper;
use crate::desktop::core::layout::{ItemId, LayoutOp};
use crate::desktop::os::store::unix_now;

#[path = "desktop_grid_projection.rs"]
pub(in crate::app) mod desktop_grid_projection;
#[path = "desktop_room_flyout.rs"]
pub(in crate::app) mod desktop_room_flyout;
#[path = "desktop_surface_windows.rs"]
mod windows;

pub use desktop_grid_projection::{cell_rect, rows_for};
use desktop_grid_projection::{EdgeHover, Projection};

/// Space between the work area's edge and the first cell.
const MARGIN: f32 = 12.0;
/// How long a message of a finished handling stays.
const NOTICE_FOR: Duration = Duration::from_secs(8);

/// What the view keeps between frames.
#[derive(Default)]
pub struct SurfaceState {
    pub selected: BTreeSet<ItemId>,
    pub focus: Option<ItemId>,
    /// The room whose member devices are shown.
    pub open_room: Option<String>,
    pub rename: Option<Rename>,
    /// Cut with Ctrl+X, shown dimmed until pasted.
    pub cut: BTreeSet<ItemId>,
    /// The session gives the surface an alpha channel (`transparent`).
    pub transparent: bool,
    band: Option<Pos2>,
    pub(super) page: usize,
    drag: Option<ItemId>,
    edge: EdgeHover,
    reveal_member: Option<ItemId>,
    keys: windows::Ownership,
    notices: Vec<(String, Instant)>,
    wallpaper: Wallpaper,
}

impl SurfaceState {
    /// `transparent`: the session gives the surface an alpha channel.
    pub fn new(transparent: bool) -> SurfaceState {
        SurfaceState {
            transparent,
            ..SurfaceState::default()
        }
    }

    /// "Aktualisieren" and F5: the wallpaper is read again, the shell sends
    /// its model anew.
    pub fn refresh(&mut self, view: &ViewModel) {
        self.wallpaper.reload();
        view.refresh();
    }

    /// A message for the status panel.
    pub fn notice(&mut self, text: String) {
        self.notices.push((text, Instant::now()));
    }
}

/// One frame of the surface.
pub fn show_surface(
    ctx: &egui::Context,
    view: &mut ViewModel,
    state: &mut SurfaceState,
    host: &dyn SurfaceHost,
    actions: &mut dyn SurfaceActions,
) {
    let now = Instant::now();
    for notice in actions.take_notices() {
        state.notices.push((notice, now));
    }
    state
        .notices
        .retain(|(_, at)| now.saturating_duration_since(*at) < NOTICE_FOR);
    let before = windows::Snapshot::read(ctx, state);
    let blocking = windows::show(ctx);
    let upper = windows::Snapshot::read(ctx, state);
    let mut cx = Cx {
        view,
        state,
        host,
        actions,
    };
    let (projection, room) = egui::CentralPanel::default()
        .frame(egui::Frame::none())
        .show(ctx, |ui| {
            let metrics = Metrics::read(ctx, ui.max_rect(), host);
            let area = metrics.work_area();
            let transparent = cx.state.transparent;
            cx.state
                .wallpaper
                .paint(ui, cx.view.config(), transparent, &metrics, host);
            if blocking || (!before.catalog.open && upper.catalog.open) {
                ui.disable();
            }
            let (projection, room) = grid(ui, area, &metrics, &mut cx);
            windows::status_panel(ctx, projection.body, &mut cx);
            (projection, room)
        })
        .inner;
    let after = windows::Snapshot::read(ctx, cx.state);
    let transition = blocking
        || upper.blocked
        || upper.catalog.owns_input
        || upper.catalog.open != after.catalog.open
        || ctx.input(|i| i.pointer.any_pressed() || i.pointer.any_released());
    let events = cx.state.keys.events(ctx, before, after, transition);
    if let Some(room) = room {
        room.keyboard(ctx, events, &mut cx);
    } else if !after.room {
        input::keyboard(ctx, events, &projection, &mut cx);
    }
    input::dropped_files(ctx, &mut cx);
}

/// A tile's platform icon (the file's own, else the first named one), cached.
fn tile_icon(
    ctx: &egui::Context,
    names: &'static [&'static str],
    file: Option<std::path::PathBuf>,
) -> Option<egui::TextureId> {
    type Cache = std::sync::Arc<
        std::sync::Mutex<std::collections::HashMap<String, Option<egui::TextureHandle>>>,
    >;
    let key = match &file {
        Some(path) => format!("path:{}", path.display()),
        None => format!("name:{}", names.join(",")),
    };
    let cache = ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<Cache>(egui::Id::new("se-desktop-icons"))
            .clone()
    });
    let mut cache = cache.lock().ok()?;
    if let Some(known) = cache.get(&key) {
        return known.as_ref().map(egui::TextureHandle::id);
    }
    let rgba = file
        .as_deref()
        .and_then(crate::app::platform_helpers::shell_icon_rgba)
        .or_else(|| crate::app::platform_helpers::named_icon_rgba(names));
    let name = format!("se-desktop-icon:{key}");
    let texture = rgba.map(|(side, rgba)| {
        let image = egui::ColorImage::from_rgba_unmultiplied([side as usize, side as usize], &rgba);
        ctx.load_texture(name, image, egui::TextureOptions::LINEAR)
    });
    let id = texture.as_ref().map(egui::TextureHandle::id);
    cache.insert(key, texture);
    id
}

// The grid and room have a single logical cursor, not one egui focus
// target per tile. Enter is handled after all windows, never as a fake click.
fn pointer_sense(drag: bool) -> Sense {
    let mut sense = if drag {
        Sense::click_and_drag()
    } else {
        Sense::click()
    };
    sense.focusable = false;
    sense
}

fn grid(
    ui: &mut egui::Ui,
    area: Rect,
    metrics: &Metrics,
    cx: &mut Cx<'_>,
) -> (Projection, Option<desktop_room_flyout::RoomKeys>) {
    let projection = Projection::new(cx.view.monitor(), area, cx.view.visible());
    let pages = projection.pages.len();
    let state = &mut *cx.state;
    state.page = state.page.min(pages - 1);
    if state.drag.is_none() {
        let room = state.open_room.as_ref().map(|id| ItemId::Room {
            room_id: id.clone(),
        });
        let focus = state
            .rename
            .as_ref()
            .map(|edit| &edit.item)
            .or(room.as_ref())
            .or(state.focus.as_ref());
        if let Some(page) = focus.and_then(|id| projection.page_of(id)) {
            state.page = page;
        }
    }
    if projection.strip(ui, &mut state.page, state.rename.is_none()) {
        state.focus = None;
        state.open_room = None;
        state.keys.grid_clicked = true;
        ui.ctx().request_repaint();
    }
    let body = projection.body;
    background(ui, body, cx);
    let now = unix_now();
    let placed = projection.placed(cx.state.page);
    for (item, rect) in &placed {
        item_tile(ui, item, *rect, now, cx);
    }
    drag_tile(ui, &projection, metrics, now, cx);
    let room = desktop_room_flyout::show(ui.ctx(), area, &placed, now, cx);
    rename_editor(ui, &placed, cx);
    rubber_band(ui, &placed, cx);
    (projection, room)
}

fn background(ui: &mut egui::Ui, area: Rect, cx: &mut Cx<'_>) {
    let response = ui.interact(
        area,
        egui::Id::new("se-desktop-surface"),
        pointer_sense(true),
    );
    if response.clicked() || response.secondary_clicked() {
        cx.state.keys.grid_clicked = true;
        cx.state.selected.clear();
        cx.state.focus = None;
        cx.state.open_room = None;
    }
    if response.drag_started() {
        let origin = ui.input(|input| input.pointer.press_origin());
        cx.state.band = origin.or(response.interact_pointer_pos());
    }
    response.context_menu(|ui| menu::surface_menu(ui, cx));
}

fn item_tile(ui: &mut egui::Ui, item: &ItemId, rect: Rect, now: i64, cx: &mut Cx<'_>) {
    let Some(found) = cx.view.lookup(item) else {
        return;
    };
    let look = tile_ui::look(found, now);
    let file = match found {
        ItemRef::File(file) => cx.view.file_path(file),
        _ => None,
    };
    let icon = tile_icon(ui.ctx(), look.icon, file);
    let is_room = matches!(found, ItemRef::Room(_));
    let id = egui::Id::new(("se-desktop-item", item.encode()));
    let mut response = ui.interact(rect, id, pointer_sense(true));
    let state = TileState {
        selected: cx.state.selected.contains(item),
        hovered: response.hovered(),
        dimmed: cx.state.cut.contains(item),
        renaming: cx
            .state
            .rename
            .as_ref()
            .is_some_and(|rename| rename.item == *item),
    };
    tile_ui::paint(ui, rect, &look, state, icon);
    if cx.state.focus.as_ref() == Some(item) {
        let accent = crate::app::theme::accent(ui);
        ui.painter().rect_stroke(rect.shrink(2.0), 2.0, (1.5, accent));
    }
    if let Some(tooltip) = &look.tooltip {
        response = response.on_hover_text(tooltip.as_str());
    }
    if response.clicked() || response.secondary_clicked() {
        cx.state.keys.grid_clicked = true;
    }
    if response.clicked() {
        let toggle = ui.input(|input| input.modifiers.command);
        select(cx.state, item, toggle);
        if is_room && !toggle {
            menu::activate(item, cx);
        }
    }
    if response.double_clicked() && !is_room {
        menu::activate(item, cx);
    }
    if response.secondary_clicked() && !cx.state.selected.contains(item) {
        select(cx.state, item, false);
    }
    if response.drag_started() {
        cx.state.edge = EdgeHover::default();
        cx.state.drag = Some(item.clone());
    }
    response.context_menu(|ui| menu::item_menu(ui, item, cx));
}

/// Selects `item` (with `toggle` in addition to the selection) and keeps the
/// keyboard's place there.
pub fn select(state: &mut SurfaceState, item: &ItemId, toggle: bool) {
    if toggle {
        if !state.selected.remove(item) {
            state.selected.insert(item.clone());
        }
    } else {
        state.selected = BTreeSet::from([item.clone()]);
    }
    state.focus = Some(item.clone());
}

/// Keep the source ID alive even when an edge turn hides its tile.
fn drag_tile(ui: &mut egui::Ui, grid: &Projection, metrics: &Metrics, now: i64, cx: &mut Cx<'_>) {
    let Some(item) = cx.state.drag.take() else {
        return;
    };
    if !ui.is_enabled() || windows::popup(ui.ctx()) {
        return;
    }
    let (pointer, down, released) = ui.input(|i| {
        (
            i.pointer.interact_pos(),
            i.pointer.primary_down(),
            i.pointer.primary_released(),
        )
    });
    let Some(pos) = pointer else {
        if down {
            cx.state.drag = Some(item);
            cx.state.edge = EdgeHover::default();
        }
        return;
    };
    if released {
        cx.state.edge = EdgeHover::default();
        let covered = metrics.screen.contains(pos)
            && ui.ctx().layer_id_at(pos).is_some_and(|layer| layer != ui.layer_id());
        if !covered {
            drop_item(&item, pos, grid, metrics, cx);
        }
        return;
    }
    if !down {
        return;
    }
    let Some(found) = cx.view.lookup(&item) else {
        return;
    };
    let look = tile_ui::look(found, now);
    let file = match found {
        ItemRef::File(file) => cx.view.file_path(file),
        _ => None,
    };
    if matches!(found, ItemRef::File(_)) && menu::drag_out_selected(ui.ctx(), &item, cx) {
        cx.state.edge = EdgeHover::default();
        return;
    }
    let ghost = Rect::from_center_size(pos, CELL);
    let icon = tile_icon(ui.ctx(), look.icon, file);
    let dim = TileState {
        dimmed: true,
        ..TileState::default()
    };
    tile_ui::paint(ui, ghost, &look, dim, icon);
    cx.state.drag = Some(item);
    let (page, wait) = cx.state.edge.update(
        Instant::now(),
        Some(pos),
        grid.body,
        cx.state.page,
        grid.pages.len(),
    );
    if page != cx.state.page {
        cx.state.page = page;
        cx.state.focus = None;
        cx.state.open_room = None;
        ui.ctx().request_repaint();
    }
    if let Some(wait) = wait {
        ui.ctx().request_repaint_after(wait);
    }
}

fn drop_item(item: &ItemId, pointer: Pos2, grid: &Projection, metrics: &Metrics, cx: &mut Cx<'_>) {
    if !metrics.screen.contains(pointer) {
        let Some(point) = metrics.global_point(cx.host, pointer) else {
            return;
        };
        if let Some(monitor) = host_ui::monitor_at(cx.host, point) {
            if monitor != grid.monitor {
                cx.view.layout_op(LayoutOp::MoveToMonitor {
                    item: item.clone(),
                    monitor,
                });
            }
        }
        return;
    }
    let Some(layout) = cx.view.model().map(|model| &model.layout) else {
        return;
    };
    let Some(cell) = grid.drop_cell(cx.state.page, pointer, layout) else {
        return;
    };
    if layout.cells.get(item).is_some_and(|source| *source != cell) {
        cx.view.layout_op(LayoutOp::Move {
            item: item.clone(),
            monitor: grid.monitor.clone(),
            col: cell.col,
            row: cell.row,
        });
    }
}

fn rename_editor(ui: &mut egui::Ui, placed: &[(ItemId, Rect)], cx: &mut Cx<'_>) {
    let Some(rename) = cx.state.rename.as_mut() else {
        return;
    };
    let Some(rect) = placed
        .iter()
        .find(|(item, _)| *item == rename.item)
        .map(|(_, rect)| *rect)
    else {
        cx.state.rename = None;
        return;
    };
    let public = matches!(rename.item, ItemId::PublicFile { .. });
    match rename.show(ui, rect) {
        RenameOutcome::Editing => {}
        RenameOutcome::Cancel => cx.state.rename = None,
        RenameOutcome::Commit { from, to } => {
            cx.state.rename = None;
            if let Some(folder) = cx.view.folder(public) {
                cx.actions.run(DesktopOp::Rename {
                    folder: folder.to_path_buf(),
                    name: from,
                    new_name: to,
                });
            }
        }
    }
}

/// The selection frame drawn from the free surface.
fn rubber_band(ui: &egui::Ui, placed: &[(ItemId, Rect)], cx: &mut Cx<'_>) {
    let Some(start) = cx.state.band else {
        return;
    };
    let (down, pointer) =
        ui.input(|input| (input.pointer.primary_down(), input.pointer.latest_pos()));
    if let Some(pointer) = pointer {
        let band = Rect::from_two_pos(start, pointer);
        let painter = ui.painter();
        painter.rect_filled(band, 0.0, Color32::from_rgba_unmultiplied(90, 150, 230, 50));
        painter.rect_stroke(
            band,
            0.0,
            Stroke::new(1.0_f32, Color32::from_rgb(120, 170, 235)),
        );
        cx.state.selected = placed
            .iter()
            .filter(|(_, rect)| rect.intersects(band))
            .map(|(item, _)| item.clone())
            .collect();
    }
    if !down {
        cx.state.band = None;
    }
}

#[cfg(test)]
#[path = "g_desk_5_tests.rs"]
mod g_desk_5_tests;
