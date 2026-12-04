//! Frames between the daemon and its host process (SCR-M3, contract
//! „Hostprozess-Rahmen“). They run over the host process's standard input
//! (daemon to process) and standard output (process to daemon): tag `u8`,
//! length `u32` big-endian, payload. Every length is checked against the
//! limit of its tag before memory for it is requested, on both sides. The
//! daemon opens the source (`OPEN` → `OPENED` or `REFUSED`), then asks for
//! one encoded picture per frame (`PRODUCE` → `ENCODED`, `UNCHANGED`,
//! `PAUSED` or `FAILED`) and for raw pictures of still images (`CAPTURE` →
//! `RAW`); `CLOSE` or the end of the input ends the process. With SCR-M6 a
//! source opened for a controlling viewer (`OPEN` with `control`) takes the
//! viewer's input (`INPUT` → `INPUT_DONE` with the reason of a block); the
//! process injects it, because on Wayland only the portal session of the
//! capture carries the input (C5). Input events are never logged.
//!
//! Since plan 2026-11-14 „Bildkette“ B-27 a host process that announces
//! `STREAM_VERSION` in its preparation (`PreparedInfoWire::stream`) paces
//! capture and encoding itself: the daemon sends `STREAM` orders (the
//! settings of the picture stream and its credit) instead of one `PRODUCE`
//! per frame, and the process answers every credit with exactly one answer
//! of its own accord, each preceded by a `STREAMED` mark. A process without
//! the announcement keeps the `PRODUCE` exchange; a daemon that never sends
//! `STREAM` gets no mark.
use std::io::{self, Read, Write};

use serde::{Deserialize, Serialize};

use super::frame_budget::FrameLimits;
use super::frame_timing::CaptureThreadTotals;
use super::host_stage::{StageEncoder, StageFrame, StageRequest};
use super::input_model::InputEvent;
use super::negotiate::{CodecChoice, CodecKind, H264Profile};
use super::pixel_convert::FrameSize;
use super::session_state::SessionState;
use super::window_list::SourceId;
use super::wire::{from_json, invalid, to_json, BeReader, MAX_CONTROL_BYTES};
use super::wire_binary::MAX_RECORD_BYTES;
use super::wire_control::ControlBlock;
use super::wire_hello::ScreenErrorCode;

#[path = "worker_frame_wire.rs"]
mod frame_wire;
use frame_wire::{decode_encoded, encode_frame};

// Daemon to host process.
pub const OPEN: u8 = 1;
pub const PRODUCE: u8 = 2;
pub const CAPTURE: u8 = 3;
pub const CLOSE: u8 = 4;
pub const INPUT: u8 = 5;
pub const BOUND_INPUT: u8 = 10;
/// The settings and the credit of the picture stream (`StreamOrder`).
pub const STREAM: u8 = 11;
pub const SET_CAPTURE_ACTIVE: u8 = 6;
pub const OPEN_FAMILY: u8 = 7;
pub const FAMILY_COMMAND: u8 = 8;
pub const RELEASE_INPUT: u8 = 9;
pub const FAMILY_REPLY: u8 = 26;
pub const CAPTURE_ACTIVE: u8 = 24;
pub const REFERENCE: u8 = 25;
// Host process to daemon.
pub const OPENED: u8 = 16;
pub const REFUSED: u8 = 17;
pub const ENCODED: u8 = 18;
pub const UNCHANGED: u8 = 19;
pub const PAUSED: u8 = 20;
pub const FAILED: u8 = 21;
pub const RAW: u8 = 22;
pub const INPUT_DONE: u8 = 23;
/// Unsolicited: the pointer's shape or position (`cursor_overlay.rs`, P6).
pub const CURSOR: u8 = 27;
/// Precedes every answer of the picture stream (`StreamMark`).
pub const STREAMED: u8 = 28;
/// Unsolicited (review 2026-11-19): input the host process's sink accepted
/// and its platform refused afterwards (the Wayland portal), as the JSON of
/// a `ControlBlock`; the daemon's sink of that process reports it
/// (`ScreenInputSink::take_refusal`). No answer to a request.
pub const INPUT_REFUSED: u8 = 29;
/// Unsolicited (review 2026-11-19, X3): the lowest bit rate the host
/// process's encoder runs at above the rate asked of it (a device minimum),
/// as 8 bytes big-endian; 0 when it runs the rate asked again. Sent when it
/// changes; the daemon compares it with the viewer's ceiling
/// (`HostStage::floor_notice`). No answer to a request.
pub const ENCODER_FLOOR: u8 = 30;
/// Unsolicited (plan 2026-12-04 M6): cumulative capture-thread counters
/// (`acquires`, `frames`, `empty_polls`, 3 × `u64` big-endian) sent at most
/// once per second when requested via `StreamOrder::capture_counters`.
pub const CAPTURE_COUNTERS: u8 = 31;
/// Version of the picture stream this program serves; 0 is `PRODUCE` only.
pub const STREAM_VERSION: u32 = 1;

