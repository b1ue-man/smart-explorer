//! Native window hints in egui points. Only the OS adapters supply physical work rectangles.
//! A per-output desktop is placed by its host and never passes through this policy.
use super::viewport_metrics;
use eframe::egui::{self, vec2, Id, Rect, Vec2, ViewportCommand};
use std::sync::{Arc, OnceLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum PropertiesSupport {
    NativeProperties,
    InlineProperties,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in crate::app) enum WindowProfile {
    Explorer,
    AccessConsent,
    ScreenAndGrid,
    LaunchError,
    RendererChoice,
    FamilyViewer,
    DesktopSurfaceWindow,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) struct WindowProfileSpec {
    pub(in crate::app) desired: egui::Vec2,
    pub(in crate::app) min_hint: egui::Vec2,
}

pub(in crate::app) fn profile_spec(profile: WindowProfile) -> WindowProfileSpec {
    use WindowProfile::*;
    let (desired, min_hint) = match profile {
        Explorer => (vec2(1400.0, 900.0), vec2(460.0, 320.0)),
        AccessConsent => (vec2(520.0, 400.0), vec2(420.0, 320.0)),
        ScreenAndGrid => (vec2(1280.0, 800.0), vec2(460.0, 300.0)),
        LaunchError => (vec2(480.0, 160.0), vec2(300.0, 140.0)),
        RendererChoice => (vec2(560.0, 200.0), vec2(320.0, 160.0)),
        FamilyViewer => (vec2(960.0, 640.0), vec2(320.0, 200.0)),
        DesktopSurfaceWindow => (vec2(1024.0, 768.0), vec2(320.0, 240.0)),
    };
    WindowProfileSpec { desired, min_hint }
}

pub(in crate::app) fn initial_viewport_builder(
    builder: egui::ViewportBuilder,
    profile: WindowProfile,
) -> egui::ViewportBuilder {
    // At creation neither the chosen output nor its decoration sizes are reliable.
    // Keep eframe's one-time safety clamp, never a MaxInnerSize for the first output.
    let spec = profile_spec(profile);
    builder
        .with_inner_size(spec.desired)
        .with_min_inner_size(spec.min_hint)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) struct WorkArea {
    pub(in crate::app) monitor: usize,
    pub(in crate::app) rect: Rect,
}

#[derive(Clone, Copy, Default)]
pub(in crate::app) struct NativeMetrics {
    pub(in crate::app) work: Option<WorkArea>,
    pub(in crate::app) lost: bool,
    pub(in crate::app) arranged: bool,
    pub(in crate::app) dpi: Option<u32>,
}

/// Position and non-client size come from the same winit snapshot as the viewer.
/// Wayland can report the true client size without revealing either global corner.
#[derive(Clone, Copy, Debug, Default)]
struct Geometry {
    client: Vec2,
    outer_px: Option<Rect>,
    frame_px: Vec2,
    monitor_px: Option<Vec2>,
}

impl Geometry {
    fn read(ctx: &egui::Context, ppp: f32) -> Self {
        ctx.input(|i| {
            let v = i.viewport();
            let outer_px = v.outer_rect.filter(valid_rect).map(|r| {
                Rect::from_min_max((r.min * ppp).round(), (r.max * ppp).round())
            });
            let frame_px = match (outer_px, v.inner_rect.filter(valid_rect)) {
                (Some(outer), Some(inner)) => {
                    (outer.size() - (inner.size() * ppp).round()).max(Vec2::ZERO)
                }
                _ => Vec2::ZERO,
            };
            Self {
                client: i.screen_rect().size(),
                outer_px,
                frame_px,
                monitor_px: v.monitor_size.map(|size| (size * ppp).round()),
            }
        })
    }
}

fn valid_rect(rect: &Rect) -> bool {
    rect.is_finite() && rect.is_positive()
}

fn budget_pt(work: Rect, frame_px: Vec2, ppp: f32) -> Vec2 {
    ((work.size() - frame_px) / ppp).floor().max(Vec2::splat(1.0))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Normal,
    Assigned,
    Maximized,
    Fullscreen,
    Minimized,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Key {
    profile: WindowProfile,
    native: f32,
    zoom: f32,
    dpi: Option<u32>,
    work: Option<WorkArea>,
    monitor_px: Option<Vec2>,
    frame_px: Vec2,
    mode: Mode,
    minimum: Vec2,
}

impl Key {
    fn ppp(self) -> f32 {
        self.native * self.zoom
    }

    fn budget(self) -> Vec2 {
        self.work.map_or(Vec2::INFINITY, |area| {
            budget_pt(area.rect, self.frame_px, self.ppp())
        })
    }

    fn with_limits(mut self, client: Vec2) -> Self {
        self.minimum = profile_spec(self.profile).min_hint.min(self.budget());
        // A WM can give us less than the published hint. Without a trusted work
        // area (notably Wayland), accept that allocation, not a fictional desktop.
        // Ordinary free resizes above the hint never participate in the key.
        let assigned = client.floor().max(Vec2::splat(1.0));
        if self.mode == Mode::Normal
            && self.work.is_none()
            && assigned.min(self.minimum) != self.minimum
        {
            self.mode = Mode::Assigned;
        }
        if matches!(self.mode, Mode::Assigned | Mode::Maximized | Mode::Fullscreen) {
            self.minimum = self.minimum.min(assigned);
        }
        self
    }
}

#[derive(Clone, Copy, Default)]
struct Policy {
    last: Option<Key>,
    lost: bool,
    start: Option<FreeStart>,
}

#[derive(Clone, Copy)]
struct FreeStart {
    requested: Vec2,
    first: Option<(f64, Option<egui::Pos2>)>,
}

fn state_id(viewport: egui::ViewportId) -> Id {
    Id::new(("native_window_policy", viewport))
}

fn free_start_size(builder: &egui::ViewportBuilder) -> Option<Vec2> {
    // A saved window also restores fullscreen=false. A position, explicit
    // mode or unknown initial size never opts into maximize.
    if builder.position.is_some() || builder.fullscreen.is_some() || builder.maximized.is_some() {
        return None;
    }
    builder.inner_size
}

impl super::App {
    /// eframe's hook runs *after* loading any saved window and choosing a safe
    /// initial size. Apply the Wayland name there, not to the storage identifier.
    pub(crate) fn explorer_window() -> (
        eframe::NativeOptions,
        impl FnOnce(&eframe::CreationContext<'_>),
    ) {
        let start = Arc::new(OnceLock::new());
        let record = Arc::clone(&start);
        let app_id = viewport_metrics::main_window_id();
        let options = eframe::NativeOptions {
            viewport: initial_viewport_builder(
                egui::ViewportBuilder::default()
                    .with_icon(crate::window_icon())
                    .with_title("Smart Explorer"),
                WindowProfile::Explorer,
            ),
            window_builder: Some(Box::new(move |mut builder| {
                if let Some(size) = free_start_size(&builder) {
                    record.get_or_init(|| size);
                }
                if let Some(name) = app_id.filter(|_| builder.app_id.is_none()) {
                    builder = builder.with_app_id(name);
                }
                builder
            })),
            ..Default::default()
        };
        (options, move |cc: &eframe::CreationContext<'_>| {
            viewport_metrics::bind(cc);
            if let Some(&requested) = start.get() {
                let state = Policy {
                    start: Some(FreeStart {
                        requested,
                        first: None,
                    }),
                    ..Default::default()
                };
                cc.egui_ctx
                    .data_mut(|d| d.insert_temp(state_id(egui::ViewportId::ROOT), state));
            }
        })
    }
}

#[derive(Clone, Copy)]
struct Sample {
    key: Key,
    geometry: Geometry,
    lost: bool,
    intervention: bool,
    time: f64,
}

impl Sample {
    fn read(ctx: &egui::Context, profile: WindowProfile) -> Option<Self> {
        let native = ctx.native_pixels_per_point()?;
        let zoom = ctx.zoom_factor();
        let ppp = ctx.pixels_per_point();
        if [native, zoom, ppp].iter().any(|s| !s.is_finite() || *s <= 0.0)
            || (ppp - native * zoom).abs() > 0.0001
        {
            return None;
        }
        let geometry = Geometry::read(ctx, ppp);
        if !geometry.client.is_finite() || geometry.client.min_elem() <= 0.0 {
            return None;
        }
        let facts = viewport_metrics::sample(ctx, geometry.outer_px);
        let (mode, intervention, time) = ctx.input(|i| {
            let v = i.viewport();
            let mode = if v.minimized == Some(true) {
                Mode::Minimized
            } else if v.fullscreen == Some(true) {
                Mode::Fullscreen
            } else if v.maximized == Some(true) {
                Mode::Maximized
            } else if facts.arranged {
                Mode::Assigned
            } else {
                Mode::Normal
            };
            let intervention = v.close_requested()
                || i.pointer.any_down()
                || i.events.iter().any(|e| {
                    matches!(
                        e,
                        egui::Event::PointerButton { .. }
                            | egui::Event::Key { .. }
                            | egui::Event::Touch { .. }
                            | egui::Event::MouseWheel { .. }
                            | egui::Event::Zoom(_)
                    )
                });
            (mode, intervention, i.time)
        });
        let key = Key {
            profile,
            native,
            zoom,
            dpi: facts.dpi,
            work: facts.work,
            monitor_px: geometry.monitor_px,
            frame_px: geometry.frame_px,
            mode,
            minimum: Vec2::ZERO,
        }
        .with_limits(geometry.client);
        Some(Self {
            key,
            geometry,
            lost: facts.lost,
            intervention,
            time,
        })
    }
}

#[derive(Default)]
struct Commands {
    minimum: Option<Vec2>,
    restore_size: Option<Vec2>,
    restore_position: Option<egui::Pos2>,
    maximize: bool,
}

impl Commands {
    /// This is a one-shot normal restore, not a persistent maximum. Resize
    /// only when necessary; keep an existing smaller normal size intact.
    fn restore(&mut self, sample: Sample) {
        let key = sample.key;
        let (Some(area), Some(outer)) = (key.work, sample.geometry.outer_px) else {
            return;
        };
        let budget = key.budget();
        let client = sample.geometry.client;
        let inner = client.min(budget).max(key.minimum);
        let total = (inner * key.ppp()).round() + key.frame_px;
        let min = area.rect.min;
        let max = (area.rect.max - total).max(min);
        let origin = outer.min.clamp(min, max);
        if (inner - client).abs().max_elem() * key.ppp() >= 0.5 {
            self.restore_size = Some(inner);
        }
        if outer.min != origin {
            self.restore_position = Some(origin / key.ppp());
        }
    }

    fn send(self, ctx: &egui::Context) {
        if let Some(size) = self.minimum {
            ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(size));
        }
        if let Some(size) = self.restore_size {
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
        }
        if let Some(position) = self.restore_position {
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(position));
        }
        if self.maximize {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(true));
        }
    }
}

