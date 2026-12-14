//! Regression tests for Windows desktop-viewer hangs (`AppHangB1` on v0.5.226):
//! M-W1 lock hierarchy (`Shared::info` leaf lock vs `presentation`/`resume`),
//! M-W2 non-blocking decode-thread IPC queueing (`Outgoing::Passthrough`),
//! M-W3 Direct3D 11 held-flag hygiene and session clear/detach lifecycle, and
//! M-W4 suppressing redundant 60–120 Hz GUI wakes on steady-state direct frames.
use std::io;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use super::screen_decode_thread::DecodeState;
use super::screen_direct::{deliver, DeliverOutcome, DirectPresenter, DirectView, HeldShow};
use super::screen_pool::full_request;
use super::screen_session::{Backend, Shared, StreamLink, ViewerSession};
use super::screen_view_widget::ViewWidget;
use super::screen_viewer_fake::{hello, target, wait_for, DISPLAY};
use super::screen_viewer_view::ViewState;
use crate::daemon::StreamEvent;
use crate::screen::core::decoded_frame::DecodedFrame;
use crate::screen::core::frame_budget::{FrameCapabilities, FrameContract};
use crate::screen::core::gpu_picture::GpuPicture;
use crate::screen::core::host_backend::ScreenDecoder;
use crate::screen::core::negotiate::CodecKind;
use crate::screen::core::pixel_convert::{BgraImage, FrameSize};
use crate::screen::core::rate_control::PathKind;
use crate::screen::core::session_state::SessionState;
use crate::screen::core::visibility::{ViewerVisibility, VisibilityState};
use crate::screen::core::wire_binary::{FrameRecord, GopHeader, StreamKind, FLAG_KEYFRAME};
use crate::screen::core::wire_control::{HostFrame, HostStats, StateReport, ViewerFrame};
use crate::share::access_grant::CapabilityDecision;

#[derive(Default)]
struct FakePresenterState {
    shown_owner: Option<(usize, FrameSize)>,
    held_owner: Option<(usize, FrameSize)>,
    cleared: Vec<usize>,
    show_held_calls: usize,
    present_calls: usize,
    waiting_surface: bool,
    fail_next: bool,
}

#[derive(Default)]
struct FakeDirectPresenter {
    state: Mutex<FakePresenterState>,
    active: AtomicBool,
    failed: AtomicBool,
}

impl FakeDirectPresenter {
    fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }
    fn present_calls(&self) -> usize {
        self.state.lock().unwrap().present_calls
    }
    fn show_held_calls(&self) -> usize {
        self.state.lock().unwrap().show_held_calls
    }
}

impl DirectPresenter for FakeDirectPresenter {
    fn present(&self, picture: GpuPicture, owner: usize) -> io::Result<bool> {
        let mut s = self.state.lock().unwrap();
        if s.fail_next {
            self.failed.store(true, Ordering::Release);
            self.active.store(false, Ordering::Release);
            return Err(io::Error::other("simulated direct present failure"));
        }
        if s.waiting_surface {
            s.held_owner = Some((owner, picture.size));
            return Ok(false);
        }
        s.present_calls += 1;
        s.held_owner = None;
        s.shown_owner = Some((owner, picture.size));
        self.active.store(true, Ordering::Release);
        Ok(true)
    }

    fn hold(&self, picture: GpuPicture, owner: usize) {
        self.state.lock().unwrap().held_owner = Some((owner, picture.size));
    }

    fn show_held(&self, owner: usize) -> io::Result<HeldShow> {
        let mut s = self.state.lock().unwrap();
        s.show_held_calls += 1;
        if s.held_owner.is_none_or(|(of, _)| of != owner) {
            return Ok(HeldShow::Empty);
        }
        if s.waiting_surface {
            return Ok(HeldShow::WaitingSurface);
        }
        let Some((of, size)) = s.held_owner.take() else {
            return Ok(HeldShow::Empty);
        };
        s.shown_owner = Some((of, size));
        self.active.store(true, Ordering::Release);
        Ok(HeldShow::Shown)
    }

    fn clear_owner(&self, owner: usize) {
        let mut s = self.state.lock().unwrap();
        s.cleared.push(owner);
        if s.shown_owner.is_some_and(|(of, _)| of == owner) {
            s.shown_owner = None;
        }
        if s.held_owner.is_some_and(|(of, _)| of == owner) {
            s.held_owner = None;
        }
    }

