//! A family is its own native window; the existing renderer owns frame proof.
use super::screen_prefs::ViewerPrefs;
use super::screen_session::{Backend, ViewerSession};
use super::screen_target::ScreenTarget;
use super::screen_view_widget::{ViewParams, ViewWidget};
use crate::app::viewport_policy::{self, WindowProfile};
use crate::remote_window::{FamilySnapshot, WindowOperation};
use crate::screen::core::pixel_convert::FrameSize;
use crate::screen::core::session_state::SessionState;
use eframe::egui::{self, ViewportCommand};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[path = "family_viewer_ui.rs"]
mod ui;

pub fn run(target: ScreenTarget) -> i32 {
    let prefs = ViewerPrefs::load();
    let fullscreen = target.fullscreen;
    let viewport = || {
        viewport_policy::initial_viewport_builder(
            egui::ViewportBuilder::default()
                .with_title("Fernfenster")
                .with_app_id("app.smartexplorer.family")
                .with_fullscreen(fullscreen)
                .with_icon(crate::window_icon()),
            WindowProfile::FamilyViewer,
        )
    };
    let first = target.clone();
    let first_prefs = prefs.clone();
    let result = super::screen_render_app::run_native(
        "app.smartexplorer.family",
        eframe::NativeOptions {
            renderer: eframe::Renderer::Wgpu,
            wgpu_options: super::screen_viewer_app::wgpu_configuration(prefs.low_latency),
            viewport: viewport(),
            ..Default::default()
        },
        Box::new(move |cc| Ok(Box::new(FamilyViewerApp::new(cc, first, first_prefs)))),
    );
    let error = match result {
        Ok(()) => return 0,
        Err(error) => error.to_string(),
    };
    // A chosen „wgpu“ is not replaced by glow in silence, as in the full
    // viewer (Gemini 8/14, `screen_launch.rs`).
    if !super::screen_launch::glow_allowed(super::screen_prefs::display_choice()) {
        let message = super::screen_launch::wgpu_refused_text(&error);
        let automatic = "Mit „Anzeige: Automatisch“ öffnen";
        if !super::screen_launch::error_window_with_choice(&message, automatic) {
            return 1;
        }
        let automatic = super::screen_prefs::DisplayChoice::Automatic;
        let _ = super::screen_prefs::set_output_choice(None, Some(automatic));
    }
    let result = super::screen_render_app::run_native(
        "app.smartexplorer.family",
        eframe::NativeOptions {
            renderer: eframe::Renderer::Glow,
            // „Niedrigste Latenz“ under glow: no VSync asked of the driver.
            vsync: !prefs.low_latency,
            viewport: viewport(),
            ..Default::default()
        },
        Box::new(move |cc| Ok(Box::new(FamilyViewerApp::new(cc, target, prefs)))),
    );
    if let Err(error) = result {
        eprintln!("Fernfenster: {error}");
        1
    } else {
        0
    }
}

