//! The running viewer sessions (SCR-M9, U28-2): the table, the session
//! thread that reads the relay's events, and their translation into bridge
//! events and queued pictures. A session ends once: the `ended` event, the
//! closed queue (`screenPull` answers −2) and the removal from the table.
use std::collections::BTreeMap;
use std::io;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde_json::{json, Value};

use super::json_shapes::{
    accepted_fields_with_limits, camel, event_value, split_refusal, stats_fields,
};
use crate::daemon::{StreamEvent, StreamRequest};
use crate::mobile::{ApiError, Runtime};
use crate::screen::core::gop_stream::now_us;
use crate::screen::core::input_model::PressedInputs;
use crate::screen::core::negotiate::H264Profile;
use crate::screen::core::session_state::KeyframeRequester;
use crate::screen::core::wire_control::{HostFrame, ViewerFrame};
use crate::screen::core::wire_hello::SessionMode;
use crate::screen::os::viewer_sink::{PullQueue, SinkOutput, ViewerSink, PULL_ENDED};
use crate::share::access_grant::{Capability, CapabilityDecision};
use crate::share::PeerOpenTarget;

#[path = "screen_view_cursor.rs"]
mod cursor_events;
#[path = "screen_view_epoch.rs"]
mod epoch;
#[path = "screen_view_layout.rs"]
mod layout;

pub(super) type SendFrame = Arc<dyn Fn(&ViewerFrame) -> io::Result<()> + Send + Sync>;
type CloseFn = Arc<dyn Fn() -> io::Result<()> + Send + Sync>;

static SESSIONS: Mutex<BTreeMap<u64, Arc<ViewSession>>> = Mutex::new(BTreeMap::new());
static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);

pub(super) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Link {
    send: SendFrame,
    /// A frame of the viewer's automatic fallback (`StreamControl::send_fallback`,
    /// round 11, N2); `None` sends it as every frame (tests).
    fallback: Option<SendFrame>,
    close: CloseFn,
}

pub(super) struct ViewSession {
    pub id: u64,
    pub mode: SessionMode,
    queue: Arc<PullQueue>,
    link: Mutex<Option<Link>>,
    closed: AtomicBool,
    ended: AtomicBool,
    /// The host lets this session take control (`control` is not `off`).
    pub control_allowed: AtomicBool,
    pub keyframes: Arc<Mutex<KeyframeRequester>>,
    pub pressed: Mutex<PressedInputs>,
    pub icons: super::icons::IconState,
    pub icons_supported: AtomicBool,
    pub presented_supported: AtomicBool,
    pub latest_gop: AtomicU64,
    pub family: Mutex<Option<crate::screen::core::family_viewer::FamilyViewer>>,
    pub family_presented: AtomicBool,
    family_picture: Mutex<Option<(u64, u64)>>,
    /// Records of a family layout newer than its state (round 12 rest).
    layout_hold: Mutex<crate::screen::core::family_layout_hold::LayoutHold>,
    local_limits: Mutex<Option<crate::screen::core::frame_budget::FrameLimits>>,
    /// The host's pointer beside the picture (plan 2026-11-14 P6).
    cursor: cursor_events::CursorEvents,
    /// The host takes `SET_DECODERS` (P1, `screen.viewSetDecoders`).
    pub set_decoders: AtomicBool,
    /// The host takes `SET_DISPLAY` (P9, `screen.viewSetDisplay`).
    pub set_display: AtomicBool,
    /// The host's statistics name its „Übertragung“: it takes `SET_DELIVERY`
    /// and `REMEASURE` (`screen_view_delivery.rs`).
    pub delivery: AtomicBool,
    /// Connections the relay accepted for this session (`screen_view_epoch.rs`).
    connections: AtomicU64,
    /// Added to the host's group ids of the current connection (a rebuilt
    /// host session counts from 1 again, `screen_view_epoch.rs`).
    gop_offset: AtomicU64,
    /// Latest round-trip time from `HostFrame::Pong` (`u32::MAX`: unknown).
    rtt_ms: AtomicU32,
}

impl ViewSession {
    /// Releases what is still pressed (the host does too, at the end).
    pub(super) fn release_pressed(&self) {
        if let Some(family) = lock(&self.family).as_mut() {
            family.disarm();
            return;
        }
        let events = lock(&self.pressed).release_all();
        if !events.is_empty() {
            let _ = self.send(&ViewerFrame::Input(events));
        }
    }

