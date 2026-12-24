//! One geometry snapshot per pass. The host, never a size comparison,
//! specifies the unit of its monitor, work area and virtual desktop.
use eframe::egui::{self, Pos2, Rect, Vec2};

use super::{monitor_rect, virtual_desktop, SurfaceHost};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SurfaceSpace {
    PhysicalPx,
    LogicalOutput,
}

#[derive(Clone, Copy)]
pub(in crate::app) struct Output {
    pub space: SurfaceSpace,
    pub monitor: Option<[i32; 4]>,
    pub work: Option<[i32; 4]>,
    pub desktop: Option<[i32; 4]>,
}

pub(in crate::app) struct Metrics {
    pub screen: Rect,
    pub ppp: f32,
    output: Output,
    factor: Option<f32>,
    // egui-winit reports the actual client origin in points. Logical hosts
    // use the compositor's output origin, not a physical window position.
    client: Option<[i32; 2]>,
}

fn valid(scale: f32) -> bool {
    scale.is_finite() && scale > 0.0
}

fn valid_rect(rect: &[i32; 4]) -> bool {
    rect[0] < rect[2] && rect[1] < rect[3]
}

fn difference(a: i32, b: i32) -> f32 {
    (i64::from(a) - i64::from(b)) as f32
}

impl Metrics {
    pub fn read(ctx: &egui::Context, screen: Rect, host: &dyn SurfaceHost) -> Self {
        let zoom = ctx.zoom_factor();
        let native = ctx
            .native_pixels_per_point()
            .unwrap_or_else(|| ctx.pixels_per_point() / zoom);
        let output = Output {
            space: host.surface_space(),
            monitor: monitor_rect(host),
            work: host.work_area(),
            desktop: virtual_desktop(host),
        };
        let client = ctx.input(|i| i.viewport().inner_rect.map(|r| r.min));
        Self::new(output, screen, client, native, zoom)
    }

    pub fn new(output: Output, screen: Rect, client: Option<Pos2>, native: f32, zoom: f32) -> Self {
        let ppp = native * zoom;
        let good = valid(native) && valid(zoom) && valid(ppp);
        let factor = good.then_some(match output.space {
            SurfaceSpace::PhysicalPx => ppp,
            SurfaceSpace::LogicalOutput => zoom,
        });
        let client = client
            .filter(|pos| good && output.space == SurfaceSpace::PhysicalPx && pos.is_finite())
            .map(|pos| [(pos.x * ppp).round() as i32, (pos.y * ppp).round() as i32]);
        Self {
            screen,
            ppp: if good { ppp } else { 1.0 },
            output,
            factor,
            client,
        }
    }

    fn relative(&self, rect: [i32; 4], origin: [i32; 2]) -> Option<Rect> {
        let factor = self.factor?;
        let offset = Vec2::new(difference(rect[0], origin[0]), difference(rect[1], origin[1]));
        let size = Vec2::new(difference(rect[2], rect[0]), difference(rect[3], rect[1]));
        let result = Rect::from_min_size(self.screen.min + offset / factor, size / factor);
        (result.is_finite() && result.is_positive()).then_some(result)
    }

    pub fn work_area(&self) -> Rect {
        let Some(monitor) = self.output.monitor.filter(valid_rect) else {
            return self.screen;
        };
        let Some(work) = self.output.work.filter(valid_rect) else {
            return self.screen;
        };
        // If a WM assigned the work area itself, the offset is already zero.
        let origin = self.client.unwrap_or([monitor[0], monitor[1]]);
        self.relative(work, origin)
            .map(|rect| rect.intersect(self.screen))
            .filter(Rect::is_positive)
            .unwrap_or(self.screen)
    }

    pub fn span_area(&self) -> Rect {
        let Some(monitor) = self.output.monitor.filter(valid_rect) else {
            return self.screen;
        };
        self.output.desktop.filter(valid_rect)
            .and_then(|rect| self.relative(rect, [monitor[0], monitor[1]]))
            .unwrap_or(self.screen)
    }

    pub fn global_point(&self, host: &dyn SurfaceHost, pointer: Pos2) -> Option<[i32; 2]> {
        let monitor = self.output.monitor.filter(valid_rect)?;
        let delta = (pointer - self.screen.min) * self.factor?;
        if !delta.is_finite() {
            return None;
        }
        if let Some(point) = host.global_point([delta.x, delta.y]) {
            return Some(point);
        }
        let origin = self.client.unwrap_or([monitor[0], monitor[1]]);
        Some([
            origin[0].saturating_add(delta.x.round() as i32),
            origin[1].saturating_add(delta.y.round() as i32),
        ])
    }
}
