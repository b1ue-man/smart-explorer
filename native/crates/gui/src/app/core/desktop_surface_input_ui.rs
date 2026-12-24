//! Keys and dropped files of the surface (DSK-M4, C4.7): arrows move the
//! selection to the nearest tile, Enter opens, F2 renames, Del moves to the
//! recycle bin, Esc clears, Ctrl+A selects all, Ctrl+C/X/V copy, cut and
//! paste desktop files, F5 refreshes; files dropped from programs go into
//! the desktop folder (Windows, X11; Wayland: `DESKTOP-WAYLAND-DND`). egui
//! turns Ctrl+C/X/V into its Copy, Cut and Paste events; a paste reaches the
//! surface only while the clipboard holds text (the surface's own copies put
//! their paths there outside Windows).
use std::path::{Path, PathBuf};

use eframe::egui;

use super::desktop_surface_actions::DesktopOp;
use super::desktop_surface_grid_ui::{desktop_grid_projection::Projection, select};
use crate::app::share_apps_ui::surface_catalog_frame::surface_input;
use super::desktop_surface_menu_ui::{self as menu, Cx};
use crate::desktop::core::layout::{Cell, ItemId};

#[derive(Clone, Copy)]
enum Step {
    Left,
    Right,
    Up,
    Down,
}

/// The nearest item in the direction of `step` from `from`.
fn step_target(items: &[(ItemId, Cell)], from: Cell, step: Step) -> Option<&ItemId> {
    let delta = |to: Cell| {
        (
            i64::from(to.col) - i64::from(from.col),
            i64::from(to.row) - i64::from(from.row),
        )
    };
    items
        .iter()
        .filter(|(_, cell)| {
            let (dx, dy) = delta(*cell);
            match step {
                Step::Left => dx < 0,
                Step::Right => dx > 0,
                Step::Up => dy < 0 && dx == 0,
                Step::Down => dy > 0 && dx == 0,
            }
        })
        .min_by_key(|(_, cell)| {
            let (dx, dy) = delta(*cell);
            match step {
                Step::Left | Step::Right => (dy.abs(), dx.abs()),
                Step::Up | Step::Down => (dx.abs(), dy.abs()),
            }
        })
        .map(|(item, _)| item)
}

/// Process the remaining events in order. A command can itself open a
/// room, editor, catalog or popup; the rest of that frame is not replayed.
pub(super) fn keyboard(
    ctx: &egui::Context,
    events: Vec<egui::Event>,
    grid: &Projection,
    cx: &mut Cx<'_>,
) {
    use egui::{Event, Key};
    for event in events {
        if cx.state.rename.is_some()
            || cx.state.open_room.is_some()
            || ctx.wants_keyboard_input()
            || ctx.is_context_menu_open()
            || ctx.memory(|m| m.any_popup_open())
            || surface_input(ctx).owns_input
        {
            break;
        }
        let current = cx.state.focus.clone().or_else(|| {
            grid.pages[cx.state.page]
                .iter()
                .find(|(id, _)| cx.state.selected.contains(id))
                .map(|(id, _)| id.clone())
        });
        match event {
            Event::Copy => menu::clipboard_selected(ctx, false, cx),
            Event::Cut => menu::clipboard_selected(ctx, true, cx),
            Event::Paste(text) => menu::paste(Some(&text), cx),
            Event::Key { key, pressed: true, modifiers, repeat, .. } => match key {
                Key::A if modifiers.command || ctx.input(|i| i.modifiers.command) => {
                    cx.state.selected = grid.pages.iter().flatten()
                        .map(|(item, _)| item.clone()).collect();
                }
                Key::Escape => cx.state.selected.clear(),
                Key::F5 if !repeat => cx.state.refresh(cx.view),
                Key::Delete if !repeat => menu::recycle_selected(cx),
                Key::F2 | Key::Enter if !repeat => {
                    if let Some(item) = &current {
                        if key == Key::F2 {
                            menu::start_rename(item, cx);
                        } else {
                            menu::activate(item, cx);
                        }
                    }
                    ctx.request_repaint();
                    break;
                }
                _ => navigate(key, current.as_ref(), grid, cx),
            },
            _ => continue,
        }
        ctx.request_repaint();
    }
}

fn navigate(key: egui::Key, current: Option<&ItemId>, grid: &Projection, cx: &mut Cx<'_>) {
    use egui::Key;
    let page = cx.state.page;
    let items = &grid.pages[page];
    let backward = matches!(key, Key::ArrowLeft | Key::ArrowUp | Key::PageUp);
    let adjacent = || {
        if backward {
            grid.pages.get(page.checked_sub(1)?)?.last()
        } else {
            grid.pages.get(page + 1)?.first()
        }
        .map(|(item, _)| item)
    };
    let step = match key {
        Key::ArrowLeft => Some(Step::Left),
        Key::ArrowRight => Some(Step::Right),
        Key::ArrowUp => Some(Step::Up),
        Key::ArrowDown => Some(Step::Down),
        Key::PageUp | Key::PageDown => None,
        _ => return,
    };
    let from = items.iter().find(|(id, _)| Some(id) == current);
    let target = match (step, from) {
        (None, _) => adjacent(),
        (Some(step), Some((_, cell))) => step_target(items, *cell, step).or_else(adjacent),
        (Some(_), None) => items.first().map(|(id, _)| id),
    };
    if let Some(item) = target {
        select(cx.state, item, false);
        cx.state.page = grid.page_of(item).unwrap_or(page);
    }
}

/// Files dropped from programs go into the user's desktop folder; with
/// Shift they move.
pub fn dropped_files(ctx: &egui::Context, cx: &mut Cx<'_>) {
    let (sources, cut) = ctx.input(|input| {
        let sources: Vec<PathBuf> = input
            .raw
            .dropped_files
            .iter()
            .filter_map(|file| file.path.clone())
            .collect();
        (sources, input.modifiers.shift)
    });
    if sources.is_empty() {
        return;
    }
    match cx.view.folder(false).map(Path::to_path_buf) {
        Some(folder) => {
            // A file of the desktop folder dropped on its own surface (a
            // drag out that came back) stays where it is.
            let sources: Vec<PathBuf> = sources
                .into_iter()
                .filter(|source| source.parent() != Some(folder.as_path()))
                .collect();
            if !sources.is_empty() {
                cx.actions.run(DesktopOp::Transfer {
                    sources,
                    folder,
                    cut,
                });
            }
        }
        None => cx
            .state
            .notice("Kein Desktop-Ordner bekannt: Ablegen nicht möglich".to_string()),
    }
}