    /// The app closes the session.
    pub(super) fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);
        lock(&SESSIONS).remove(&self.id);
        self.shut();
    }

    fn shut(&self) {
        self.icons.clear();
        self.release_pressed();
        self.queue.close();
        let link = lock(&self.link).take();
        if let Some(link) = link {
            let _ = (link.close)();
        }
    }
}

fn emit(session: u64, kind: &str, fields: Value) {
    if let Some(rt) = Runtime::installed() {
        rt.emit(event_value(session, kind, fields));
    }
}

/// The session `id`, if it runs.
pub(super) fn find(id: u64) -> Option<Arc<ViewSession>> {
    lock(&SESSIONS).get(&id).cloned()
}

/// `screenPull`: the next picture of `session`; −2 for an unknown or ended one.
pub(super) fn pull(session: u64, dst: &mut [u8], timeout: Duration) -> i32 {
    find(session).map_or(PULL_ENDED, |found| found.queue.pull_into(dst, timeout))
}

fn new_session(mode: SessionMode) -> Arc<ViewSession> {
    let id = NEXT_SESSION.fetch_add(1, Ordering::Relaxed);
    let session = Arc::new(ViewSession {
        id,
        mode,
        queue: Arc::new(PullQueue::default()),
        link: Mutex::new(None),
        closed: AtomicBool::new(false),
        ended: AtomicBool::new(false),
        control_allowed: AtomicBool::new(false),
        keyframes: Arc::new(Mutex::new(KeyframeRequester::default())),
        pressed: Mutex::new(PressedInputs::default()),
        icons: super::icons::IconState::default(),
        icons_supported: AtomicBool::new(false),
        presented_supported: AtomicBool::new(false),
        latest_gop: AtomicU64::new(0),
        family: Mutex::new(None),
        family_presented: AtomicBool::new(false),
        family_picture: Mutex::new(None),
        layout_hold: Mutex::default(),
        local_limits: Mutex::new(None),
        cursor: Default::default(),
        set_decoders: AtomicBool::new(false),
        set_display: AtomicBool::new(false),
        delivery: AtomicBool::new(false),
        connections: AtomicU64::new(0),
        gop_offset: AtomicU64::new(0),
        rtt_ms: AtomicU32::new(u32::MAX),
    });
    lock(&SESSIONS).insert(id, session.clone());
    session
}

/// Registers a session and starts its thread.
pub(super) fn start(
    mode: SessionMode,
    peer: PeerOpenTarget,
    request: StreamRequest,
    own: String,
) -> Result<u64, ApiError> {
    let session = new_session(mode);
    *lock(&session.family) = request
        .source
        .as_ref()
        .and_then(crate::screen::core::family_viewer::FamilyViewer::for_source);
    let id = session.id;
    std::thread::Builder::new()
        .name(format!("screen-view-{id}"))
        .spawn(move || run(&session, peer, request, &own))
        .map_err(|error| {
            lock(&SESSIONS).remove(&id);
            ApiError::internal(format!("Die Sitzung konnte nicht starten: {error}"))
        })?;
    Ok(id)
}

/// A registered session without a relay; frames go to `send` (tests).
#[cfg(test)]
pub(super) fn open_for_tests(mode: SessionMode, send: Option<SendFrame>) -> Arc<ViewSession> {
    let session = new_session(mode);
    if let Some(send) = send {
        *lock(&session.link) = Some(Link {
            send,
            fallback: None,
            close: Arc::new(|| Ok(())),
        });
    }
    session
}

/// Ends the session once: the `ended` event, the queue, the table entry.
fn finish(session: &ViewSession, code: &str, detail: Option<String>) {
    session.icons.clear();
    if !session.ended.swap(true, Ordering::SeqCst) {
        emit(
            session.id,
            "ended",
            json!({ "code": code, "detail": detail }),
        );
    }
    session.queue.close();
    lock(&SESSIONS).remove(&session.id);
}

fn run(session: &Arc<ViewSession>, peer: PeerOpenTarget, request: StreamRequest, own: &str) {
    let mut stream = match crate::daemon::screen_stream(peer, request) {
        Ok(stream) => stream,
        Err(message) => {
            let (code, detail) = split_refusal(&message);
            finish(session, &code, Some(detail));
            return;
        }
    };
    let control = stream.control();
    let (sender, fallback, closer) = (control.clone(), control.clone(), control);
    *lock(&session.link) = Some(Link {
        send: Arc::new(move |frame: &ViewerFrame| sender.send(frame)),
        fallback: Some(Arc::new(move |frame: &ViewerFrame| {
            fallback.send_fallback(frame)
        })),
        close: Arc::new(move || closer.close()),
    });
    if session.closed.load(Ordering::SeqCst) {
        session.shut();
    }
    let mut sink = ViewerSink::new(session.queue.clone(), session.keyframes.clone());
    let mut encoder = (String::new(), false);
    let (code, detail) = loop {
        match stream.next_event() {
            Ok(StreamEvent::End(end)) => break (end.code, end.detail),
            Ok(event) => {
                if matches!(&event, StreamEvent::Accepted { .. }) {
                    let local = stream.local_frame_limits();
                    *lock(&session.local_limits) = local;
                    sink.bind_local_limits(local);
                }
                on_event(session, &mut sink, &mut encoder, own, event);
            }
            Err(_) => break ("connection_lost".to_string(), None),
        }
    };
    finish(session, &code, detail);
}