    fn picture_size(&self) -> Option<FrameSize> {
        let s = self.state.lock().unwrap();
        s.shown_owner.or(s.held_owner).map(|(_, size)| size)
    }
    fn active(&self) -> bool {
        self.active.load(Ordering::Acquire)
    }
    fn set_active(&self, on: bool) {
        self.active.store(on, Ordering::Release);
    }
    fn failed(&self) -> bool {
        self.failed.load(Ordering::Acquire)
    }
}

struct FakeGpuDecoder {
    size: FrameSize,
    gpu: bool,
    decoded: Option<DecodedFrame>,
    picture: BgraImage,
    gpu_picture: Option<GpuPicture>,
}

impl FakeGpuDecoder {
    fn new(size: FrameSize) -> Self {
        Self {
            size,
            gpu: false,
            decoded: None,
            picture: BgraImage::new(size).unwrap(),
            gpu_picture: None,
        }
    }
}

impl ScreenDecoder for FakeGpuDecoder {
    fn name(&self) -> String {
        "FFmpeg h264 [D3D11VA]".into()
    }
    fn decode(&mut self, record: &FrameRecord) -> io::Result<bool> {
        self.decoded = Some(DecodedFrame::from_record(record));
        if self.gpu {
            self.gpu_picture = Some(GpuPicture {
                size: self.size,
                surface: Box::new(self.size),
            });
        }
        Ok(true)
    }
    fn decoded_frame(&self) -> Option<DecodedFrame> {
        self.decoded
    }
    fn picture(&self) -> &BgraImage {
        &self.picture
    }
    fn prefer_gpu(&mut self, on: bool) {
        self.gpu = on;
    }
    fn take_gpu_picture(&mut self) -> Option<GpuPicture> {
        self.gpu_picture.take()
    }
}

fn gpu_picture(width: u32, height: u32) -> GpuPicture {
    let size = FrameSize::new(width, height);
    GpuPicture {
        size,
        surface: Box::new(size),
    }
}

fn modern_contract() -> FrameContract {
    let caps = FrameCapabilities::resources(FrameSize::new(4096, 4096));
    FrameContract::negotiate(Some(caps), Some(caps))
        .unwrap()
        .unwrap()
}

fn modern_accepted() -> StreamEvent {
    let mut accepted = hello(CapabilityDecision::Allow);
    accepted.frame_contract = Some(modern_contract());
    StreamEvent::Accepted {
        hello: accepted,
        path: "direct".into(),
        rate_ceiling: Default::default(),
        set_decoders: false,
    }
}

fn streaming_event() -> StreamEvent {
    StreamEvent::Host(HostFrame::State(StateReport {
        state: SessionState::Streaming,
        reason: None,
        stream: None,
    }))
}

fn rec(gop_id: u64, w: u32, h: u32, frame_id: u64, keyframe: bool) -> StreamEvent {
    StreamEvent::Record {
        header: GopHeader {
            gop_id,
            kind: StreamKind::Video,
            codec: CodecKind::H264,
            profile: None,
            size: FrameSize::new(w, h),
            frame_contract: Some(modern_contract()),
            family_layout_revision: None,
        },
        record: FrameRecord {
            frame_id,
            capture_ts_us: frame_id * 16_000,
            flags: if keyframe { FLAG_KEYFRAME } else { 0 },
            payload: vec![1, 2, 3, 4],
        },
    }
}

/// M-W1 (RC-W1): `ViewState::status_text` with `control_on = true` never
/// deadlocks against concurrent decode-thread `can_present`/`decide`/`presented`.
#[test]
fn screen_task_viewer_status_text_and_presented_do_not_deadlock() {
    let shared = Shared::new(false, 0);
    shared.update(|info| {
        info.state = SessionState::Streaming;
        info.hello = Some(hello(CapabilityDecision::Allow));
    });
    let session = ViewerSession::fixture(shared.clone());
    let mut view = ViewState::with_session(target(), session, DISPLAY, false);
    view.control_on = true;

    let (done_tx, done_rx) = mpsc::channel();
    let worker_shared = shared.clone();
    let worker = std::thread::spawn(move || {
        for i in 1..=600u64 {
            let frame = worker_shared.begin_frame(1, i);
            let _ = worker_shared.can_present(&frame);
            let _ = worker_shared.decide(&frame);
            let _ = worker_shared.presented_outcome(frame, || true);
            worker_shared.update(|info| info.pictures = i);
        }
        let _ = done_tx.send(());
    });

    let started = Instant::now();
    for _ in 0..600 {
        let _ = view.status_text();
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "status_text stalled against decode-thread presentation locks"
        );
    }
    done_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("worker thread deadlocked against ViewState::status_text");
    worker.join().unwrap();
}

