//! The running part of one host session (SCR-M2, decisions C3, C5): after
//! `HELLO_OK` the session loop takes the viewer's control frames from a
//! reader task, lets the pipeline produce pictures at the agreed rate, sends
//! the overlay pointer on when its source reports it (P6), reports `STATE`,
//! `STATS` once a second and watches the stop signal of the registry. Input
//! passes only while this session holds the control; a released control lets
//! go of every pressed key and button. At the end the viewer gets the
//! `ERROR` (if any) and `STATE` `ended` with the reason, the access log gets
//! `session_ended` (reason, duration, bytes) and the connection closes.
use std::io;
use std::time::{Duration, Instant};

use iroh::endpoint::{Connection, ConnectionError, RecvStream, SendStream, VarInt};
use tokio::sync::mpsc;

use super::{HostContext, CLOSE_GRACE};
use crate::screen::core::authorize::log_event;
use crate::screen::core::control_sender;
use crate::screen::core::gop_stream::now_us;
use crate::screen::core::host_metadata::{self, Fallback, Requests as MetadataRequests};
use crate::screen::core::host_pipeline::{
    Pipeline, PipelineActor, PipelineError, Produced, WorkCompletion,
};
use crate::screen::core::input_model::{InputEvent, PressedInputs};
use crate::screen::core::registry::SessionHandle;
use crate::screen::core::session_state::{EndReason, SessionState};
use crate::screen::core::wire_binary::StreamKind;
use crate::screen::core::wire_control::{
    recv_viewer_frame, ControlAction, ControlState, HostFrame, Pong, ScreenWireError, SetMode,
    StateReport, StreamInfo, StreamMode, ViewerFrame,
};
use crate::screen::core::wire_hello::{ScreenErrorCode, SessionMode};
use crate::share::relation_proof::ProvenPrincipal;

#[path = "host_session_clock.rs"]
mod clock;
#[path = "host_session_control.rs"]
mod control;
#[path = "host_family.rs"]
mod family;
#[path = "host_input_release.rs"]
mod input_release;
#[path = "host_session_send.rs"]
mod send;
#[path = "host_session_video.rs"]
mod video_frames;
#[path = "host_visibility.rs"]
mod visibility;

/// A viewer that sends nothing (not even `PING`) this long has gone.
const VIEWER_SILENCE: Duration = Duration::from_secs(15);
/// Code of the connection close after a session.
const SESSION_CLOSE: VarInt = VarInt::from_u32(0);
/// Viewer frames queued ahead of the session loop.
const FRAME_QUEUE: usize = 64;

/// Reads the viewer's control frames into the session's queue.
async fn read_viewer_frames(mut recv: RecvStream, frames: mpsc::Sender<io::Result<ViewerFrame>>) {
    loop {
        let frame = recv_viewer_frame(&mut recv).await;
        let failed = frame.is_err();
        if frames.send(frame).await.is_err() || failed {
            return;
        }
    }
}

/// One session after `HELLO_OK`.
pub(super) struct Session<'a> {
    context: &'a HostContext,
    connection: &'a Connection,
    send: SendStream,
    handle: SessionHandle,
    principal: &'a ProvenPrincipal,
    mode: SessionMode,
    pipeline: PipelineActor,
    pressed: PressedInputs,
    input_release: Option<
        tokio::task::JoinHandle<Result<(), crate::screen::core::wire_control::ControlBlock>>,
    >,
    release_blocked: Option<crate::screen::core::wire_control::ControlBlock>,
    /// Failed releases and the block the viewer heard (`InputHealth`).
    health: input_release::InputHealth,
    state: SessionState,
    reported_stream: Option<StreamInfo>,
    started: Instant,
    visibility_supported: bool,
    visibility_generation: u64,
    visibility_ack_pending: bool,
    visible: bool,
    input_floor: Option<u64>,
    observed_reference_floor: u64,
    icons_supported: bool,
    metadata: MetadataRequests,
    family: family::FamilyState,
    cursor: control::CursorLink,
    /// Large control frames held back for the byte budget (Codex 6/8).
    outbox: send::Outbox,
    /// „Übertragung“ and the bandwidth probe (`bandwidth_probe.rs`).
    pub(super) line: crate::screen::core::bandwidth_probe::LineLink,
    /// The picture datagrams under „UDP“ (`video_transport.rs`).
    pub(super) video: crate::screen::core::video_transport::video_host::VideoHost,
}

/// How a session ended: the reason and the `ERROR` the viewer gets first.
type Ending = (EndReason, Option<ScreenWireError>);