/// Absolute private-worker allocation ceiling. Each PRODUCE retains its
/// narrower negotiated contract; a packet length never increases that contract.
fn packet_budget() -> io::Result<super::frame_size_caps::PacketBudget> {
    frame_wire::absolute_budget()
}
/// Longest encoder name.
const MAX_NAME_BYTES: usize = 256;

/// The payload limit of `tag`; `None` for a tag this version does not know.
pub fn tag_limit(tag: u8) -> Option<usize> {
    match tag {
        super::worker_capture_wire::CONTROL
        | super::worker_capture_wire::CONTROL_REPLY
        | super::worker_capture_wire::GRANT_REQUEST
        | super::worker_capture_wire::GRANT_REPLY
        | super::worker_capture_wire::RETIRED
        | super::worker_capture_wire::REDUCED => Some(super::wire::MAX_WINDOWS_BYTES),
        super::worker_capture_wire::OWNED_REFERENCE => packet_budget()
            .ok()?
            .encoded_bytes
            .max(packet_budget().ok()?.raw_bytes)
            .checked_add(58),
        OPEN | OPEN_FAMILY | FAMILY_COMMAND | RELEASE_INPUT | PRODUCE | CAPTURE | INPUT
        | BOUND_INPUT | STREAM | OPENED | REFUSED | PAUSED | FAILED | INPUT_DONE | CURSOR
        | INPUT_REFUSED => Some(MAX_CONTROL_BYTES),
        STREAMED => Some(StreamMark::BYTES),
        ENCODER_FLOOR => Some(8),
        CAPTURE_COUNTERS => Some(24),
        CLOSE => Some(0),
        SET_CAPTURE_ACTIVE | CAPTURE_ACTIVE => Some(1),
        UNCHANGED => Some(8),
        ENCODED => Some(packet_budget().ok()?.encoded_bytes),
        REFERENCE => packet_budget().ok()?.encoded_bytes.checked_add(42),
        RAW => Some(packet_budget().ok()?.raw_bytes),
        FAMILY_REPLY => Some(super::wire::MAX_WINDOWS_BYTES),
        _ => None,
    }
}

/// Writes one frame; a payload above its tag's limit is refused before
/// anything is written.
pub fn write_message(writer: &mut impl Write, tag: u8, payload: &[u8]) -> io::Result<()> {
    let limit = tag_limit(tag).ok_or_else(|| invalid("unknown host process frame"))?;
    if payload.len() > limit {
        return Err(invalid("host process frame exceeds the limit of its tag"));
    }
    let len = u32::try_from(payload.len())
        .map_err(|_| invalid("host process frame exceeds the limit of its tag"))?;
    let mut head = [0u8; 5];
    head[0] = tag;
    head[1..].copy_from_slice(&len.to_be_bytes());
    writer.write_all(&head)?;
    writer.write_all(payload)?;
    writer.flush()
}

/// Reads one frame; `None` when the stream ended cleanly before a frame.
pub fn read_message(reader: &mut impl Read) -> io::Result<Option<(u8, Vec<u8>)>> {
    read_message_with_limits(reader, None)
}