impl Policy {
    fn update(&mut self, sample: Sample) -> Commands {
        let key = sample.key;
        let mut commands = Commands::default();
        if self.last != Some(key) {
            // Even equal point hints must be reissued at a different scale:
            // egui-winit stores the minimum as a *physical* winit Size.
            commands.minimum = Some(key.minimum);
        }
        let normal_restore = self.last.is_none_or(|old| {
            matches!(old.mode, Mode::Minimized | Mode::Maximized | Mode::Fullscreen)
        });
        if key.mode == Mode::Normal
            && !sample.intervention
            && (normal_restore || (sample.lost && !self.lost))
        {
            commands.restore(sample);
        }
        self.check_start(sample, &mut commands);
        self.last = Some(key);
        self.lost = sample.lost
            && key.mode == Mode::Normal
            && key.work.is_some()
            && (self.lost || !sample.intervention);
        commands
    }

    /// Keep the first paint unmaximized. Consume the opportunity on a changed
    /// allocation, a move, user input, an explicit WM state or a lost monitor.
    fn check_start(&mut self, sample: Sample, commands: &mut Commands) {
        let Some(mut start) = self.start.take() else {
            return;
        };
        let key = sample.key;
        let origin = sample.geometry.outer_px.map(|outer| outer.min);
        let delta_px = (sample.geometry.client - start.requested).abs() * key.ppp();
        if key.profile != WindowProfile::Explorer
            || key.mode != Mode::Normal
            || sample.intervention
            || sample.lost
            || delta_px.max_elem() > 1.0
        {
            return;
        }
        match start.first {
            None => {
                let position = commands.restore_position.map(|p| (p * key.ppp()).round());
                start.requested = commands.restore_size.unwrap_or(start.requested);
                start.first = Some((sample.time, position.or(origin)));
                self.start = Some(start);
            }
            Some((time, _)) if time == sample.time => self.start = Some(start),
            Some((_, position)) => {
                commands.maximize = origin == position && self.last == Some(key);
            }
        }
    }
}

pub(in crate::app) fn apply_viewport_policy(ctx: &egui::Context, profile: WindowProfile) {
    let id = state_id(ctx.viewport_id());
    let Some(sample) = Sample::read(ctx, profile) else {
        // Never defer a startup maximize until some unrelated future frame.
        ctx.data_mut(|d| {
            if let Some(mut policy) = d.get_temp::<Policy>(id) {
                policy.start = None;
                d.insert_temp(id, policy);
            }
        });
        return;
    };
    let commands = ctx.data_mut(|data| {
        let mut policy = data.get_temp::<Policy>(id).unwrap_or_default();
        let commands = policy.update(sample);
        data.insert_temp(id, policy);
        commands
    });
    commands.send(ctx);
}

#[cfg(test)]
#[path = "g_desk_6_tests.rs"]
mod g_desk_6_tests;