/// The ending of a session whose connection was lost.
const LOST: Ending = (EndReason::ConnectionLost, None);

impl<'a> Session<'a> {
    pub(super) fn new(
        context: &'a HostContext,
        connection: &'a Connection,
        send: SendStream,
        handle: SessionHandle,
        principal: &'a ProvenPrincipal,
        mode: SessionMode,
        pipeline: Pipeline,
        visibility_supported: bool,
        icons_supported: bool,
        families_supported: bool,
        family_source: Option<String>,
    ) -> Self {
        let outbox = send::Outbox::new(pipeline.shared_budget(), pipeline.user_ceiling_bps());
        let pipeline = PipelineActor::new(pipeline, connection.clone());
        let observed_reference_floor = pipeline.reference_floor();
        Self {
            context,
            connection,
            send,
            handle,
            principal,
            mode,
            pipeline,
            pressed: PressedInputs::default(),
            input_release: None,
            release_blocked: None,
            health: Default::default(),
            state: SessionState::Starting,
            reported_stream: None,
            started: Instant::now(),
            visibility_supported,
            visibility_generation: 0,
            visibility_ack_pending: false,
            visible: true,
            input_floor: None,
            observed_reference_floor,
            icons_supported,
            metadata: MetadataRequests::new(FRAME_QUEUE),
            family: family::FamilyState::new(families_supported, family_source),
            cursor: Default::default(),
            outbox,
            line: Default::default(),
            video: Default::default(),
        }
    }

    /// Runs the session until it ends; `max_fps` paces the capture ticks.
    pub(super) async fn run(mut self, recv: RecvStream, max_fps: u32) {
        let (frames_tx, mut frames) = mpsc::channel(FRAME_QUEUE);
        let reader = tokio::spawn(read_viewer_frames(recv, frames_tx));
        if self.family.selected.is_some() && self.family_snapshot(true).await.is_err() {
            reader.abort();
            self.finish((EndReason::Failed, None)).await;
            return;
        }
        let mut stop = self.handle.stop_signal();
        let mut capture = clock::SessionClock::start(max_fps);
        let mut second = tokio::time::interval(Duration::from_secs(1));
        let mut heard = crate::share::route_protocol::active_now();
        // A capture tick that found the previous picture operation still
        // running is made up as soon as it ends, not one tick later (that
        // halved the rate of every operation longer than one tick).
        let mut missed_tick = false;
        let ending: Ending = loop {
            let input_busy = self.health.injecting.is_some() || self.input_release.is_some();
            tokio::select! {
                changed = stop.changed() => {
                    let signalled = *stop.borrow();
                    if changed.is_err() || signalled.is_some() {
                        break (signalled.unwrap_or(EndReason::HostShutdown), None);
                    }
                }
                _ = self.connection.closed() => break (closed_reason(self.connection), None),
                // A full metadata queue answers new requests itself
                // (`push_metadata`, round 9 F9): the frames are always read.
                frame = frames.recv() => match frame {
                    None => break (EndReason::ViewerClosed, None),
                    Some(Err(_)) => break (closed_reason(self.connection), None),
                    Some(Ok(frame)) => {
                        heard = crate::share::route_protocol::active_now();
                        if self.on_frame(frame).await.is_err() {
                            break self.unwritable();
                        }
                        // An acknowledgement freed the queue a refused credit waited for.
                        if self.pipeline.credit_freed() {
                            if let Some(ending) = self.produce_with(true).await {
                                break ending;
                            }
                        }
                    }
                },
                // A full outbox holds the metadata answers back (round 8,
                // Codex 8/5): no answer goes without the budget's credit.
                (fallback, result) = self.metadata.next(), if !self.outbox.full() => {
                    if self.metadata_reply(fallback, result).await.is_err() {
                        let signalled = *stop.borrow();
                        break signalled.map_or_else(|| self.unwritable(), |reason| (reason, None));
                    }
                    self.metadata.advance(self.context, self.principal);
                }
                // Hidden viewer: no capture tick, unless an acknowledgement or release waits.
                _ = capture.tick(), if self.visible || self.visibility_ack_pending || input_busy => {
                    let started = self.pipeline.work_started();
                    if let Some(ending) = self.produce().await {
                        break ending;
                    }
                    // The carriers' frames, `VIDEO_TAIL` of a still screen.
                    if self.video_frames().await.is_err() {
                        break self.unwritable();
                    }
                    let after = self.pipeline.work_started();
                    missed_tick = clock::tick_missed(started, after, self.pipeline.working());
                }
                // Held-back control frames go as the byte budget allows (Codex 6/8).
                _ = self.outbox.ready(), if self.outbox.waiting() => {
                    if self.flush_outbox().await.is_err() {
                        break self.unwritable();
                    }
                }
                _ = self.cursor.changed() => {
                    if self.poll_cursor().await.is_err() {
                        break self.unwritable();
                    }
                }
                done = control::inject::wait_input_work(&mut self.health.injecting, &mut self.input_release), if input_busy => {
                    if self.finish_input_work(done).await.is_err() {
                        break self.unwritable();
                    }
                }
                _ = self.pipeline.finished(), if missed_tick || self.pipeline.chained() => {
                    missed_tick = false;
                    let chained = self.pipeline.self_paced();
                    if let Some(ending) = self.produce_with(chained).await {
                        break ending;
                    }
                }
                _ = second.tick() => {
                    if crate::share::route_protocol::active_now().saturating_duration_since(heard) > VIEWER_SILENCE {
                        break LOST;
                    }
                    // A hidden viewer shows neither statistics nor family changes: no frame
                    // every second that wakes its device (its pings keep the check above fed).
                    if self.visible && self.second().await.is_err() {
                        break self.unwritable();
                    }
                }
            }
        };
        reader.abort();
        self.finish(ending).await;
    }

