//! The encoder of the encoding stage (plan 2026-11-14 „Bildkette“ B-27):
//! opening it as `Worker::encoder_for` does, the OpenH264 switch and the
//! crash hook of the tests. Split from `host_worker_encode.rs`.
use super::*;
use crate::screen::core::capture_transport;
use crate::screen::core::codec_registry::TILES_NAME;
use crate::screen::core::worker_wire::{send_mark, StreamMark};

const SLOW_ENCODE_US: u64 = 8_000;
const SLOW_LOG_GAP: Duration = Duration::from_secs(5);

/// Writes `mark` and `answer` under one output lock; the answer is dropped
/// after the lock is gone (its release can write to the daemon).
pub(super) fn deliver(shared: &Shared, mut mark: StreamMark, answer: Answer) {
    let written = (|| -> io::Result<()> {
        let mut output = shared
            .output
            .lock()
            .map_err(|_| io::Error::other("worker output poisoned"))?;
        // Station `worker_handoff` starts here (BK0).
        mark.handed_us = crate::screen::core::gop_stream::now_us();
        send_mark(&mut *output, &mark)?;
        match &answer {
            Answer::Picture(held) => capture_transport::send_prepared(&mut *output, &held.bytes),
            Answer::Plain(reply) => send_reply(&mut *output, reply),
        }
    })();
    drop(answer);
    if let Err(error) = written {
        // The daemon is gone; the end of the input ends this process.
        eprintln!("screen host process: {error}");
        shared.lock().failed = true;
    }
}

impl Encoding {
    pub(in crate::screen::os) fn new(opener: Arc<dyn EncoderOpener>) -> Self {
        Self {
            running: None,
            refused: Vec::new(),
            checked: Instant::now(),
            produced: 0,
            opener,
            floor_sent: 0,
            sharp: false,
            confirmed: 0,
            owed: false,
            slow_logged: None,
        }
    }

    pub(super) fn log_slow_encode(
        &mut self,
        encode_us: u64,
        convert_us: u64,
        prepare_owned_us: u64,
    ) {
        if encode_us < SLOW_ENCODE_US {
            return;
        }
        let now = Instant::now();
        if self
            .slow_logged
            .is_some_and(|last| now.saturating_duration_since(last) < SLOW_LOG_GAP)
        {
            return;
        }
        self.slow_logged = Some(now);
        eprintln!(
            "screen encoder: slow frame encode_us={encode_us} \
             convert_us={convert_us} prepare_owned_us={prepare_owned_us}"
        );
    }

    /// B-36 (Gemini 8/3.1): the running encoder learns the newest frame the
    /// viewer confirmed (`ScreenEncoder::confirm_reference`) before it
    /// encodes, so a recovery finds a confirmed long-term reference.
    pub(super) fn confirm(&mut self) {
        if let Some(running) = self.running.as_mut().filter(|_| self.confirmed != 0) {
            running.encoder.confirm_reference(self.confirmed);
        }
    }

