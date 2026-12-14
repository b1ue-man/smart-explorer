//! Session-side slot and decode-thread delivery for the Direct3D 11 presenter
//! (`screen_direct.rs`). Holds the presenter link, held frame metadata, and
//! process-wide error reporting without coupling the GUI thread to per-frame locks.
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use super::super::screen_present::window_renderer_label;
use super::super::screen_presented::PresentedFrame;
use super::super::screen_session::Shared;
use super::{lock, DirectPresenter};
use crate::screen::core::gpu_picture::GpuPicture;
use crate::screen::core::wire_control::ViewerFrame;

/// Outcome of handing a decoded GPU picture to the Direct3D 11 presenter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) enum DeliverOutcome {
    Presented { wake_gui: bool },
    Held,
    Fallback,
}

/// The last error of the Direct3D 11 display in this process, for the
/// toolbar and the status line; cleared when a presenter is made again.
pub(super) static LAST_ERROR: Mutex<Option<String>> = Mutex::new(None);

/// The Direct3D 11 display's last error (`screen_toolbar_state::display_state`).
pub fn last_error() -> Option<String> {
    lock(&LAST_ERROR).clone()
}

/// Notes `error` for the toolbar and shows it in the session's status line.
pub(super) fn report(shared: &Shared, error: &str) {
    *lock(&LAST_ERROR) = Some(error.to_string());
    let chosen = super::super::screen_prefs::display_choice();
    // A chosen „Direct3D 11“ shows no picture another way (Codex 3/12).
    let shown = match chosen == super::super::screen_prefs::DisplayChoice::Direct3d11 {
        true => "es wird kein Bild über das Fenster gezeigt".to_string(),
        false => format!("das Bild zeigt das Fenster ({})", window_renderer_label()),
    };
    let text = format!(
        "Anzeige „{}“: Direct3D 11 nicht verfügbar ({error}); {shown}.",
        chosen.label()
    );
    shared.update(|info| info.notice = Some(text));
}

/// The session's link to its window's presenter (`Shared::direct`).
#[derive(Default)]
pub struct DirectSlot {
    presenter: Mutex<Option<Arc<dyn DirectPresenter>>>,
    pub(super) held: Mutex<Option<PresentedFrame>>,
    /// Lock-free mirror of `held.is_some()` so steady-state GUI frames skip `held` lock.
    pub(super) has_held: AtomicBool,
    pub(super) pointer_in_picture: AtomicBool,
    pub(super) decided: AtomicBool,
    noted: Mutex<Option<String>>,
    pub(super) target_visible: AtomicBool,
}

/// The session's key for its held pictures.
pub(super) fn owner(shared: &Shared) -> usize {
    shared as *const Shared as usize
}

impl DirectSlot {
    /// The presenter while it works.
    pub fn get(&self) -> Option<Arc<dyn DirectPresenter>> {
        lock(&self.presenter)
            .clone()
            .filter(|presenter| !presenter.failed())
    }

    pub(crate) fn set(&self, presenter: Option<Arc<dyn DirectPresenter>>) {
        let attached = lock(&self.presenter).as_ref().map(Arc::as_ptr);
        let next = presenter.as_ref().map(Arc::as_ptr);
        if attached.map(|p| p as *const ()) != next.map(|p| p as *const ()) {
            *lock(&self.presenter) = presenter;
            self.clear_held();
        }
    }

    pub(crate) fn clear_held(&self) {
        *lock(&self.held) = None;
        self.has_held.store(false, Ordering::Release);
    }

    pub(crate) fn set_target_visible(&self, visible: bool) -> bool {
        self.target_visible.swap(visible, Ordering::AcqRel)
    }

    #[cfg(test)]
    pub(crate) fn has_held_flag(&self) -> bool {
        self.has_held.load(Ordering::Acquire)
    }

    /// Whether the decoder should keep its pictures on the GPU.
    pub fn wanted(&self) -> bool {
        self.get().is_some()
    }

    /// `CURSOR_OVERLAY` as the session asks for it now (P6, sent again on a
    /// new connection); `None` before the view decided (Gemini 8/1).
    pub fn cursor_overlay(&self) -> Option<bool> {
        let decided = self.decided.load(Ordering::Acquire);
        decided.then(|| !self.pointer_in_picture.load(Ordering::Acquire))
    }