/// PRODUCE supplies its actual v2 limits; None preserves non-PRODUCE/legacy IO.
pub fn read_message_with_limits(
    reader: &mut impl Read,
    limits: Option<FrameLimits>,
) -> io::Result<Option<(u8, Vec<u8>)>> {
    let mut head = [0u8; 5];
    loop {
        match reader.read(&mut head[..1]) {
            Ok(0) => return Ok(None),
            Ok(_) => break,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    reader.read_exact(&mut head[1..])?;
    let len = u32::from_be_bytes([head[1], head[2], head[3], head[4]]) as usize;
    let payload = read_payload_with_limits(reader, head[0], len, limits)?;
    Ok(Some((head[0], payload)))
}

/// Shared by complete-frame and permanent control readers. A previously read
/// header does not authorize unowned picture storage or its payload read.
pub fn read_payload_with_limits(
    reader: &mut impl Read,
    tag: u8,
    len: usize,
    limits: Option<FrameLimits>,
) -> io::Result<Vec<u8>> {
    let limit = tag_limit(tag).ok_or_else(|| invalid("unknown host process frame"))?;
    if len > limit {
        return Err(invalid("host process frame exceeds the limit of its tag"));
    }
    if matches!(
        tag,
        RAW | ENCODED | super::worker_capture_wire::OWNED_REFERENCE
    ) {
        return Err(invalid(
            "worker pictures require a prior owned transport ticket",
        ));
    }
    if tag == REFERENCE {
        return frame_wire::read_reference_payload(reader, len, limits);
    }
    if let Some(limits) = limits {
        if len > frame_wire::negotiated_payload_limit(tag, limits)? {
            return Err(invalid("worker reply exceeds PRODUCE working memory"));
        }
    }
    let mut payload = vec![0u8; len];
    reader.read_exact(&mut payload)?;
    Ok(payload)
}

/// `OPEN`: the source and the size a viewer asked for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenRequest {
    pub source: SourceId,
    #[serde(default)]
    pub wanted: Option<FrameSize>,
    /// The session may control (SCR-M6): a Wayland host asks the portal for
    /// `RemoteDesktop` in the same session; older processes ignore it.
    #[serde(default)]
    pub control: bool,
}

#[derive(Serialize, Deserialize)]
struct InputWire {
    events: Vec<InputEvent>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoundInput {
    pub events: Vec<InputEvent>,
    pub reference_generation: u64,
    pub presented: bool,
}

#[derive(Serialize, Deserialize)]
struct InputDoneWire {
    #[serde(default)]
    blocked: Option<ControlBlock>,
    #[serde(default)]
    legacy_reconnect: bool,
}

/// `PRODUCE` as JSON (`CodecChoice` has no serde form of its own).
#[derive(Serialize, Deserialize)]
struct ProduceWire {
    frame_id: u64,
    #[serde(default)]
    frame_contract: Option<super::frame_budget::FrameContract>,
    #[serde(default)]
    visible_rects: Option<Vec<super::visibility::VisibleRect>>,
    keyframe: bool,
    target_bps: u64,
    size: FrameSize,
    codec: CodecKind,
    #[serde(default)]
    profile: Option<H264Profile>,
    encoder_hardware: bool,
    decoder_hardware: bool,
    max_size: FrameSize,
    #[serde(default = "legacy_pixels")]
    max_pixels: u64,
    #[serde(default)]
    max_macroblocks_per_second: Option<u64>,
    encoder_epoch: u64,
    fps: u32,
}

#[derive(Serialize, Deserialize)]
struct CaptureWire {
    frame_id: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    frame_contract: Option<super::frame_budget::FrameContract>,
}

#[derive(Serialize, Deserialize)]
struct SizeWire {
    size: FrameSize,
}

fn legacy_pixels() -> u64 {
    super::pixel_convert::MAX_FRAME_PIXELS
}

#[derive(Serialize, Deserialize)]
struct RefusedWire {
    reason: String,
}

#[derive(Serialize, Deserialize)]
struct PausedWire {
    state: SessionState,
}

#[derive(Serialize, Deserialize)]
struct FailedWire {
    code: String,
    message: String,
}

fn push_size(out: &mut Vec<u8>, size: FrameSize) {
    out.extend_from_slice(&size.width.to_be_bytes());
    out.extend_from_slice(&size.height.to_be_bytes());
}

fn read_size(reader: &mut BeReader<'_>) -> io::Result<FrameSize> {
    let size = FrameSize::new(reader.u32()?, reader.u32()?);
    if size.width == 0 || size.height == 0 {
        return Err(invalid("host process names an empty source"));
    }
    Ok(size)
}

/// What precedes one answer of the picture stream: the credit it answers
/// (the `granted` count of the order it fulfils), the frame id the host
/// process drew the picture with, the time of the capture call and of
/// scaling plus encoding of that picture, and the pictures the process
/// dropped before encoding so far (a newer capture replaced them); since
/// BK0 (plan 2026-11-14 „Bildkette“) also the process's clock when it wrote
/// the answer, its capture facts (`CaptureFacts::pack`) and its GPU
/// read-backs so far; since r1 the colour conversion within `encode_us`
/// (`convert_clock`, 0: not measured apart). Daemon and host process come from one installation,
/// so the mark has no older layout to read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StreamMark {
    pub answer: u64,
    /// 0 for an answer without a picture.
    pub frame_id: u64,
    pub capture_us: u64,
    pub encode_us: u64,
    pub dropped: u64,
    /// Wall clock (µs, `now_us`) when the answer was written; 0 unknown.
    pub handed_us: u64,
    pub facts: u64,
    pub readbacks: u64,
    pub convert_us: u64,
}

impl StreamMark {
    pub const BYTES: usize = 72;

    pub fn encode(&self) -> [u8; Self::BYTES] {
        let mut out = [0u8; Self::BYTES];
        for (index, value) in [
            self.answer,
            self.frame_id,
            self.capture_us,
            self.encode_us,
            self.dropped,
            self.handed_us,
            self.facts,
            self.readbacks,
            self.convert_us,
        ]
        .into_iter()
        .enumerate()
        {
            out[index * 8..index * 8 + 8].copy_from_slice(&value.to_be_bytes());
        }
        out
    }

    pub fn decode(payload: &[u8]) -> io::Result<Self> {
        let mut reader = BeReader::new(payload);
        let mark = Self {
            answer: reader.u64()?,
            frame_id: reader.u64()?,
            capture_us: reader.u64()?,
            encode_us: reader.u64()?,
            dropped: reader.u64()?,
            handed_us: reader.u64()?,
            facts: reader.u64()?,
            readbacks: reader.u64()?,
            convert_us: reader.u64()?,
        };
        reader.finish()?;
        Ok(mark)
    }
}

/// Writes the mark of the next stream answer (host process side); the
/// caller writes the answer under the same output lock.
pub fn send_mark(writer: &mut impl Write, mark: &StreamMark) -> io::Result<()> {
    write_message(writer, STREAMED, &mark.encode())
}

/// Writes a refusal of earlier input, unasked (host process side).
pub fn send_input_refused(writer: &mut impl Write, block: ControlBlock) -> io::Result<()> {
    write_message(writer, INPUT_REFUSED, &to_json(&block)?)
}

/// Reads the payload of `INPUT_REFUSED` (daemon side).
pub fn decode_input_refused(payload: &[u8]) -> io::Result<ControlBlock> {
    from_json(payload)
}

/// Writes the encoder's lowest bit rate, unasked (host process side).
pub fn send_encoder_floor(writer: &mut impl Write, floor_bps: u64) -> io::Result<()> {
    write_message(writer, ENCODER_FLOOR, &floor_bps.to_be_bytes())
}

/// Reads the payload of `ENCODER_FLOOR` (daemon side).
pub fn decode_encoder_floor(payload: &[u8]) -> io::Result<u64> {
    let bytes: [u8; 8] = payload
        .try_into()
        .map_err(|_| invalid("encoder floor is 8 bytes"))?;
    Ok(u64::from_be_bytes(bytes))
}

/// Writes the cumulative capture-thread counters, unasked (host process side).
pub fn send_capture_counters(
    writer: &mut impl Write,
    totals: CaptureThreadTotals,
) -> io::Result<()> {
    let mut buf = [0u8; 24];
    buf[..8].copy_from_slice(&totals.acquires.to_be_bytes());
    buf[8..16].copy_from_slice(&totals.frames.to_be_bytes());
    buf[16..24].copy_from_slice(&totals.empty_polls.to_be_bytes());
    write_message(writer, CAPTURE_COUNTERS, &buf)
}

/// Reads the payload of `CAPTURE_COUNTERS` (daemon side).
pub fn decode_capture_counters(payload: &[u8]) -> io::Result<CaptureThreadTotals> {
    if payload.len() != 24 {
        return Err(invalid("capture counters are 24 bytes"));
    }
    let mut reader = BeReader::new(payload);
    let totals = CaptureThreadTotals {
        acquires: reader.u64()?,
        frames: reader.u64()?,
        empty_polls: reader.u64()?,
    };
    reader.finish()?;
    Ok(totals)
}

/// Writes one request (daemon side).
pub fn send_request(writer: &mut impl Write, request: &WorkerRequest) -> io::Result<()> {
    let (tag, payload) = request.encode()?;
    write_message(writer, tag, &payload)
}

/// Writes one answer (host process side).
pub fn send_reply(writer: &mut impl Write, reply: &WorkerReply) -> io::Result<()> {
    let (tag, payload) = reply.encode()?;
    write_message(writer, tag, &payload)
}

#[path = "worker_reply_wire.rs"]
mod replies;
#[path = "worker_request_wire.rs"]
mod requests;
pub use replies::WorkerReply;
pub use requests::{StreamOrder, WorkerRequest, MAX_AHEAD};