    /// Encodes `image` with the running or next stage of the rank (W4, B3):
    /// each failing stage goes onto `refused` once, asks the replacement for
    /// a key frame, and retries up to the stage count of `request`; a working
    /// instance that fails first gets one fresh instance of its own factory
    /// (`Running::failure_refuses`, review 2026-11-19 B1). The
    /// stage count is asked only after a failure (plan 2026-11-17
    /// „Windows-Bild“ P3: asking built the whole codec register, with every
    /// Media Foundation enumeration, for every picture).
    pub(in crate::screen::os) fn encode_with_fallback(
        &mut self,
        image: &Picture,
        mut request: std::borrow::Cow<'_, StageRequest>,
        grant: &CaptureGrant,
    ) -> io::Result<(
        crate::screen::core::host_backend::CapturedEncodedFrame,
        String,
        bool,
    )> {
        let mut max_attempts: Option<usize> = None;
        // Refused stages of this call; a fresh instance of the same factory
        // (B1) is no stage of the rank and does not count.
        let mut attempt = 0;
        let mut fresh: Option<String> = None;
        loop {
            // Measurement of 2026-11-18: every encoder failure with its
            // reason into the host log (this process's standard error).
            let running = self.encoder_for(&request, grant).inspect_err(|error| {
                eprintln!(
                    "screen encoder: no {} encoder opens: {error}",
                    request.choice.codec.key()
                )
            })?;
            // The registry opens the next stage when that factory no longer opens.
            running.replaces_failed |= fresh.take().as_ref() == Some(&running.factory);
            // Station `convert`: the successful encoder's own conversion call (r1).
            crate::screen::core::convert_clock::arm();
            let encoded = running.encoder.encode_picture(image, &request);
            match encoded.and_then(|frame| keyed(frame, &request)) {
                Ok(frame) => {
                    running.delivered += 1;
                    return Ok((frame, running.encoder.name(), running.hardware));
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    let _ = crate::screen::core::convert_clock::take();
                    return Err(error);
                }
                Err(error) => {
                    let _ = crate::screen::core::convert_clock::take();
                    let factory = running.factory.clone();
                    // 2026-11-24: an encoder that only refused to lower its
                    // rate works; a fresh instance of the same factory opens
                    // at the lowered rate, every time, and the session never
                    // moves to another encoder or codec for it (the user's
                    // choice stays; the host log showed HEVC sessions moved
                    // onto H.264 by two refused lowerings).
                    let lowering = crate::screen::core::codec_reason_text::refused_lowering(
                        &error.to_string(),
                    );
                    let refuses = !lowering && (running.failure_refuses() || gave_up(&error));
                    eprintln!("screen encoder: {} failed: {error}", running.encoder.name());
                    self.running = None;
                    if factory == crate::screen::core::codec_registry::TILES_NAME {
                        return Err(error);
                    }
                    request.to_mut().keyframe = true;
                    if !refuses {
                        if lowering {
                            eprintln!(
                                "screen encoder: a fresh {factory} encoder at the lowered rate"
                            );
                        } else {
                            eprintln!(
                                "screen encoder: a fresh {factory} encoder with a key frame after its first failure"
                            );
                            fresh = Some(factory);
                        }
                        continue;
                    }
                    if !self.refused.contains(&factory) {
                        self.refused.push(factory);
                    }
                    attempt += 1;
                    let opener = &self.opener;
                    let stages =
                        *max_attempts.get_or_insert_with(|| opener.stage_count(&request).max(1));
                    if attempt >= stages {
                        return Err(error);
                    }
                }
            }
        }
    }

    /// Review 2026-11-19 (X3): an encoder that runs above `target_bps` at a
    /// rate it took (a device minimum, `mf_rate::floored`; `applied_bps`
    /// of `ScreenEncoder::rate_state`) tells the daemon its lowest rate
    /// (`ENCODER_FLOOR`) when that changes; 0 when it runs the rate asked
    /// again. The daemon compares it with the viewer's ceiling.
    pub(super) fn report_floor(&mut self, shared: &Shared, target_bps: u64) {
        let floor = self
            .running
            .as_ref()
            .and_then(|running| running.encoder.rate_state())
            .filter(|state| !state.refused && state.applied_bps > target_bps)
            .map_or(0, |state| state.applied_bps);
        if floor == self.floor_sent {
            return;
        }
        self.floor_sent = floor;
        let sent = shared
            .output
            .lock()
            .map_err(|_| io::Error::other("worker output poisoned"))
            .and_then(|mut output| {
                crate::screen::core::worker_wire::send_encoder_floor(&mut *output, floor)
            });
        if let Err(error) = sent {
            eprintln!("screen host process: {error}");
        }
    }

    /// Round 9 H5: also after a captured picture refused for now (scaling
    /// or encoder without memory, a failure): its change, a new visible area
    /// among them, is captured again instead of being lost; round 10: not
    /// after a picture without change (no records), which would loop.
    pub(super) fn needs_refresh(&self) -> bool {
        self.owed
            || self
                .running
                .as_ref()
                .is_some_and(|running| running.encoder.needs_refresh())
    }

