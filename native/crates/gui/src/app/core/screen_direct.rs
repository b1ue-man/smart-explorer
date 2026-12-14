//! The Direct3D 11 display of the desktop viewer (plan 2026-11-17
//! „Windows-Bild“ P8, like Moonlight and Shadow): a picture of FFmpeg's
//! D3D11VA stage goes from the decoder's texture through the video
//! processor into a flip-model swap chain of a child window over the
//! picture area, presented on the decode thread the moment it is decoded,
//! with no read-back, no upload and no wait for egui's next frame. The
//! wgpu/glow path stays for pictures as planes or BGRA, on Linux and under
//! „wgpu“ or „Automatisch“; a chosen „Direct3D 11“ never falls back to it.
//!
//! Receipts: a picture is presented while `Shared::can_present` allows it,
//! its `PRESENTED` receipt after the swap chain took it; one that may not be
//! shown yet is held and shown from the window's thread later.
//!
//! Overlays: the child covers egui's picture area. Menus, open popups, the
//! statistics, the full-screen button, tooltips, hints and the status are
//! cut out of its region (`screen_direct_layout`). The child stays while
//! the session does not stream (egui's dimming cannot lie over it; the
//! status names the state), so the picture never turns black for it.
//! egui cannot draw the host's pointer over the child: while the view shows
//! with it and only watches, the host draws it (`CURSOR_OVERLAY` off).
use std::io;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use eframe::egui::{self, Order, Rect};

use super::screen_direct_layout as layout;
use super::screen_session::ViewerSession;
use crate::screen::core::gpu_picture::GpuPicture;
use crate::screen::core::pixel_convert::FrameSize;
use crate::screen::core::wire_control::ViewerFrame;

#[path = "screen_direct_slot.rs"]
mod slot;
pub(super) use slot::{deliver, not_direct, DeliverOutcome};
pub use slot::{last_error, DirectSlot};
use slot::{owner, report, LAST_ERROR};

#[cfg(windows)]
#[path = "../os/windows/screen_d3d11_present.rs"]
mod platform;
#[cfg(not(windows))]
mod platform {
    /// No Direct3D 11 outside Windows.
    pub struct Surface;
    impl Surface {
        pub fn new() -> std::io::Result<Self> {
            Err(std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "Direct3D 11 exists on Windows only",
            ))
        }
        pub fn presenter(&self) -> std::sync::Arc<dyn super::DirectPresenter> {
            unreachable!("no surface is ever made here")
        }
        pub fn update(
            &mut self,
            _parent: usize,
            _placement: Option<(&super::layout::DirectGeometry, bool)>,
        ) -> std::io::Result<()> {
            Ok(())
        }
    }
}

/// Outcome of attempting to show a held GPU picture on the GUI thread.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeldShow {
    Shown,
    WaitingSurface,
    Empty,
}

/// Draws GPU pictures straight to the screen. `owner` keys each session (`Shared` address).
pub trait DirectPresenter: Send + Sync {
    /// Draws `picture` now; `false` when no swap chain exists yet (picture is held).
    fn present(&self, picture: GpuPicture, owner: usize) -> io::Result<bool>;
    /// Keeps `picture` without drawing it (replaces any held one).
    fn hold(&self, picture: GpuPicture, owner: usize);
    /// Draws the picture `owner` holds.
    fn show_held(&self, owner: usize) -> io::Result<HeldShow>;
    /// Clears shown/held pictures belonging to `owner` (dropping outside locks).
    fn clear_owner(&self, owner: usize);
    /// The size of the picture drawn last (lock-free on Windows).
    fn picture_size(&self) -> Option<FrameSize>;
    /// The last picture of the session came this way (and none in the slot since).
    fn active(&self) -> bool;
    fn set_active(&self, on: bool);
    fn failed(&self) -> bool;
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether the window of `ctx` shows a picture through Direct3D 11 now
/// (the statistics line, `screen_present::window_line`).
pub fn showing(ctx: &egui::Context) -> bool {
    ctx.data(|data| data.get_temp::<bool>(egui::Id::new("screen_direct_showing")))
        .unwrap_or(false)
}

/// Where the picture area of the full view is this frame.
#[derive(Clone, Copy, Debug)]
pub struct DirectPlace {
    pub area: Rect,
    /// The picture in the area (`screen_viewport::image_rect`), when known.
    pub dest: Option<Rect>,
    /// The area is on screen and the session has not ended.
    pub visible: bool,
    /// „Steuern“ is on in this view (the local pointer is the one). Only
    /// the user's switch, never the session's momentary input readiness:
    /// that one drops with every new picture stream, and each change of
    /// this value switches the host's pointer capture, which on Desktop
    /// Duplication starts a new capture generation and so a new stream
    /// (fix 2026-11-19: the encoder was rebuilt about once a second).
    pub steering: bool,
}

/// The full view's side of the Direct3D 11 display, on the window's thread.
#[derive(Default)]
pub struct DirectView {
    surface: Option<platform::Surface>,
    /// Making the presenter failed: this window stays on wgpu/glow until
    /// the user chooses „Anzeige“ again (P9: a new choice tries again).
    unavailable: bool,
    /// The „Anzeige“ the last frame saw.
    chosen: Option<super::screen_prefs::DisplayChoice>,
    /// The `CURSOR_OVERLAY` wish sent last.
    overlay: Option<bool>,
    /// The child showed the presenter's picture last frame.
    shown: bool,
}

impl DirectView {
    fn presenter(&self) -> Option<Arc<dyn DirectPresenter>> {
        self.surface.as_ref().map(platform::Surface::presenter)
    }

