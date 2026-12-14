//! One owned picture operation, coalesced control state, bounded receipt metadata.
use super::*;
use crate::screen::core::wire_control::{FrameAck, HostStats};
use std::collections::VecDeque;
use std::future::Future;

pub enum WorkCompletion {
    Tick(Result<Produced, PipelineError>),
    Snapshot(Result<(), PipelineError>),
}
enum Receipt {
    /// With its arrival time: it may wait for a running picture operation.
    Ack(FrameAck, u64),
    Presented(u64, u64),
}
#[derive(Default)]
struct Pending {
    source: Option<Box<dyn ScreenSource>>,
    mode: Option<QualityMode>,
    visible: Option<Option<crate::screen::core::visibility::VisibleArea>>,
    active: Option<bool>,
    invalidate: bool,
    rebind: bool, // a new input reference (`Pipeline::rebind_input`)
    keyframe: bool,
    second: bool,
    /// `RATE_CEILING` while the picture operation runs (B-09).
    ceiling: Option<Option<u64>>,
    /// `SET_DECODERS` while the picture operation runs (P1).
    decoders: Option<crate::screen::core::set_decoders::SetDecoders>,
    decoders_at: Option<std::time::Instant>,
    snapshot: Option<Option<FrameSize>>,
    /// The capture state is reported once more (`retarget_visible_rects`).
    confirm: bool,
    /// The source takes this size itself (`expect_source_size`).
    expect: Option<FrameSize>,
    /// A key frame inside the open group (`request_keyframe`).
    refresh: bool,
    /// A family's new layout (`rebind_reference`): a key frame inside the
    /// open group when it carries this layout, else in a new group.
    layout_keyframe: Option<u64>,
    /// A changed visible area (`retarget_visible_rects`): a key frame only
    /// where the running reference lacks pixels (`visible_needs_keyframe`).
    visible_refresh: bool,
    /// Control stream bytes written while a picture operation runs.
    control_bytes: u64,
    /// The newest `PRESENTED` while a picture operation runs, and when.
    presented: Option<(u64, u64)>,
    /// A new route: the stream starts anew, the encoder stays (Codex 5/9).
    route_reset: bool,
    /// A visibility acknowledgement's floor (`visibility_floor`).
    forget_below: Option<u64>,
    receipts: VecDeque<Receipt>,
    /// „Übertragung“ and a measured rate while a picture operation runs.
    line: line::LinePending,
}
struct Facts {
    next: u64,
    /// The newest picture group opened (`Pipeline::newest_gop`), and the
    /// lowest group a key frame already asked for may not answer (round 12).
    gop: u64,
    answered_below: u64,
    floor: u64,
    reference: u64,
    source_generation: u64,
    presentation: bool,
    ready: bool,
    keyframe: bool,
    stream: Option<StreamInfo>,
    totals: Totals,
    stats: HostStats,
    chain: wait::Chain,
    /// Station times and chain facts (BK0), shared with the pipeline.
    meter: crate::screen::core::chain_meter::SharedChain,
    /// What the bandwidth probe watches (`Pipeline::line_facts`).
    line: crate::screen::core::bandwidth_probe::LineFacts,
}
pub struct PipelineActor {
    pipeline: Option<Pipeline>,
    connection: Connection,
    work: Arc<work_control::WorkControl>,
    job: Option<tokio::task::JoinHandle<(Pipeline, WorkCompletion)>>,
    job_epoch: u64,
    /// The snapshot the running job takes (`Some(max)`), `None` for a tick.
    job_snapshot: Option<Option<FrameSize>>,
    /// Picture operations started so far (`work_started`).
    started: u64,
    pending: Pending,
    completion: Option<WorkCompletion>,
    capture_error: Option<io::Error>,
    fallback_notice: Option<String>,
    facts: Facts,
    blocked: bool,
    stopped: bool,
    known_ack: Option<u64>,
    input_sink: Option<Arc<dyn crate::screen::core::host_backend::ScreenInputSink>>,
    route: changes::Route,
    mode: QualityMode,
    /// E3 (plan 2026-11-14): interactive while this pipeline streams the full view.
    presence: crate::screen::core::gop_stream::PicturePresence,
    admission: Option<Arc<crate::screen::core::capture_admission::SessionAdmission>>,
    accepted: Option<crate::screen::core::frame_budget::FrameContract>,
    capture_codec: crate::screen::core::host_codec_adapters::HostCodecPlan,
}
impl PipelineActor {
    pub fn new(mut pipeline: Pipeline, connection: Connection) -> Self {
        let route = changes::route_of(&connection);
        let stats = pipeline.second(&connection);
        let admission = pipeline.admission.clone();
        let accepted = pipeline.negotiated_contract;
        let capture_codec = crate::screen::core::host_codec_adapters::HostCodecPlan::for_session(
            pipeline.choice.codec,
            pipeline.backend.platform(),
        );
        let work = pipeline.work.clone();
        let input_sink = pipeline
            .stage
            .as_ref()
            .and_then(|stage| stage.source.input_sink());
        let mode = pipeline.quality_policy.mode;
        let facts = Facts {
            next: pipeline.next_frame_id(),
            gop: pipeline.newest_gop(),
            answered_below: 0,
            floor: pipeline.reference_floor(),
            reference: work.reference(),
            source_generation: pipeline.input_reference_generation(),
            presentation: pipeline.presentation_supported(),
            ready: pipeline.input_reference_ready(),
            keyframe: pipeline.pacer.keyframe_due(),
            stream: pipeline.stream_info(),
            totals: pipeline.totals(),
            stats,
            chain: wait::Chain::default(),
            meter: pipeline.chain.clone(),
            line: pipeline.line_facts(now_us()),
        };
        Self {
            pipeline: Some(pipeline),
            connection,
            work,
            job: None,
            job_epoch: 0,
            job_snapshot: None,
            started: 0,
            pending: Pending::default(),
            completion: None,
            capture_error: None,
            fallback_notice: None,
            facts,
            blocked: false,
            stopped: false,
            known_ack: None,
            input_sink,
            route,
            mode,
            presence: crate::screen::core::gop_stream::PicturePresence::host(
                mode.kind == StreamKind::Video,
            ),
            admission,
            accepted,
            capture_codec,
        }
    }
    fn refresh(&mut self) {
        if let Some(notice) = self
            .pipeline
            .as_mut()
            .and_then(|p| p.fallback_notice.take())
        {
            self.fallback_notice = Some(notice);
        }
        if let Some(p) = self.pipeline.as_ref() {
            if self.input_sink.is_none() {
                self.input_sink = p.stage.as_ref().and_then(|stage| stage.source.input_sink());
            }
            self.facts.next = p.next_frame_id();
            self.facts.gop = p.newest_gop();
            self.facts.floor = p.reference_floor();
            self.facts.reference = self.work.reference();
            self.facts.source_generation = p.input_reference_generation();
            self.facts.presentation = p.presentation_supported();
            self.facts.ready = p.input_reference_ready();
            self.facts.keyframe = p.pacer.keyframe_due();
            self.facts.stream = p.stream_info();
            self.facts.totals = p.totals();
            (self.facts.chain.self_paced, self.facts.chain.ready) = p.chain();
            self.facts.line = p.line_facts(now_us());
        }
    }
    fn interrupt(&mut self) {
        self.work.interrupt();
        self.blocked = true;
        // A snapshot the viewer asked for stays queued: it is of the session's
        // current source, which an interrupt does not take away. An interrupt
        // invalidates no reference by itself (fix 2026-11-19): it did, so
        // every `KEYFRAME_REQUEST` and every rate-only `SET_MODE` opened a new
        // encoder; whoever needs a new reference asks for it (`set_source`,
        // `set_visible_rects`, `invalidate_reference`, a new route
        // (`watch_route`), and the pipeline's own
        // `set_quality_mode`/`begin_capture_active`).
    }
    fn receipt(&mut self, receipt: Receipt) {
        // Same bound as HostSession's control inbox; only acknowledgements, never pixels.
        if self.pending.receipts.len() == 64 {
            self.pending.receipts.pop_front();
        }
        self.pending.receipts.push_back(receipt);
    }
    pub fn poll(&mut self) {
        self.watch_route();
        if let Some(mut job) = self.job.take() {
            let mut cx = std::task::Context::from_waker(futures_util::task::noop_waker_ref());
            match std::pin::Pin::new(&mut job).poll(&mut cx) {
                std::task::Poll::Pending => self.job = Some(job),
                std::task::Poll::Ready(output) => self.settle(output),
            }
        }
        self.apply();
    }
    fn apply(&mut self) {
        let Some(mut p) = self.pipeline.take() else {
            return;
        };
        if let Some(source) = self.pending.source.take() {
            p.set_source(source);
            p.rebind_input();
        }
        if let Some(size) = self.pending.expect.take() {
            p.expect_source_size(size);
        }
        if let Some(mode) = self.pending.mode.take() {
            p.set_quality_mode(mode);
        }
        if let Some(rects) = self.pending.visible.take() {
            p.set_visible_rects(rects);
        }
        if let Some(active) = self.pending.active.take() {
            if let Err(error) = p.begin_capture_active(active) {
                self.capture_error = Some(error);
            }
        }
        if std::mem::take(&mut self.pending.invalidate) {
            p.invalidate_reference();
        }
        if std::mem::take(&mut self.pending.rebind) {
            p.rebind_input();
        }
        if std::mem::take(&mut self.pending.keyframe) {
            p.request_keyframe();
        }
        if let Some(layout) = self.pending.layout_keyframe.take() {
            self.layout_keyframe(&mut p, layout);
        }
        // A stream the interrupted operation reset already is not reset
        // again (round 7 P5).
        if std::mem::take(&mut self.pending.route_reset)
            && (p.gop.is_some() || p.pacer.frames_in_flight() != 0)
        {
            p.reset_stream();
        }
        if let Some((frame, at)) = self.pending.presented.take() {
            p.pacer.on_presented(frame, at);
        }
        if let Some(floor) = self.pending.forget_below.take() {
            p.pacer.forget_received_below(floor);
        }
        let control = std::mem::take(&mut self.pending.control_bytes);
        if control != 0 {
            p.book_control_bytes(control);
        }
        let visible = std::mem::take(&mut self.pending.visible_refresh);
        if std::mem::take(&mut self.pending.refresh) || (visible && p.visible_needs_keyframe()) {
            // Codex 3/4: a key frame in the open group keeps its stream and
            // the viewer's decoder; without a group it opens one.
            if p.gop.is_some() {
                p.pacer.request_keyframe();
            } else {
                p.request_keyframe();
            }
        }
        if std::mem::take(&mut self.pending.confirm) {
            if let Err(error) = p.confirm_capture_active() {
                self.capture_error = Some(error);
            }
        }
        if let Some(ceiling) = self.pending.ceiling.take() {
            p.set_rate_ceiling(ceiling);
        }
        self.pending.line.apply(&mut p);
        self.apply_decoders(&mut p);
        if std::mem::take(&mut self.pending.second) {
            self.facts.stats = p.second(&self.connection);
        }
        while let Some(receipt) = self.pending.receipts.pop_front() {
            match receipt {
                Receipt::Ack(ack, arrived) => {
                    if p.on_ack_at(ack, arrived) {
                        self.known_ack = Some(ack.frame_id);
                        self.facts.chain.freed = true;
                    }
                }
                Receipt::Presented(gop, frame) => {
                    p.on_presented(gop, frame);
                }
            }
        }
        // The viewer's `FRAME_LOSS` (`host_pipeline_video.rs`).
        p.apply_video_events();
        self.pipeline = Some(p);
        self.blocked = self.stopped;
        self.refresh();
    }
    pub fn take_completion(&mut self) -> Option<WorkCompletion> {
        self.poll();
        self.completion.take()
    }
    pub fn take_fallback_notice(&mut self) -> Option<String> {
        self.poll();
        self.fallback_notice.take()
    }
    pub fn begin_tick(&mut self) -> Result<(), PipelineError> {
        self.poll();
        if self.stopped || self.job.is_some() || self.completion.is_some() {
            return Ok(());
        }
        let Some(p) = self.pipeline.as_ref() else {
            return Ok(());
        };
        if p.capture_transition.is_some() || !p.capture_active {
            return Ok(());
        }
        self.start(None)
    }
    fn start(&mut self, requested: Option<Option<FrameSize>>) -> Result<(), PipelineError> {
        let runtime = tokio::runtime::Handle::try_current()
            .map_err(|e| PipelineError::capture(io::Error::other(e)))?;
        let Some(mut p) = self.pipeline.take() else {
            return Ok(());
        };
        let mut snapshot = requested.or_else(|| self.pending.snapshot.take());
        // A snapshot waits in the queue while the stream's byte budget is in
        // debt; ticks go on meanwhile (review 2026-11-19, Codex 3/8).
        if snapshot.is_some() && !p.snapshot_admitted() {
            self.pending.snapshot = snapshot.take();
        }
        self.job_snapshot = snapshot;
        let connection = self.connection.clone();
        let epoch = self.work.epoch();
        self.job_epoch = epoch;
        self.started = self.started.wrapping_add(1);
        self.job = Some(runtime.spawn(async move {
            let result = match snapshot {
                Some(max) => {
                    WorkCompletion::Snapshot(p.snapshot_epoch(&connection, max, epoch).await)
                }
                None => WorkCompletion::Tick(p.tick_epoch(&connection, epoch).await),
            };
            (p, result)
        }));
        Ok(())
    }
    pub fn snapshot(&mut self, max: Option<FrameSize>) -> Result<(), PipelineError> {
        self.poll();
        if self.stopped || self.blocked || self.pending.snapshot.is_some() {
            return Err(PipelineError::capture(io::Error::new(
                io::ErrorKind::WouldBlock,
                "snapshot unavailable during pending picture work",
            )));
        }
        if self
            .pipeline
            .as_ref()
            .is_some_and(|p| p.capture_transition.is_some() || !p.capture_active)
        {
            return Err(PipelineError::capture(io::Error::new(
                io::ErrorKind::WouldBlock,
                "capture transition pending",
            )));
        }
        if self.job.is_some() || self.completion.is_some() {
            self.pending.snapshot = Some(max);
            Ok(())
        } else {
            self.start(Some(max))
        }
    }
    pub fn begin_capture_active(&mut self, active: bool) -> io::Result<()> {
        if self.stopped {
            return Err(io::Error::new(
                io::ErrorKind::NotConnected,
                "pipeline stopped",
            ));
        }
        self.interrupt();
        self.pending.active = Some(active);
        self.poll();
        Ok(())
    }
    pub fn poll_capture_active(&mut self) -> Option<io::Result<()>> {
        self.poll();
        if let Some(error) = self.capture_error.take() {
            return Some(Err(error));
        }
        let result = self.pipeline.as_mut()?.poll_capture_active();
        self.refresh();
        result
    }
    pub fn capture_context(
        &self,
    ) -> io::Result<(
        Arc<crate::screen::core::capture_admission::SessionAdmission>,
        crate::screen::core::host_codec_adapters::HostOutputPlan,
    )> {
        use crate::screen::core::host_codec_adapters::{HostContract, HostOutputPlan};
        let admission = self
            .admission
            .clone()
            .ok_or_else(|| io::Error::other("source switch has no session admission"))?;
        let limits = match self.accepted {
            Some(contract) => contract.limits,
            None => {
                crate::screen::core::frame_budget::legacy_limits(admission.working_bytes(), None)?
            }
        };
        let output = HostOutputPlan::new(
            self.accepted
                .map_or(HostContract::Legacy, HostContract::Versioned),
            limits.fit(limits.max_size),
            self.capture_codec,
        )?;
        let output = if self.accepted.is_none() {
            output.with_legacy_limits(limits)?
        } else {
            output
        };
        Ok((admission, output))
    }
    pub fn set_source(&mut self, source: Box<dyn ScreenSource>) {
        self.interrupt();
        self.input_sink = source.input_sink();
        self.pending.source = Some(source);
        self.poll();
    }
    pub fn second(&mut self, _connection: &Connection) -> HostStats {
        self.pending.second = true;
        self.poll();
        self.facts.stats.clone()
    }
    pub fn chain_meter(&self) -> &crate::screen::core::chain_meter::SharedChain {
        &self.facts.meter
    }
    pub fn next_frame_id(&self) -> u64 {
        self.facts.next
    }
    pub fn input_reference_generation(&self) -> u64 {
        self.facts.source_generation
    }
    pub fn reference_floor(&self) -> u64 {
        self.facts.floor
    }
    pub fn presentation_supported(&self) -> bool {
        self.facts.presentation
    }
    pub fn input_reference_ready(&self) -> bool {
        !self.blocked && self.facts.reference == self.work.reference() && self.facts.ready
    }
    pub fn known_ack(&self) -> Option<u64> {
        self.known_ack
    }
    pub fn input_sink(
        &self,
    ) -> Option<Arc<dyn crate::screen::core::host_backend::ScreenInputSink>> {
        self.input_sink.clone()
    }
    pub fn stream_info(&self) -> Option<StreamInfo> {
        self.facts.stream.clone()
    }
    pub fn totals(&self) -> Totals {
        self.facts.totals
    }
    pub fn cancel(&mut self) {
        self.interrupt();
        self.stopped = true;
        self.pending = Pending::default();
        if let Some(p) = self.pipeline.as_mut() {
            p.reset_stream();
        }
    }
}
#[path = "host_pipeline_actor_changes.rs"]
mod changes;
#[path = "host_pipeline_actor_line.rs"]
mod line;
#[path = "host_pipeline_actor_wait.rs"]
mod wait;