    async fn report(&mut self, state: SessionState, reason: Option<&str>) -> io::Result<()> {
        let stream = self.pipeline.stream_info();
        if self.state == state && reason.is_none() && self.reported_stream == stream {
            return Ok(());
        }
        self.state = state;
        self.reported_stream = stream.clone();
        self.handle.update(|view| {
            view.state = state;
            if let Some(stream) = &stream {
                view.set_stream(stream);
            }
        });
        let report = StateReport {
            state,
            reason: reason.map(str::to_string),
            stream,
        };
        self.frame(HostFrame::State(report)).await
    }

    async fn produce(&mut self) -> Option<Ending> {
        self.produce_with(false).await
    }

    /// One turn of the picture side; `chained` starts the next operation of
    /// a self-paced stage only when its credit is free (`begin_chained`).
    async fn produce_with(&mut self, chained: bool) -> Option<Ending> {
        self.poll_input_release();
        if self.settle_input_on_tick().await.is_err() {
            return Some(self.unwritable());
        }
        if let Some(applied) = self.pipeline.poll_capture_active() {
            if let Err(error) = applied {
                return Some((
                    EndReason::Failed,
                    Some(ScreenWireError::new(
                        ScreenErrorCode::CaptureFailed,
                        Some(error.to_string()),
                    )),
                ));
            }
            if self.visibility_ack_pending {
                self.visibility_ack_pending = false;
                let floor = self.pipeline.visibility_floor();
                self.input_floor = Some(floor);
                let ack = crate::screen::core::visibility::VisibilityAck {
                    geometry_generation: self.visibility_generation,
                    min_frame_id: floor,
                };
                if self.frame(HostFrame::VisibilityAck(ack)).await.is_err() {
                    return Some(self.unwritable());
                }
                if !self.visible
                    && self
                        .report(SessionState::ViewerHidden, Some("viewer_hidden"))
                        .await
                        .is_err()
                {
                    return Some(self.unwritable());
                }
            }
        }
        if self.visibility_ack_pending {
            return None;
        }
        if !self.visible {
            return None;
        }
        let completion = self.pipeline.take_completion();
        let completed = completion.is_some();
        self.refresh_input_reference();
        let next = match completion {
            None => None,
            Some(WorkCompletion::Snapshot(result)) => {
                if let Err(failure) = result {
                    if self
                        .error(failure.code, failure.error.to_string())
                        .await
                        .is_err()
                    {
                        return Some(self.unwritable());
                    }
                }
                None
            }
            Some(WorkCompletion::Tick(produced)) => match produced {
                Ok(Produced::Sent) => Some(SessionState::Streaming),
                Ok(Produced::Paused(state)) => Some(state),
                Ok(Produced::Idle | Produced::Dropped | Produced::Reset) => None,
                Ok(Produced::Closed) => return Some((closed_reason(self.connection), None)),
                Err(failure) => return Some(self.failed(failure)),
            },
        };
        if completed && self.family.selected.is_some() {
            if let Err(error) = self.family_snapshot(false).await {
                return Some((
                    EndReason::Failed,
                    Some(ScreenWireError::new(
                        ScreenErrorCode::CaptureFailed,
                        Some(error.to_string()),
                    )),
                ));
            }
        }
        let begun = if chained {
            self.pipeline.begin_chained()
        } else {
            self.pipeline.begin_tick()
        };
        if let Err(failure) = begun {
            return Some((
                EndReason::Failed,
                Some(ScreenWireError::new(
                    failure.code,
                    Some(failure.error.to_string()),
                )),
            ));
        }
        let notice = self.pipeline.take_fallback_notice();
        if next.is_some() || notice.is_some() {
            self.report(next.unwrap_or(self.state), notice.as_deref())
                .await
                .err()
                .map(|_| self.unwritable())
        } else {
            None
        }
    }