    /// The presenter shows the session's picture.
    pub fn showing(&self) -> bool {
        self.presenter().is_some_and(|p| p.active() && !p.failed())
    }

    /// The size of the picture it shows or holds (the widget's own
    /// picture, when it has one, comes first).
    pub fn size(&self) -> Option<FrameSize> {
        self.presenter().and_then(|p| p.picture_size())
    }

    /// A picture came through the slot (planes, BGRA), or the view retired:
    /// egui draws again, the child hides.
    pub fn deactivate(&self) {
        if let Some(presenter) = self.presenter() {
            presenter.set_active(false);
        }
    }

    /// Clears `session`'s textures from the presenter while keeping the slot attached
    /// (source switches on the same session keep D3D11VA active).
    pub fn clear_session(&self, session: &ViewerSession) {
        session.shared.direct.clear_held();
        let key = owner(&session.shared);
        if let Some(presenter) = self.presenter().or_else(|| session.shared.direct.get()) {
            presenter.clear_owner(key);
            presenter.set_active(false);
        }
    }

    /// Fully detaches an ended/demoted session from the presenter (keeps the child surface).
    pub fn detach_session(&self, session: &ViewerSession) {
        self.clear_session(session);
        session.shared.direct.set(None);
    }

    fn detach(&mut self, session: &ViewerSession) {
        self.detach_session(session);
        self.surface = None;
    }

    /// One frame of the view: attaches the presenter to `session` while
    /// the display choice allows it, shows a held picture when it may be
    /// shown, and places the child over `place.area` with the picture at
    /// `place.dest` (points); `overlays` are rectangles egui draws over it.
    pub fn frame(
        &mut self,
        ui: &egui::Ui,
        session: &ViewerSession,
        place: DirectPlace,
        overlays: &[Rect],
    ) {
        let DirectPlace {
            area,
            dest,
            visible,
            steering,
        } = place;
        let ctx = ui.ctx().clone();
        let parent = ctx
            .data(|data| data.get_temp::<usize>(egui::Id::new("screen_parent_hwnd")))
            .unwrap_or(0);
        let choice = super::screen_prefs::display_choice();
        if self
            .chosen
            .replace(choice)
            .is_some_and(|before| before != choice)
        {
            // P9: a new „Anzeige“ applies in the running session and gives
            // a presenter that failed before another try.
            self.unavailable = false;
        }
        let enabled = choice.direct() && !self.unavailable;
        if !enabled || parent == 0 {
            // No window handle under a chosen „Direct3D 11“: named once (B2).
            let fixed = choice == super::screen_prefs::DisplayChoice::Direct3d11;
            if enabled && fixed && cfg!(windows) && lock(&LAST_ERROR).is_none() {
                report(&session.shared, "das Fenster gibt kein Handle für das Bild");
            }
            self.detach(session);
        } else if self.surface.is_none() {
            match platform::Surface::new() {
                Ok(surface) => {
                    self.surface = Some(surface);
                    *lock(&LAST_ERROR) = None;
                }
                Err(error) => {
                    self.unavailable = true;
                    // „Automatisch“ takes wgpu by design; a chosen one names it.
                    if choice == super::screen_prefs::DisplayChoice::Direct3d11 {
                        report(&session.shared, &error.to_string());
                    } else {
                        *lock(&LAST_ERROR) = Some(error.to_string());
                    }
                }
            }
        }
        if let Some(presenter) = self.presenter() {
            if presenter.failed() {
                self.unavailable = true;
                self.detach(session);
            } else {
                session.shared.direct.set(Some(presenter.clone()));
                self.show_held(session, presenter.as_ref());
            }
        }
        let placement = self.placement(&ctx, area, dest, overlays, visible);
        let target = placement.is_some();
        let was = session.shared.direct.set_target_visible(target);
        if target && !was {
            // A held picture is drawn by the next frame's `show_held`.
            ctx.request_repaint();
        }
        if let Some(surface) = self.surface.as_mut() {
            let placement = placement.as_ref().map(|(geometry, show)| (geometry, *show));
            if let Err(error) = surface.update(parent, placement) {
                report(&session.shared, &format!("Fenster: {error}"));
                self.unavailable = true;
                self.detach(session);
            }
        }
        let showing = self.showing();
        ctx.data_mut(|data| data.insert_temp(egui::Id::new("screen_direct_showing"), showing));
        // The pointer: in the picture while this view shows with the
        // presenter and only watches; the presenter wanted, not attached
        // (Gemini 8/1: the start sent the overlay on and off again).
        let wanted = cfg!(windows) && choice.direct() && !self.unavailable;
        let in_picture = wanted && !steering;
        let direct = &session.shared.direct;
        direct
            .pointer_in_picture
            .store(in_picture, Ordering::Release);
        direct.decided.store(true, Ordering::Release);
        if session.shared.wants_cursor() && self.overlay != Some(!in_picture) {
            session.send(ViewerFrame::CursorOverlay(!in_picture));
            self.overlay = Some(!in_picture);
        }
    }