/// M-W2 (RC-W2): a stalled IPC `StreamLink.send` cannot stall the decode
/// thread, direct presentation, `can_present`, or `ViewerSession::input_ready`.
#[test]
fn screen_task_viewer_decode_thread_never_blocks_on_stalled_ipc_send() {
    let (event_tx, event_rx) = mpsc::channel::<StreamEvent>();
    let event_rx = Mutex::new(Some(event_rx));
    let (gate_tx, gate_rx) = mpsc::channel::<()>();
    let gate_rx = Arc::new(Mutex::new(Some(gate_rx)));
    let sent = Arc::new(Mutex::new(Vec::<ViewerFrame>::new()));
    let sent_log = sent.clone();
    let blocked_hit = Arc::new(AtomicBool::new(false));
    let blocked_flag = blocked_hit.clone();
    let presenter = FakeDirectPresenter::new();
    let attach = presenter.clone();

    let backend = Backend {
        open: Arc::new(move |_peer, _req, shared| {
            shared.direct.set(Some(attach.clone()));
            shared.direct.set_target_visible(true);
            let rx = event_rx.lock().unwrap().take().unwrap();
            let (gate, log, hit) = (gate_rx.clone(), sent_log.clone(), blocked_flag.clone());
            Ok(StreamLink {
                memory: None,
                next: Box::new(move || {
                    rx.recv()
                        .map_err(|_| io::Error::new(io::ErrorKind::UnexpectedEof, "eof"))
                }),
                send: Arc::new(move |frame: &ViewerFrame| {
                    if matches!(frame, ViewerFrame::Presented { .. })
                        && !hit.swap(true, Ordering::AcqRel)
                    {
                        if let Some(rx) = gate.lock().unwrap().take() {
                            let _ = rx.recv();
                        }
                    }
                    log.lock().unwrap().push(frame.clone());
                    Ok(())
                }),
                close: Arc::new(|| Ok(())),
            })
        }),
        decoder: Arc::new(|header| Ok(Box::new(FakeGpuDecoder::new(header.size)))),
        probe: Arc::new(|_| Err("unused".into())),
        wake: Arc::new(|| {}),
        offers: Vec::new(),
    };

    let request = full_request(&[], None, DISPLAY, true);
    let session = ViewerSession::open(&backend, target(), request, false, false, 0);
    event_tx.send(modern_accepted()).unwrap();
    event_tx.send(streaming_event()).unwrap();
    wait_for("session accepted", || session.info().accepted == 1);

    for id in 1..=3u64 {
        event_tx.send(rec(1, 1080, 2400, id, id == 1)).unwrap();
    }
    wait_for("all 3 direct frames presented despite stalled IPC", || {
        presenter.present_calls() == 3
    });
    wait_for("sender thread reached stalled IPC write", || {
        blocked_hit.load(Ordering::Acquire)
    });
    assert!(session.input_ready());
    let mut view = ViewState::with_session(target(), session, DISPLAY, false);
    view.control_on = true;
    let _ = view.status_text();

    let _ = gate_tx.send(());
    wait_for("all 3 Presented receipts flushed in FIFO order", || {
        let ids: Vec<u64> = sent
            .lock()
            .unwrap()
            .iter()
            .filter_map(|f| match f {
                ViewerFrame::Presented { frame_id, .. } => Some(*frame_id),
                _ => None,
            })
            .collect();
        ids == vec![1, 2, 3]
    });
    drop(event_tx);
    view.end_session();
}

