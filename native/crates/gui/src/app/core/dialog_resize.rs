//! Retain the unconstrained wish across client/DPI changes. Only egui's
//! own edge interaction can turn a rendered size into a user preference.
use eframe::egui::{self, Id, Vec2};

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Bounds {
    pub(super) limit: Vec2,
    pub(super) minimum: Vec2,
    pub(super) client: egui::Rect,
    pub(super) ppp: f32,
    pub(super) viewport: egui::ViewportId,
}

impl Bounds {
    pub(super) fn project(self, wish: Vec2) -> Vec2 {
        wish.max(self.minimum).min(self.limit)
    }
}

#[derive(Clone, Copy)]
struct Gesture {
    edge: Id,
    start: Vec2,
    origin: egui::Pos2,
    axes: [bool; 2],
}

#[derive(Clone, Copy)]
pub(super) struct State {
    pub(super) wish: Vec2,
    pub(super) observed: Option<Vec2>,
    bounds: Bounds,
    gesture: Option<Gesture>,
    restore: bool,
}

impl State {
    pub(super) fn new(wish: Vec2, bounds: Bounds) -> Self {
        Self { wish, bounds, observed: None, gesture: None, restore: false }
    }

    /// One projected pass also replaces egui Resize's *session* size. A
    /// default_size alone would only have an effect on the very first frame.
    pub(super) fn project(&mut self, bounds: Bounds, corrected: bool) -> Option<Vec2> {
        if self.bounds != bounds || corrected || self.restore {
            self.bounds = bounds;
            self.gesture = None;
            self.restore = false;
            Some(bounds.project(self.wish))
        } else {
            None
        }
    }

    pub(super) fn observe(
        &mut self,
        ctx: &egui::Context,
        layer: egui::LayerId,
        size: Vec2,
        enabled: bool,
    ) -> Option<Vec2> {
        let (origin, pos, released, down, focused) = ctx.input(|i| {
            (i.pointer.press_origin(), i.pointer.interact_pos(),
             i.pointer.primary_released(), i.pointer.primary_down(), i.focused)
        });
        let dragged = ctx.dragged_id();
        let stopped = ctx.drag_stopped_id();
        let active = dragged.or(stopped).filter(|id| edge_axes(layer, *id).is_some());
        if !enabled || !focused {
            self.gesture = None;
        } else if let (Some(edge), Some(origin)) = (ctx.drag_started_id(), origin) {
            if dragged == Some(edge) && down {
                self.begin(layer, edge, origin);
            }
        }
        let result = if let (Some(edge), Some(pos), true) = (stopped, pos, released) {
            self.finish(edge, pos, size)
        } else {
            if !down || self.gesture.is_some_and(|g| dragged != Some(g.edge)) {
                self.gesture = None;
            }
            None
        };
        // A drag invalidated mid-flight can still move egui's internal
        // geometry until release. Restore the projection, never commit it.
        self.restore = active.is_some() && self.gesture.is_none() && result.is_none();
        self.observed = Some(size);
        result
    }

    pub(super) fn begin(&mut self, layer: egui::LayerId, edge: Id, origin: egui::Pos2) {
        if let (Some(start), Some(axes)) = (self.observed, edge_axes(layer, edge)) {
            self.gesture = Some(Gesture { edge, start, origin, axes });
        }
    }

    pub(super) fn finish(&mut self, edge: Id, pos: egui::Pos2, size: Vec2) -> Option<Vec2> {
        let gesture = self.gesture.take().filter(|g| g.edge == edge)?;
        let movement = pos - gesture.origin;
        let mut changed = false;
        for axis in 0..2 {
            if gesture.axes[axis]
                && movement[axis].abs() >= 0.5
                && (gesture.start[axis] - size[axis]).abs() >= 0.5
            {
                // A vertical drag on a narrowed client must not lose the
                // previously requested width (and vice versa).
                self.wish[axis] = size[axis];
                changed = true;
            }
        }
        changed.then_some(self.wish)
    }
}

// egui 0.29.1 containers/window.rs::resize_interaction. Comparing the
// actual interaction ID also rejects occluded and disabled sides, title
// moves, scrollbar drags, and edges belonging to a different layer.
fn edge_axes(layer: egui::LayerId, id: Id) -> Option<[bool; 2]> {
    let edge = Id::new(layer).with("edge_drag");
    [
        ("left", [true, false]), ("right", [true, false]),
        ("top", [false, true]), ("bottom", [false, true]),
        ("left_top", [true, true]), ("right_top", [true, true]),
        ("left_bottom", [true, true]), ("right_bottom", [true, true]),
    ]
    .into_iter()
    .find_map(|(name, axes)| (edge.with(name) == id).then_some(axes))
}
