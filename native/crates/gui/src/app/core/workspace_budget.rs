//! Per-viewport projection. No preference, tab model or running job lives here.
use eframe::egui::{self, Rect};
use crate::app::frame_keyboard::input_owner;

const GAP: f32 = 9.0;
const SIDE_BY_SIDE: f32 = 300.0 * 2.0 + GAP;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(in crate::app) enum Section {
    #[default]
    Files,
    Places,
    Summary,
    Results,
    Properties,
}

pub(in crate::app) fn key(ctx: &egui::Context) -> egui::Id {
    egui::Id::new(("explorer.workspace", ctx.input(|i| i.raw.viewport_id)))
}

pub(in crate::app) fn current(ctx: &egui::Context) -> Section {
    let id = key(ctx);
    ctx.data(|d| d.get_temp::<Section>(id)).unwrap_or_default()
}

pub(in crate::app) fn temporary(ctx: &egui::Context) -> bool {
    current(ctx) != Section::Files
}

pub(in crate::app) fn files(ctx: &egui::Context) {
    let id = key(ctx);
    ctx.data_mut(|d| d.remove::<Section>(id));
    input_owner::restore_focus(ctx, "section");
    ctx.request_repaint();
}

pub(super) fn choose(response: &egui::Response, section: Section) {
    let ctx = &response.ctx;
    if section == Section::Files || current(ctx) == section {
        files(ctx);
    } else {
        input_owner::remember_focus(response, "section");
        let id = key(ctx);
        ctx.data_mut(|d| d.insert_temp(id, section));
        ctx.request_repaint();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Sides {
    pub places: bool,
    pub summary: bool,
}

impl Sides {
    pub(super) fn for_client(ctx: &egui::Context, split: bool, summary: bool) -> Self {
        let width = |key: &str, default: f32| {
            egui::containers::panel::PanelState::load(ctx, egui::Id::new(key))
                .map_or(default, |p| p.size().x)
        };
        let net = ctx.available_rect().width() - margins(ctx).x;
        Self::plan(net, split, width("sidebar", 190.0), summary.then(|| width("summary", 280.0)))
    }

    pub(super) fn plan(net: f32, split: bool, places: f32, summary: Option<f32>) -> Self {
        let remaining = net - places.clamp(150.0, 300.0);
        let target = if split { SIDE_BY_SIDE } else { 320.0 };
        Self {
            places: remaining >= target,
            summary: summary.is_some_and(|w| remaining - w.clamp(220.0, 360.0) >= target),
        }
    }
}

pub(super) fn margins(ctx: &egui::Context) -> egui::Vec2 {
    let f = egui::Frame::central_panel(&ctx.style());
    f.inner_margin.sum() + f.outer_margin.sum()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum Layout {
    Single,
    Columns,
    Stacked,
    Switch,
}

#[derive(Clone, Copy)]
pub(in crate::app) struct Plan {
    pub layout: Layout,
    pub reserve: f32,
}

impl Plan {
    pub(in crate::app) fn measure(ctx: &egui::Context, size: egui::Vec2, split: bool, row: f32) -> Self {
        let style = ctx.style();
        let spacing = &style.spacing;
        let bar = spacing.scroll.bar_width + spacing.scroll.bar_inner_margin + spacing.scroll.bar_outer_margin;
        let table = 24.0 + 4.0 * row + bar + 2.0 * spacing.item_spacing.y;
        let head = 2.0 * spacing.interact_size.y + 4.0 * spacing.item_spacing.y + 6.0;
        Self::plan(size, split, ctx.screen_rect().width(), table, head)
    }

    pub(super) fn plan(size: egui::Vec2, split: bool, client: f32, table: f32, head: f32) -> Self {
        let together = 2.0 * (head + table) + GAP;
        let (layout, reserve) = if !split {
            (Layout::Single, table)
        } else if client >= 600.0 && size.x >= SIDE_BY_SIDE {
            (Layout::Columns, head + table)
        } else if size.y >= together {
            (Layout::Stacked, together)
        } else {
            (Layout::Switch, head + table)
        };
        Self { layout, reserve }
    }

    pub(in crate::app) fn panes(&self, full: Rect, active: usize) -> [Rect; 2] {
        let mut a = full;
        let mut b = full;
        match self.layout {
            Layout::Columns => {
                a.max.x = full.center().x - GAP * 0.5;
                b.min.x = full.center().x + GAP * 0.5;
            }
            Layout::Stacked => {
                a.max.y = full.center().y - GAP * 0.5;
                b.min.y = full.center().y + GAP * 0.5;
            }
            _ if active == 0 => b = Rect::NOTHING,
            _ => a = Rect::NOTHING,
        }
        [a.intersect(full), b.intersect(full)]
    }
}