    /// Once a second: a running OpenH264 encoder goes when the user
    /// switched OpenH264 off (as `Worker::check_openh264`).
    pub(super) fn check_openh264(&mut self) {
        if self.checked.elapsed() < OPENH264_CHECK {
            return;
        }
        self.checked = Instant::now();
        let openh264 = self
            .running
            .as_ref()
            .is_some_and(|running| running.encoder.name() == OPENH264);
        if openh264 && !openh264_switched_on() {
            self.end_encoder("OpenH264 was switched off");
        }
    }

    /// Codex 11/21: every end of the running encoder names its reason.
    pub(super) fn end_encoder(&mut self, why: &str) {
        if self.running.take().is_some() {
            eprintln!("screen encoder: ends ({why})");
        }
    }

    #[cfg(debug_assertions)]
    pub(super) fn crash_hook(&mut self) {
        self.produced += 1;
        let limit = std::env::var(CRASH_AFTER_ENV)
            .ok()
            .and_then(|value| value.parse::<u64>().ok());
        if limit.is_some_and(|limit| self.produced > limit) {
            std::process::abort();
        }
    }

    #[cfg(not(debug_assertions))]
    pub(super) fn crash_hook(&mut self) {
        self.produced += 1;
    }

    /// Opens the encoder of the rank for `request`. Review 2026-11-19 C16:
    /// „Scharf (GPU)“ takes no software encoder; one the rank offers is
    /// passed over for this opening only (it stays usable when the stream
    /// leaves sharp mode), and without a GPU encoder left the failure names
    /// the GPU encoders that gave way.
    fn open_for(
        &self,
        request: &StageRequest,
        grant: &CaptureGrant,
    ) -> io::Result<crate::screen::core::codec_registry::OpenedEncoder> {
        let mut passed = self.refused.clone();
        loop {
            let opened = match self.opener.open(request, &passed, grant.clone()) {
                Err(error)
                    if passed.len() > self.refused.len()
                        && error.kind() != io::ErrorKind::WouldBlock =>
                {
                    let (codec, failed) = (request.choice.codec.key(), self.refused.join(", "));
                    return Err(io::Error::new(
                        io::ErrorKind::Unsupported,
                        format!(
                            "Scharf (GPU): no GPU encoder of {codec} is left \
                             (failed: [{failed}]; software passed over: {error})"
                        ),
                    ));
                }
                opened => opened?,
            };
            if !self.sharp || opened.hardware || opened.factory == TILES_NAME {
                return Ok(opened);
            }
            eprintln!(
                "screen encoder: Scharf (GPU) passes over the software encoder {}",
                opened.factory
            );
            passed.push(opened.factory);
        }
    }

    /// The encoder for `request`, as `Worker::encoder_for` chooses it.
    pub(super) fn encoder_for(
        &mut self,
        request: &StageRequest,
        grant: &CaptureGrant,
    ) -> io::Result<&mut Running> {
        let book = grant.book_identity();
        let current = self.running.as_ref().is_some_and(|running| {
            running.book == book
                && running.epoch == request.encoder_epoch
                && same_encoder_choice(&running.choice, &request.choice, request.size)
                && running.frame_contract == request.frame_contract
                && running.encoder.size() == request.size
        });
        if !current {
            if let Some(running) = &self.running {
                eprintln!(
                    "screen encoder: opens anew ({})",
                    reopen_reason(running, request, book)
                );
            }
            self.running = None;
            let opened = self.open_for(request, grant)?;
            self.running = Some(Running {
                encoder: opened.encoder,
                factory: opened.factory,
                hardware: opened.hardware,
                epoch: request.encoder_epoch,
                choice: request.choice,
                frame_contract: request.frame_contract,
                book,
                delivered: 0,
                replaces_failed: false,
            });
        }
        self.running
            .as_mut()
            .ok_or_else(|| io::Error::other("no screen encoder"))
    }
}