    pub(crate) fn show_held(&self, session: &ViewerSession, presenter: &dyn DirectPresenter) {
        let direct = &session.shared.direct;
        if !direct.has_held.load(Ordering::Acquire) {
            return;
        }
        let mut held = lock(&direct.held);
        let Some(stamp) = held.take() else {
            direct.has_held.store(false, Ordering::Release);
            return;
        };
        direct.has_held.store(false, Ordering::Release);
        if !direct.target_visible.load(Ordering::Acquire) {
            *held = Some(stamp);
            direct.has_held.store(true, Ordering::Release);
            return;
        }
        let decision = session.shared.decide(&stamp);
        if decision == super::screen_presented::Presentable::Now {
            match presenter.show_held(owner(&session.shared)) {
                Ok(HeldShow::Shown) => {
                    drop(held);
                    (session.presented_callback(stamp))();
                }
                Ok(HeldShow::WaitingSurface) => {
                    *held = Some(stamp);
                    direct.has_held.store(true, Ordering::Release);
                }
                Ok(HeldShow::Empty) => {}
                Err(error) => {
                    drop(held);
                    report(&session.shared, &error.to_string());
                }
            }
        } else if decision == super::screen_presented::Presentable::Wait {
            *held = Some(stamp);
            direct.has_held.store(true, Ordering::Release);
        } else {
            drop(held);
            let floor = super::screen_chain_window::flow::Dropped::Floor;
            session.shared.update(|i| i.latency.flow.dropped(floor));
        }
    }

    /// Where the child goes this frame and whether it shows (it is placed
    /// and its swap chain sized before the first picture); `None` hides it.
    /// Every egui layer over the picture is cut out of the child.
    fn placement(
        &mut self,
        ctx: &egui::Context,
        area: Rect,
        dest: Option<Rect>,
        overlays: &[Rect],
        visible: bool,
    ) -> Option<(layout::DirectGeometry, bool)> {
        let showing = self.showing();
        let Some(dest) = dest.filter(|_| visible) else {
            self.shown = false;
            return None;
        };
        // A picture that came through the slot hides the child one frame
        // later: egui draws that picture this frame and presents it after
        // this call, so hiding now showed egui's black area until then.
        let show = showing || self.shown;
        if show && !showing {
            ctx.request_repaint();
        }
        self.shown = showing;
        let layers: Vec<Rect> = ctx.memory(|memory| {
            memory
                .areas()
                .visible_layer_ids()
                .into_iter()
                .filter(|layer| layer.order != Order::Background)
                .filter_map(|layer| memory.area_rect(layer.id))
                .collect()
        });
        let mut cut: Vec<Rect> = overlays.to_vec();
        cut.extend(layers);
        let geometry = layout::geometry(area, dest, ctx.pixels_per_point(), &cut);
        Some((geometry, show))
    }
}
