//! Session state types and relay refusal translation for a desktop screen viewer session.
use std::sync::{Arc, Mutex};

use eframe::egui;

use super::LatencyWindow;
use crate::screen::core::host_backend::YuvPicture;
use crate::screen::core::pixel_convert::{BgraImage, FrameSize};
use crate::screen::core::session_state::SessionState;
use crate::screen::core::window_list::WindowList;
use crate::screen::core::wire_control::{ControlBlock, ControlHolder, HostStats, StreamInfo};
use crate::screen::core::wire_hello::{ScreenErrorCode, ScreenHelloOk};

/// The planes or the pixels of a decoded picture.
pub enum PictureData {
    Bgra(BgraImage),
    Yuv(YuvPicture),
}

/// The newest decoded picture of a session.
pub struct Picture {
    /// Counts the pictures of the session; the draw code uploads a picture
    /// to the GPU once.
    pub seq: u64,
    pub presented: super::super::screen_presented::PresentedFrame,
    pub size: FrameSize,
    pub data: PictureData,
    pub memory: Option<Arc<crate::screen::core::frame_memory::MemoryLease>>,
}

/// Why a session ended, as the status line shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EndInfo {
    pub text: String,
    /// The code the host or the relay gave, if any.
    pub code: Option<String>,
}

/// What the viewer knows of a session (U25-3 `ViewerSession`).
#[derive(Clone, Debug)]
pub struct SessionInfo {
    pub state: SessionState,
    pub reason: Option<String>,
    pub end: Option<EndInfo>,
    pub hello: Option<ScreenHelloOk>,
    /// `direct` or `relay`, from the handshake.
    pub path: Option<String>,
    pub controller: Option<ControlHolder>,
    pub blocked: Option<ControlBlock>,
    /// The host holds this viewer's input back for now (E2, `CONTROL_STATE`).
    pub held: Option<crate::screen::core::wire_control::InputHeld>,
    pub stream: Option<StreamInfo>,
    pub stats: Option<HostStats>,
    /// Not delivered by the relay yet; shown as „–“.
    pub rtt_ms: Option<u32>,
    pub clock_offset_us: i64,
    pub windows: Option<WindowList>,
    pub family: Option<crate::screen::core::family_viewer::FamilyViewer>,
    pub family_icon: Option<std::sync::Arc<egui::IconData>>,
    pub icons: Arc<Mutex<super::super::screen_icons::ScreenIcons>>,
    pub icon_peer: String,
    /// The text of the last error frame that did not end the session.
    pub notice: Option<String>,
    /// The host refused the control (`control_busy`): another device has it.
    pub control_denied: bool,
    pub latency: LatencyWindow,
    /// How often the host accepted this session (a connection counts once).
    pub accepted: u32,
    pub pictures: u64,
    /// The host's pointer for the overlay (plan 2026-11-14 P6).
    pub cursor: crate::screen::core::cursor_overlay::CursorView,
    /// The decoder of the running picture group with its stage (BK6).
    pub decoder: Option<String>,
}

impl SessionInfo {
    pub(super) fn new() -> Self {
        Self {
            state: SessionState::Connecting,
            reason: None,
            end: None,
            hello: None,
            path: None,
            controller: None,
            blocked: None,
            held: None,
            stream: None,
            stats: None,
            rtt_ms: None,
            clock_offset_us: 0,
            windows: None,
            family: None,
            family_icon: None,
            icons: Arc::new(Mutex::new(super::super::screen_icons::ScreenIcons::default())),
            icon_peer: String::new(),
            notice: None,
            control_denied: false,
            latency: LatencyWindow::default(),
            accepted: 0,
            pictures: 0,
            cursor: Default::default(),
            decoder: None,
        }
    }

    pub fn is_ended(&self) -> bool {
        self.end.is_some() || self.state == SessionState::Ended
    }
}

/// The refusal text `code: message` of the relay as an end: the code of a
/// known refusal gets its German text.
pub fn refusal_end(message: &str) -> EndInfo {
    if let Some((code, detail)) = message.split_once(": ") {
        if ScreenErrorCode::from_key(code).is_some() {
            return EndInfo {
                text: super::super::screen_texts::error_text(code, Some(detail)),
                code: Some(code.into()),
            };
        }
    }
    EndInfo {
        text: message.to_string(),
        code: None,
    }
}