fn on_event(
    session: &ViewSession,
    sink: &mut ViewerSink,
    encoder: &mut (String, bool),
    own: &str,
    event: StreamEvent,
) {
    let id = session.id;
    match event {
        StreamEvent::Pending(capability) => {
            let name = if matches!(capability, Capability::ScreenControl) {
                "screenControl"
            } else {
                "screenView"
            };
            emit(id, "pending", json!({ "capability": name }));
        }
        StreamEvent::Accepted {
            hello,
            path,
            rate_ceiling,
            set_decoders,
            // What a newer relay adds is read where it is used (the host's
            // „Übertragung“ from its statistics, `screen_view_delivery.rs`).
            ..
        } => {
            session.begin_connection();
            session.set_decoders.store(set_decoders, Ordering::SeqCst);
            let set_display = crate::screen::core::set_display::negotiated(Some(&hello));
            session.set_display.store(set_display, Ordering::SeqCst);
            if lock(&session.family).is_some()
                && (hello.family_version != Some(1)
                    || hello.frame_contract.is_none_or(|contract| {
                        contract.version != crate::screen::core::frame_budget::FRAME_PROTOCOL
                    }))
            {
                finish(
                    session,
                    "window_family_unsupported",
                    Some("Familien-/Bildvertrag fehlt.".into()),
                );
                session.shut();
                return;
            }
            session.presented_supported.store(
                hello.frame_contract.is_some_and(|contract| {
                    contract.version == crate::screen::core::frame_budget::FRAME_PROTOCOL
                }),
                Ordering::SeqCst,
            );
            session.icons_supported.store(
                hello.icon_version == Some(crate::screen::core::app_icon::ICON_VERSION),
                Ordering::SeqCst,
            );
            let allowed = session.mode == SessionMode::Control
                && hello.authorization.control != CapabilityDecision::Off;
            session.control_allowed.store(allowed, Ordering::SeqCst);
            // A new connection starts without an overlay pointer: the app
            // hides the one of the connection before (P6).
            session.cursor.clear();
            let nothing = crate::screen::core::cursor_overlay::CursorPosition::hidden();
            emit(
                id,
                "cursorPosition",
                cursor_events::position_fields(&nothing),
            );
            // The host draws its pointer into the picture unless it is asked
            // to send it beside; the frame never leaves for a host that did
            // not announce the overlay (`viewer_client_tasks.rs`).
            if session.mode != SessionMode::Preview && lock(&session.family).is_none() {
                let _ = session.send(&ViewerFrame::CursorOverlay(true));
            }
            let mut fields =
                accepted_fields_with_limits(&hello, &path, *lock(&session.local_limits));
            // „Höchste Datenrate“ (BK6): `unsupported_by_host` lets the app
            // say that the host cannot take it; `applied` only says it was
            // sent, the statistics (`chain.rateCeilingKbps`) confirm it.
            fields["rateCeiling"] = json!(rate_ceiling.key());
            // P1: `screen.viewSetDecoders` changes codec and decoder in place.
            fields["setDecoders"] = json!(set_decoders);
            // P9: `screen.viewSetDisplay` changes „Monitor“/„Auflösung“ in place.
            fields["setDisplay"] = json!(set_display);
            emit(id, "accepted", fields);
        }
        StreamEvent::Host(frame) => on_host_frame(session, sink, encoder, own, frame),
        StreamEvent::Record { mut header, record } => {
            header.gop_id = session.viewer_gop(header.gop_id);
            // A family's newer layout waits for its state (`screen_view_layout.rs`).
            layout::record(session, sink, encoder, header, record);
        }
        StreamEvent::Broken { gop_id } => {
            if let Some(output) = sink.broken(session.viewer_gop(gop_id), now_us()) {
                on_sink_output(session, encoder, output);
            }
        }
        // „Höchste Datenrate“ changed during the session (P1): what the
        // host did with it, as the `rateCeiling` of `accepted` names it.
        StreamEvent::RateCeiling(state) => {
            emit(id, "rateCeiling", json!({ "rateCeiling": state.key() }));
        }
        StreamEvent::Clock(_) | StreamEvent::End(_) => {}
    }
}