    /// The ending of a session whose picture side failed. A capture that
    /// stopped because its right is gone did not fail: a rights change or the
    /// expiry timer may have signalled the stop already (its reason counts),
    /// and a grant whose end has come ends as `GrantExpired` even when the
    /// capture noticed that first (the timer of the node wakes up to a second
    /// after the end, the capture check at the end itself).
    fn failed(&self, failure: PipelineError) -> Ending {
        if crate::screen::core::session_state::is_session_changed(&failure.error) {
            return (EndReason::SessionChanged, None);
        }
        if failure.error.kind() == io::ErrorKind::PermissionDenied {
            if let Some(reason) = *self.handle.stop_signal().borrow() {
                return (reason, None);
            }
            let now = crate::share::core_now_secs();
            if self.context.authority.grant_ended(self.principal, now) {
                return (EndReason::GrantExpired, None);
            }
        }
        (
            EndReason::Failed,
            Some(ScreenWireError::new(
                failure.code,
                Some(failure.error.to_string()),
            )),
        )
    }

    /// The ending of a session whose viewer could not be written to. A viewer
    /// that closes its session closes the connection, and a write racing that
    /// close fails: the session then ended because the viewer closed it, not
    /// because the connection was lost.
    fn unwritable(&self) -> Ending {
        match self.connection.close_reason() {
            Some(ConnectionError::ApplicationClosed(_)) => (EndReason::ViewerClosed, None),
            _ => LOST,
        }
    }

    async fn finish(mut self, (reason, error): Ending) {
        self.metadata.cancel();
        self.pipeline.cancel();
        self.end_control().await;
        // Codex 11/15: the close reason (key, error code and detail) reaches
        // a viewer the last frames did not (`EndReason::from_close_detail`).
        let close = reason.close_text(
            error
                .as_ref()
                .map(|error| (error.code.as_str(), error.detail.as_deref())),
        );
        let last = async {
            // Round 11: a viewer that takes parts hears the reason first,
            // between the parts of a large frame still running; the rest of
            // that frame follows within the grace or is dropped.
            let parts = self.control_parts();
            if !parts {
                self.end_outbox().await?;
            }
            if let Some(error) = error {
                self.frame(HostFrame::Error(error)).await?;
            }
            self.report(SessionState::Ended, Some(reason.key())).await?;
            if parts {
                self.end_outbox().await?;
            }
            Ok::<(), io::Error>(())
        };
        // Round 10: a farewell that did not go whole (a half large frame, a
        // stop during a metadata reply, the grace ran out) leaves the stream
        // unfinished; the connection's close reason names the end instead.
        let said = matches!(tokio::time::timeout(CLOSE_GRACE, last).await, Ok(Ok(())));
        if said {
            let _ = self.send.finish();
        }
        let bytes = self.pipeline.totals().bytes;
        let seconds = self.started.elapsed().as_secs();
        let text = format!("{}; {seconds} s; {bytes} bytes", reason.key());
        let audit = self.context.audit;
        log_event(
            audit,
            self.principal,
            self.mode,
            "session_ended",
            None,
            Some(&text),
        );
        if said && reason != EndReason::ViewerClosed {
            let _ = tokio::time::timeout(CLOSE_GRACE, self.connection.closed()).await;
        }
        self.connection.close(SESSION_CLOSE, close.as_bytes());
    }
}

/// Why the viewer's stream failed: it closed the connection, or it was lost.
fn closed_reason(connection: &Connection) -> EndReason {
    match connection.close_reason() {
        Some(ConnectionError::ApplicationClosed(_)) | None => EndReason::ViewerClosed,
        Some(_) => EndReason::ConnectionLost,
    }
}

#[cfg(test)]
#[path = "screen_metadata_runtime_task_tests.rs"]
mod metadata_runtime_tests;