/// M-W3 (RC-W3/RC-W4): delivering a live frame clears `has_held` so steady-state
/// GUI frames skip `show_held`; `HeldShow::Empty` discards stale stamps;
/// `source_changed` keeps the slot attached while `detach_session` detaches it.
#[test]
fn screen_task_viewer_direct_detach_clears_owner_and_avoids_held_poisoning() {
    let shared = Shared::new(false, 0);
    shared.update(|info| info.state = SessionState::Streaming);
    let presenter = FakeDirectPresenter::new();
    shared.direct.set(Some(presenter.clone()));
    let session = ViewerSession::fixture(shared.clone());
    let view = DirectView::default();
    let send = |_: &ViewerFrame| Ok(());

    let f1 = shared.begin_frame(1, 1);
    assert_eq!(
        deliver(&shared, &send, gpu_picture(1080, 2400), f1),
        DeliverOutcome::Held
    );
    assert!(shared.direct.has_held_flag());

    shared.direct.set_target_visible(true);
    let f2 = shared.begin_frame(1, 2);
    assert_eq!(
        deliver(&shared, &send, gpu_picture(1080, 2400), f2),
        DeliverOutcome::Presented { wake_gui: true }
    );
    assert!(!shared.direct.has_held_flag());
    view.show_held(&session, presenter.as_ref());
    assert_eq!(presenter.show_held_calls(), 0);

    shared.direct.set_target_visible(false);
    let f3 = shared.begin_frame(1, 3);
    assert_eq!(
        deliver(&shared, &send, gpu_picture(1080, 2400), f3),
        DeliverOutcome::Held
    );
    presenter.state.lock().unwrap().held_owner = None;
    shared.direct.set_target_visible(true);
    view.show_held(&session, presenter.as_ref());
    assert_eq!(presenter.show_held_calls(), 1);
    assert!(!shared.direct.has_held_flag());

    let mut widget = ViewWidget::new(false);
    widget.source_changed(&session);
    assert!(shared.direct.wanted());
    assert!(!presenter.active());
    assert!(presenter.state.lock().unwrap().shown_owner.is_none());
    assert!(!presenter.state.lock().unwrap().cleared.is_empty());

    widget.detach_session(&session);
    assert!(!shared.direct.wanted());
}

/// M-W4 (RC-W5a): steady-state Direct3D 11 frames suppress redundant GUI wakes,
/// while first frame, input_ready unlock, size changes, held/fallback, and
/// non-record events always wake immediately.
#[test]
fn screen_task_viewer_direct_steady_frame_suppresses_redundant_wake() {
    let shared = Shared::new(false, 0);
    let presenter = FakeDirectPresenter::new();
    shared.direct.set(Some(presenter.clone()));
    shared.direct.set_target_visible(true);
    let session = ViewerSession::fixture(shared.clone());
    let send_count = Arc::new(AtomicUsize::new(0));
    let sent = send_count.clone();
    let mut state = DecodeState::new(
        shared.clone(),
        Arc::new(|header| Ok(Box::new(FakeGpuDecoder::new(header.size)))),
        Arc::new(move |_| {
            sent.fetch_add(1, Ordering::Relaxed);
            Ok(())
        }),
        false,
    );

    state.on_event(modern_accepted());
    assert!(state.take_wake());
    state.on_event(streaming_event());
    assert!(state.take_wake());

    session.set_visibility(ViewerVisibility {
        geometry_generation: 0,
        state: VisibilityState::Visible,
        minimized: false,
        rects: Vec::new(),
        picture: Some(FrameSize::new(1080, 2400)),
    });
    shared.visibility_ack(1, 1);

    state.on_event(rec(1, 1080, 2400, 1, true));
    assert!(state.take_wake());
    assert!(session.input_ready());

    for id in [2, 3] {
        state.on_event(rec(1, 1080, 2400, id, false));
        assert!(!state.take_wake());
    }

    state.on_event(rec(2, 2400, 1080, 4, true));
    assert!(state.take_wake());
    state.on_event(rec(2, 2400, 1080, 5, false));
    assert!(!state.take_wake());

    state.on_event(StreamEvent::Host(HostFrame::Stats(HostStats {
        fps: 60,
        sent_kbps: 5000,
        target_kbps: 8000,
        dropped_before_encode: 0,
        keyframes: 2,
        stream_resets: 0,
        unacked_bytes: 0,
        path: PathKind::Direct,
        frame_timing: None,
        chain: None,
        stations: None,
    })));
    assert!(state.take_wake());

    shared.direct.set_target_visible(false);
    state.on_event(rec(2, 2400, 1080, 6, false));
    assert!(state.take_wake());

    shared.direct.set_target_visible(true);
    presenter.state.lock().unwrap().fail_next = true;
    state.on_event(rec(2, 2400, 1080, 7, false));
    assert!(state.take_wake());
    assert!(send_count.load(Ordering::Relaxed) >= 5);
}