struct FamilyViewerApp {
    target: ScreenTarget,
    backend: Backend,
    session: Option<ViewerSession>,
    widget: ViewWidget,
    devices: super::screen_devices::Devices,
    prefs: ViewerPrefs,
    device: String,
    error: Option<String>,
    menu: bool,
    diagnostics: bool,
    control: bool,
    disconnect: bool,
    title: String,
    icon: Option<Arc<egui::IconData>>,
    last_display: Option<FrameSize>,
    resize_at: Option<Instant>,
    resize_sent: Option<FrameSize>,
    remote_resize: bool,
    initial_until: Instant,
    local_block: bool,
    fullscreen: bool,
}
impl FamilyViewerApp {
    fn new(cc: &eframe::CreationContext<'_>, target: ScreenTarget, prefs: ViewerPrefs) -> Self {
        crate::app::viewport_metrics::bind(cc);
        let fullscreen = target.fullscreen;
        let ctx = &cc.egui_ctx;
        ctx.data_mut(|d| {
            d.insert_temp(
                egui::Id::new("screen_renderer_wgpu"),
                cc.wgpu_render_state.is_some(),
            )
        });
        let gpu = super::screen_render_owner::get(ctx).is_some_and(|owner| owner.yuv());
        // The symbols of its lines (Gemini 3/8) and the window's renderer
        // and latency for „Anzeige“ (Gemini 8/14, as the full viewer).
        let glow = cc.wgpu_render_state.is_none();
        super::screen_present::set_window(ctx, glow, prefs.low_latency);
        let device = target
            .device_id
            .clone()
            .unwrap_or_else(|| target.relation_id.clone());
        Self {
            control: target.control,
            target,
            backend: Backend::production(ctx),
            session: None,
            devices: super::screen_devices::Devices::start(ctx),
            widget: ViewWidget::new(gpu),
            prefs,
            device,
            error: None,
            menu: false,
            diagnostics: false,
            disconnect: false,
            title: String::new(),
            icon: None,
            last_display: None,
            resize_at: None,
            resize_sent: None,
            remote_resize: true,
            initial_until: Instant::now() + Duration::from_secs(6),
            local_block: false,
            fullscreen,
        }
    }
    fn open(&mut self, ctx: &egui::Context) {
        if self.session.is_some() || self.error.is_some() {
            return;
        }
        {
            let state = self.devices.lock();
            let Some(profiles) = &state.profiles else {
                return;
            };
            if let Err(error) = self.target.check_profiles(profiles) {
                self.error = Some(error);
                return;
            }
            if let Some(name) = self.target.device_name(profiles) {
                self.device = name;
            }
        }
        let extent = ctx.screen_rect().size() * ctx.pixels_per_point();
        let display = FrameSize::new(extent.x.max(1.0) as u32, extent.y.max(1.0) as u32);
        let request = super::screen_pool::full_request(
            &self.backend.offers,
            self.target.source.clone(),
            display,
            self.control,
        );
        self.session = Some(ViewerSession::open(
            &self.backend,
            self.target.clone(),
            request,
            self.control,
            // Planes only where the window draws them (Gemini 3/23: under
            // glow the first key frame came as planes and was dropped).
            super::screen_render_owner::get(ctx).is_some_and(|owner| owner.yuv()),
            0,
        ));
    }
    fn snapshot(&self) -> Option<FamilySnapshot> {
        self.session
            .as_ref()?
            .info()
            .family
            .as_ref()?
            .snapshot
            .clone()
    }
    fn stop(&mut self, ctx: &egui::Context) {
        self.disconnect = true;
        if let Some(session) = &self.session {
            self.widget.release_input(session);
            session.close();
        }
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }
    fn close_program(&self) {
        if let (Some(session), Some(snapshot)) = (&self.session, self.snapshot()) {
            // Keep the source/session alive: WM_CLOSE may create a save dialog.
            super::family_viewer_session::operate(session, snapshot.root, WindowOperation::Close);
        }
    }
}
impl eframe::App for FamilyViewerApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        viewport_policy::apply_viewport_policy(ctx, WindowProfile::FamilyViewer);
        let visibility = super::screen_visibility_os::sample(frame, ctx);
        if visibility.exit_chord && self.fullscreen {
            self.fullscreen = false;
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
            ctx.input_mut(|i| i.events.clear());
        }
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("screen_window_visibility"), visibility));
        if crate::app::update_stop_ui::close_requested(ctx) {
            self.stop(ctx);
            return;
        }
        self.open(ctx);
        self.metadata(ctx);
        if ctx.input(|i| i.viewport().close_requested()) && !self.disconnect {
            if self.control && self.can_control() {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.close_program();
                self.menu = true;
            } else {
                self.stop(ctx);
                return;
            }
        }
        let chord =
            egui::KeyboardShortcut::new(egui::Modifiers::CTRL | egui::Modifiers::ALT, egui::Key::M);
        if ctx.input_mut(|i| i.consume_shortcut(&chord)) {
            self.menu = !self.menu;
            if let Some(session) = &self.session {
                self.widget.release_input(session);
                super::family_viewer_session::disarm(session);
            }
        }
        self.menu(ctx);
        egui::CentralPanel::default()
            .frame(egui::Frame::none())
            .show(ctx, |ui| {
                if let Some(error) = &self.error {
                    ui.label(error);
                    return;
                }
                if self.session.is_none() {
                    let devices = self.devices.lock();
                    ui.spinner();
                    ui.label(
                        devices
                            .error
                            .as_deref()
                            .unwrap_or("Gespeicherte Geräteidentität wird geladen …"),
                    );
                    return;
                }
                if let Some(session) = &self.session {
                    let info = session.info().clone();
                    // A codec reason or a stage's notice in German (fix 2026-11-19).
                    let reason = info.reason.as_deref().map(|reason| {
                        super::screen_texts::codec_reason_text(reason, None)
                            .unwrap_or_else(|| reason.to_string())
                    });
                    let status = info
                        .end
                        .as_ref()
                        .map(|end| end.text.as_str())
                        .or(reason.as_deref())
                        .unwrap_or("Fensterverbindung wird hergestellt …");
                    // The display line as in the viewer (B-40, BK9).
                    let lines = self.diagnostics.then(|| {
                        super::screen_present::view_lines(
                            ui.ctx(),
                            &info,
                            self.widget.planes_drawn(),
                            0,
                        )
                    });
                    let params = ViewParams {
                        fit: self.prefs.fit,
                        control: self.control
                            && !self.menu
                            && !self.diagnostics
                            && !self.local_block
                            && self.can_control(),
                        dimmed: info.state != SessionState::Streaming,
                        status,
                        stats: lines.as_deref(),
                        hint: None,
                    };
                    let result = self.widget.show(ui, session, &params);
                    if result.escape && !self.control && self.fullscreen {
                        self.fullscreen = false;
                        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
                    }
                    for local in result.locals {
                        match local {
                            super::screen_input_keys::LocalKey::Stats => {
                                self.diagnostics = !self.diagnostics
                            }
                            super::screen_input_keys::LocalKey::Fullscreen => {
                                self.fullscreen = !self.fullscreen;
                                ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.fullscreen));
                            }
                            super::screen_input_keys::LocalKey::ExitFullscreen => {
                                self.fullscreen = false;
                                ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
                            }
                            super::screen_input_keys::LocalKey::ToggleControl => {
                                self.menu = true;
                            }
                        }
                    }
                    self.resize(result.display);
                }
            });
        if self.diagnostics {
            if let Some(snapshot) = self.snapshot() {
                egui::Window::new("Fensterdiagnose")
                    .open(&mut self.diagnostics)
                    .show(ctx, |ui| {
                        ui.label("Diagnose schließen, um das Programm zu steuern.");
                        ui.label(format!(
                            "Revision {} · Layout {} · {} Fenster",
                            snapshot.revision,
                            snapshot.layout_revision,
                            snapshot.members.len()
                        ));
                        for member in &snapshot.members {
                            ui.label(format!(
                                "{:?}: {} · {}×{} · Fokus {}",
                                member.kind,
                                member.title,
                                member.geometry.width,
                                member.geometry.height,
                                member.focused
                            ));
                        }
                        for limitation in &snapshot.limitations {
                            ui.label(limitation);
                        }
                    });
            }
        }
        if Instant::now() < self.initial_until {
            egui::Area::new(egui::Id::new("family-hint"))
                .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -12.0])
                .show(ctx, |ui| {
                    ui.label("Fenstermenü: ⋮ oben links · Strg+Alt+M");
                });
        }
        ctx.request_repaint_after(Duration::from_millis(100));
    }
}
