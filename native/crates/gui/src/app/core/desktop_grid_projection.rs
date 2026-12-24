//! Monitor-local view of the shell's cells. This module owns no shell sender:
//! a different work area or page can never mutate the arrangement.
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use eframe::egui::{self, Pos2, Rect};

use super::{ItemId, CELL, MARGIN};
use crate::desktop::core::layout::{Cell, MonitorLayout};

const STRIP: f32 = 26.0;
const EDGE_DELAY: Duration = Duration::from_millis(450);

pub fn cell_rect(area: Rect, cell: Cell) -> Rect {
    let x = area.left() + MARGIN + cell.col as f32 * CELL.x;
    let y = area.top() + MARGIN + cell.row as f32 * CELL.y;
    Rect::from_min_size(Pos2::new(x, y), CELL)
}

pub fn rows_for(area: Rect) -> u32 {
    (((area.height() - 2.0 * MARGIN) / CELL.y).floor() as u32).max(1)
}

pub(in crate::app) struct Projection {
    pub monitor: String,
    pub body: Rect,
    pub pages: Vec<Vec<(ItemId, Cell)>>,
    cols: u32,
    rows: u32,
    fixed: bool,
}

impl Projection {
    pub fn new(monitor: &str, area: Rect, mut items: Vec<(ItemId, Cell)>) -> Self {
        let cols = (((area.width() - 2.0 * MARGIN) / CELL.x).floor() as u32).max(1);
        let mut body = area;
        let mut rows = rows_for(body);
        let overflow = items.iter().any(|(_, c)| c.col >= cols || c.row >= rows);
        if overflow {
            body.max.y = (body.max.y - STRIP).max(body.min.y);
            rows = rows_for(body);
        }
        items.sort_unstable_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
        let (first, rest): (Vec<_>, Vec<_>) = items
            .into_iter()
            .partition(|(_, c)| c.col < cols && c.row < rows);
        // No empty leading page, even if *every* saved column is off screen.
        let fixed = !first.is_empty() || rest.is_empty();
        let mut pages = Vec::new();
        if fixed {
            pages.push(first);
        }
        let capacity = (cols as usize).saturating_mul(rows as usize);
        for (index, (id, _)) in rest.into_iter().enumerate() {
            let slot = index % capacity;
            if slot == 0 {
                pages.push(Vec::new());
            }
            if let Some(page) = pages.last_mut() {
                page.push((
                    id,
                    Cell {
                        col: (slot / rows as usize) as u32,
                        row: (slot % rows as usize) as u32,
                    },
                ));
            }
        }
        if pages.len() == 1 {
            body = area;
            rows = rows_for(area);
        }
        Self {
            monitor: monitor.into(),
            body,
            pages,
            cols,
            rows,
            fixed,
        }
    }

    pub fn page_of(&self, id: &ItemId) -> Option<usize> {
        self.pages
            .iter()
            .position(|page| page.iter().any(|(item, _)| item == id))
    }

    pub fn placed(&self, page: usize) -> Vec<(ItemId, Rect)> {
        self.pages[page]
            .iter()
            .map(|(item, cell)| (item.clone(), cell_rect(self.body, *cell)))
            .collect()
    }

