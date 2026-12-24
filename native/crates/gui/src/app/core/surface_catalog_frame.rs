//! Detached program windows use the device panel without its enclosing scroll
//! area. Each endpoint keeps its own controls; only explicit opens raise it.
use super::{catalog, State};
use crate::app::dialog_geometry::{self, dialog_regions, dialog_titles};
use crate::share::PeerOpenTarget;
use eframe::egui;

const WIDTH: f32 = 520.0;

#[derive(Clone)]
struct Surface {
    target: PeerOpenTarget,
    label: String,
    id: egui::Id,
}

fn windows_id() -> egui::Id {
    egui::Id::new("device-apps-windows")
}

pub(super) fn window_id(target: &PeerOpenTarget) -> egui::Id {
    windows_id().with(target.endpoint_prefix())
}

pub fn open_surface(ctx: &egui::Context, target: PeerOpenTarget, label: String) {
    let id = window_id(&target);
    ctx.data_mut(|d| {
        let windows = d.get_temp_mut_or_insert_with(windows_id(), Vec::<Surface>::new);
        // A second launcher may use a different alias for the same endpoint.
        // Raise the existing window without renaming it or replacing its state.
        if !windows.iter().any(|w| w.target == target) {
            windows.push(Surface { target, label, id });
        }
        d.insert_temp(windows_id().with("raise"), Some(id));
    });
    ctx.request_repaint();
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(in crate::app) struct SurfaceInput {
    pub(in crate::app) open: bool,
    pub(in crate::app) owns_input: bool,
}

/// Called before the grid reads raw keys or semantic clipboard events. A
/// pointer press can precede egui's focus change later in the same pass.
pub(in crate::app) fn surface_input(ctx: &egui::Context) -> SurfaceInput {
    let (windows, raise) = ctx.data(|d| {
        (
            d.get_temp::<Vec<Surface>>(windows_id()).unwrap_or_default(),
            d.get_temp::<Option<egui::Id>>(windows_id().with("raise"))
                .flatten(),
        )
    });
    if windows.is_empty() {
        return SurfaceInput::default();
    }
    let focus = ctx.memory(|m| m.focused());
    let focused_layer = focus.and_then(|id| ctx.read_response(id)).map(|r| r.layer_id);
    let pointer = ctx.input(|i| {
        (i.pointer.any_down() || i.pointer.any_released())
            .then(|| i.pointer.interact_pos())
            .flatten()
    });
    let pressed_layer = pointer.and_then(|pos| ctx.layer_id_at(pos));
    let owns_input = windows.iter().any(|w| {
        let layer = egui::LayerId::new(egui::Order::Middle, w.id);
        raise == Some(w.id)
            || focus == Some(w.id.with("search"))
            || focused_layer == Some(layer)
            || pressed_layer == Some(layer)
    });
    SurfaceInput {
        open: true,
        owns_input,
    }
}

pub(super) fn windows(
    ctx: &egui::Context,
    mut panel: impl FnMut(&mut egui::Ui, &PeerOpenTarget),
) {
    let (windows, raise) = ctx.data_mut(|d| {
        (
            d.get_temp::<Vec<Surface>>(windows_id()).unwrap_or_default(),
            d.remove_temp::<Option<egui::Id>>(windows_id().with("raise"))
                .flatten(),
        )
    });
    for window in windows {
        let id = window.id;
        let width = ctx.memory(|m| m.area_rect(id)).map_or(WIDTH, |rect| {
            let frame = egui::Frame::window(&ctx.style());
            rect.width() - frame.inner_margin.sum().x - frame.outer_margin.sum().x
        });
        let variable = format!("· {}", window.label);
        let title = dialog_titles::fit(ctx, "Programme", &variable, width);
        let mut open = true;
        dialog_geometry::transient(ctx, id, title)
            .open(&mut open)
            .default_width(WIDTH)
            .collapsible(false)
            .vscroll(false)
            .show(ctx, |ui| panel(ui, &window.target));
        if !open {
            ctx.data_mut(|d| {
                d.get_temp_mut_or_insert_with(windows_id(), Vec::<Surface>::new)
                    .retain(|w| w.id != id);
            });
        } else if raise == Some(id) {
            // The first invisible sizing pass may disable the text edit.
            // Set focus after registration and only on an explicit open.
            ctx.memory_mut(|m| m.request_focus(id.with("search")));
            ctx.move_to_top(egui::LayerId::new(egui::Order::Middle, id));
        }
    }
}

/// Keep the same mutable state across both regions without drawing controls
/// twice. The embedded panel instead places the controls in its existing flow.
pub(super) fn show<R>(
    ui: &mut egui::Ui,
    state: &mut State,
    contents: impl FnOnce(&mut egui::Ui, &mut State, Option<catalog::Page>) -> R,
) -> R {
    let id = ui.layer_id().id;
    let width = ui.available_width();
    let header = catalog::header_height(ui, state);
    dialog_regions::show(ui, id.with("apps"), header, 0.0, |ui, regions| {
        regions.body(
            ui,
            |ui| {
                let page = catalog::header(ui, state, id.with("search"));
                (state, page)
            },
            |ui, (state, page)| {
                ui.set_max_width(ui.available_width().min(width));
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                if page.changed {
                    ui.scroll_to_cursor(Some(egui::Align::TOP));
                }
                contents(ui, state, Some(page))
            },
        )
    })
}