    /// A new choice: a decoder that still gives no D3D11 picture is named
    /// again (`not_direct`, Gemini 3/23).
    pub fn forget_noted(&self) {
        *lock(&self.noted) = None;
    }
}

/// The `PRESENTED` receipt of `frame` (as `ViewerSession::presented_callback`).
fn receipt(
    shared: &Shared,
    send: &(dyn Fn(&ViewerFrame) -> io::Result<()> + Send + Sync),
    frame: PresentedFrame,
) -> super::super::screen_presented::PresentedOutcome {
    let modern = shared.modern();
    let (gop_id, frame_id) = (frame.gop_id, frame.frame_id);
    shared.presented_outcome(frame, || {
        !modern || send(&ViewerFrame::Presented { gop_id, frame_id }).is_ok()
    })
}

fn note_overwritten(shared: &Shared) {
    let overwritten = super::super::screen_chain_window::flow::Dropped::Overwritten;
    shared.update(|info| info.latency.flow.dropped(overwritten));
}

/// The presenter is attached but the decoder gave planes or BGRA: under
/// „Automatisch“ the window's renderer shows it (`false`); a chosen
/// „Direct3D 11“ shows it no other way (Codex 16, user rule 2026-11-18):
/// `true`, the picture is left out, the error names the decoder once.
pub(in super::super) fn not_direct(shared: &Shared) -> bool {
    if super::super::screen_prefs::display_choice()
        != super::super::screen_prefs::DisplayChoice::Direct3d11
    {
        return false;
    }
    let decoder = shared.info().decoder.clone().unwrap_or_default();
    {
        let mut noted = lock(&shared.direct.noted);
        if noted.as_deref() == Some(decoder.as_str()) {
            return true;
        }
        *noted = Some(decoder.clone());
    }
    let error = format!("der Dekodierer „{decoder}“ gibt keine Direct3D-11-Bilder aus");
    *lock(&LAST_ERROR) = Some(error.clone());
    let text = format!(
        "Anzeige „Direct3D 11“: {error}; es wird kein Bild über das Fenster gezeigt. \
         „Anzeige: Automatisch“ zeigt es über das Fenster, oder ein Dekodierer mit \
         D3D11VA (FFmpeg)."
    );
    shared.update(|info| info.notice = Some(text));
    true
}

/// The decode thread hands a GPU picture over without holding `direct.held`
/// across D3D11/DXGI `Present`.
pub(in super::super) fn deliver(
    shared: &Shared,
    send: &(dyn Fn(&ViewerFrame) -> io::Result<()> + Send + Sync),
    picture: GpuPicture,
    presented: PresentedFrame,
) -> DeliverOutcome {
    let Some(presenter) = shared.direct.get() else {
        return DeliverOutcome::Fallback;
    };
    let was_active = presenter.active();
    let prev_size = presenter.picture_size();
    let pic_size = picture.size;
    shared.update(|info| {
        info.latency.on_put(false);
        info.latency.on_taken();
    });
    let mut held = lock(&shared.direct.held);
    if !shared.can_present(&presented) || !shared.direct.target_visible.load(Ordering::Acquire) {
        presenter.hold(picture, owner(shared));
        let replaced = held.replace(presented).is_some();
        shared.direct.has_held.store(true, Ordering::Release);
        drop(held);
        if replaced {
            note_overwritten(shared);
        }
        return DeliverOutcome::Held;
    }
    let had_held = held.take().is_some();
    shared.direct.has_held.store(false, Ordering::Release);
    drop(held);
    match presenter.present(picture, owner(shared)) {
        Ok(true) => {
            if had_held {
                note_overwritten(shared);
            }
            let outcome = receipt(shared, send, presented);
            let wake_gui = !was_active || prev_size != Some(pic_size) || outcome.input_became_ready;
            DeliverOutcome::Presented { wake_gui }
        }
        Ok(false) => {
            let mut held = lock(&shared.direct.held);
            let replaced = held.replace(presented).is_some() || had_held;
            shared.direct.has_held.store(true, Ordering::Release);
            drop(held);
            if replaced {
                note_overwritten(shared);
            }
            DeliverOutcome::Held
        }
        Err(error) => {
            if had_held {
                note_overwritten(shared);
            }
            shared.direct.set(None);
            report(shared, &error.to_string());
            DeliverOutcome::Fallback
        }
    }
}