    /// Reverse a *visible* hit. Use the complete layout, including reserved
    /// cells of temporarily hidden devices. An occupied slot targets its real
    /// cell; a hole must never displace a hidden item in the shell.
    pub fn drop_cell(&self, page: usize, pos: Pos2, layout: &MonitorLayout) -> Option<Cell> {
        if self.monitor != layout.monitor || layout.rows == 0 || !self.body.contains(pos) {
            return None;
        }
        let local = pos - self.body.min - egui::Vec2::splat(MARGIN);
        if local.x < 0.0 || local.y < 0.0 {
            return None;
        }
        let slot = Cell {
            col: (local.x / CELL.x).floor() as u32,
            row: (local.y / CELL.y).floor() as u32,
        };
        if slot.col >= self.cols || slot.row >= self.rows {
            return None;
        }
        if let Some((id, _)) = self.pages.get(page)?.iter().find(|(_, cell)| *cell == slot) {
            return layout.cells.get(id).copied();
        }
        if page == 0 && self.fixed && slot.row < layout.rows {
            return layout.item_at(slot).is_none().then_some(slot);
        }
        // Give each remaining hole its own free logical cell beyond the
        // visible columns. Walk reservations, never the gap to a sparse ID.
        let cols = u64::from(self.cols);
        let rows = u64::from(layout.rows);
        let index = u64::try_from(page)
            .ok()?
            .checked_mul(cols)?
            .checked_add(u64::from(slot.col))?
            .checked_mul(u64::from(self.rows))?
            .checked_add(u64::from(slot.row))?;
        let mut target = cols.checked_mul(rows)?.checked_add(index)?;
        let taken: BTreeSet<_> = layout.cells.values().copied().collect();
        for cell in taken {
            if cell.col < self.cols || cell.row >= layout.rows {
                continue;
            }
            if u64::from(cell.col) * rows + u64::from(cell.row) > target {
                break;
            }
            target = target.checked_add(1)?;
        }
        Some(Cell {
            col: u32::try_from(target / rows).ok()?,
            row: u32::try_from(target % rows).ok()?,
        })
    }

    pub fn strip(&self, ui: &mut egui::Ui, page: &mut usize, enabled: bool) -> bool {
        if self.pages.len() <= 1 {
            return false;
        }
        let strip = Rect::from_min_size(
            self.body.left_bottom(),
            egui::vec2(self.body.width(), STRIP),
        );
        let before = *page;
        let total = self.pages.len();
        let mut bar = ui.new_child(egui::UiBuilder::new().max_rect(strip));
        bar.set_clip_rect(strip.intersect(ui.clip_rect()));
        bar.painter().rect_filled(strip, 0.0, bar.visuals().panel_fill);
        if !enabled {
            bar.disable();
        }
        bar.horizontal_centered(|ui| {
            let back = ui.add_enabled(*page > 0, egui::Button::new("Zurück"));
            if back.clicked() {
                back.surrender_focus();
                *page = (*page).saturating_sub(1);
            }
            ui.label(format!("Seite {} von {total}", *page + 1));
            let next = ui.add_enabled(*page + 1 < total, egui::Button::new("Weiter"));
            if next.clicked() {
                next.surrender_focus();
                *page = (*page + 1).min(total - 1);
            }
        });
        *page != before
    }
}

#[derive(Default)]
pub(super) struct EdgeHover {
    since: Option<(bool, Instant)>,
}

impl EdgeHover {
    /// Returns the next page and the remaining wait. Crossing the edge,
    /// reversing or turning a page starts an entirely new dwell interval.
    pub fn update(
        &mut self,
        now: Instant,
        pointer: Option<Pos2>,
        body: Rect,
        page: usize,
        total: usize,
    ) -> (usize, Option<Duration>) {
        let next = pointer.filter(|p| body.contains(*p)).and_then(|pos| {
            if pos.x <= body.left() + MARGIN && page > 0 {
                Some(false)
            } else if pos.x >= body.right() - MARGIN && page + 1 < total {
                Some(true)
            } else {
                None
            }
        });
        let Some(next) = next else {
            self.since = None;
            return (page, None);
        };
        let start = self.since.filter(|(dir, _)| *dir == next).map_or(now, |(_, t)| t);
        let wait = EDGE_DELAY.saturating_sub(now.saturating_duration_since(start));
        if wait.is_zero() {
            self.since = Some((next, now));
            return (if next { page + 1 } else { page - 1 }, Some(EDGE_DELAY));
        }
        self.since = Some((next, start));
        (page, Some(wait))
    }
}