fn on_sink_output(session: &ViewSession, encoder: &(String, bool), output: SinkOutput) {
    match output {
        SinkOutput::NewStream {
            gop,
            codec,
            profile,
            size,
        } => emit(
            session.id,
            "stream",
            json!({
                "codec": codec.key(),
                "profile": profile.map(H264Profile::key),
                "width": size.width,
                "height": size.height,
                "gop": gop,
                "encoder": encoder.0,
                "hardware": encoder.1,
                "familyLayoutRevision": lock(&session.family_picture).as_ref().map(|(_,layout)|*layout),
            }),
        ),
        SinkOutput::Keyframe(request) => {
            let _ = session.send(&ViewerFrame::KeyframeRequest(request));
        }
    }
}

fn on_host_frame(
    session: &ViewSession,
    sink: &mut ViewerSink,
    encoder: &mut (String, bool),
    own: &str,
    frame: HostFrame,
) {
    let id = session.id;
    if let Some(result) = super::family::event(session, &frame) {
        match result {
            // Round 12 rest: the new layout's records that came before its
            // state go to the sink now, its key frame first; a key frame is
            // asked for only when none waited.
            Ok(true) => {
                if !layout::release(session, sink, encoder) {
                    let _ = session.send(&ViewerFrame::KeyframeRequest(
                        crate::screen::core::wire_control::KeyframeRequest {
                            reason: crate::screen::core::wire_control::KeyframeReason::Reset,
                            gop_id: Some(session.latest_gop.load(Ordering::SeqCst)),
                        },
                    ));
                }
            }
            Err(error) => {
                finish(session, "invalid_family", Some(error.to_string()));
                session.shut();
            }
            // The first state, or one without a new layout.
            Ok(false) => {
                layout::release(session, sink, encoder);
            }
        }
        return;
    }
    match frame {
        HostFrame::State(report) => {
            if let Some(stream) = &report.stream {
                *encoder = (stream.encoder.clone(), stream.hardware);
            }
            let fields = json!({ "state": report.state.key(), "reason": report.reason });
            emit(id, "state", fields);
        }
        HostFrame::Windows(list) => {
            let list = serde_json::to_value(&list).unwrap_or(Value::Null);
            emit(id, "windows", camel(list));
        }
        HostFrame::IconReply(response) => session
            .icons
            .deliver(&format!("session:{}", session.id), response),
        HostFrame::Stats(stats) => {
            let runs = super::delivery::host_runs_delivery(&stats);
            session.delivery.store(runs, Ordering::SeqCst);
            emit(id, "stats", stats_fields(&stats, session.rtt_ms()));
        }
        HostFrame::VisibilityAck(ack) => emit(
            id,
            "visibilityAck",
            json!({
                "geometryGeneration": ack.geometry_generation, "minFrameId": ack.min_frame_id,
            }),
        ),
        HostFrame::ControlState(state) => {
            let holder = state.holder.map(|holder| {
                if holder.device_id == own {
                    "viewer"
                } else {
                    "other"
                }
            });
            let blocked = state
                .blocked
                .and_then(|block| serde_json::to_value(block).ok());
            // E2: the host held input back without applying it; `null`
            // while nothing is held (and from a host without the field).
            let held = state.held.and_then(|held| serde_json::to_value(held).ok());
            let fields = json!({ "holder": holder, "blocked": blocked, "held": held });
            emit(id, "controlState", fields);
        }
        HostFrame::Error(error) => {
            let fields = json!({ "code": error.code, "detail": error.detail });
            emit(id, "error", fields);
        }
        HostFrame::Pong(pong) => session.note_pong(&pong, now_us()),
        HostFrame::CursorShape(shape) => emit(id, "cursorShape", session.cursor.shape(&shape)),
        HostFrame::CursorPosition(position) => {
            if let Some(shape) = session.cursor.repeat() {
                emit(id, "cursorShape", shape);
            }
            emit(
                id,
                "cursorPosition",
                cursor_events::position_fields(&position),
            );
        }
        HostFrame::Families(_)
        | HostFrame::FamilySnapshot(_)
        | HostFrame::FamilyOperation(_)
        | HostFrame::FamilyInput(_) => {}
    }
}
