//! Shared slot, synchronisation helpers and atomic counters of the Windows
//! capture thread (`capture_thread.rs`, split in plan 2026-12-04 M2).
use std::io;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use super::{update_report, CapturePath, Grabber};
use crate::screen::core::capture_admission::CaptureGrant;
use crate::screen::core::capture_picture::{Picture, SourcePicture};
use crate::screen::core::frame_budget::FrameLimits;
use crate::screen::core::frame_timing::CaptureThreadTotals;
use crate::screen::core::pixel_convert::FrameSize;
use crate::screen::core::session_state::SessionState;
use crate::screen::os::capture_dxgi::wait::Cadence;

/// What the request side reads without waiting for the native objects.
#[derive(Clone)]
pub(super) struct Meta {
    pub(super) size: FrameSize,
    pub(super) generation: u64,
    pub(super) limits: FrameLimits,
    pub(super) grant: Option<CaptureGrant>,
    pub(super) available: bool,
    pub(super) path: Option<CapturePath>,
}

impl Meta {
    pub(super) fn of(grabber: &dyn Grabber) -> Self {
        Self {
            size: grabber.size(),
            generation: grabber.reference_generation(),
            limits: grabber.frame_limits(),
            grant: grabber.capture_grant(),
            available: grabber.source_available(),
            path: grabber.path(),
        }
    }
}

pub(super) struct Slot {
    /// The newest picture, not handed out yet.
    pub(super) fresh: Option<Picture>,
    /// The newest picture, for key frames.
    pub(super) last: Option<Picture>,
    pub(super) paused: Option<SessionState>,
    pub(super) error: Option<io::Error>,
    /// A readback runs; its picture follows within milliseconds.
    pub(super) reading: bool,
    pub(super) active: bool,
    pub(super) stop: bool,
    /// Make the capture session anew and take its first picture (merge W1).
    pub(super) renew: bool,
    /// Pictures published so far (a still image waits for a newer one).
    pub(super) published: u64,
    /// A consumer poll found no fresh picture (or `exact_frame` waits).
    pub(super) open_poll: bool,
    /// Poll timestamp whose picture was handed out via `fresh.take()` (N-01).
    pub(super) taken_at: Option<Instant>,
    pub(super) cadence: Cadence,
    pub(super) meta: Meta,
}

impl Slot {
    pub(super) fn new(meta: Meta) -> Self {
        Self {
            fresh: None,
            last: None,
            paused: None,
            error: None,
            reading: false,
            active: true,
            stop: false,
            renew: false,
            published: 0,
            open_poll: false,
            taken_at: None,
            cadence: Cadence::default(),
            meta,
        }
    }
}

pub(super) struct Shared {
    pub(super) slot: Mutex<Slot>,
    pub(super) changed: Condvar,
    pub(super) grabber: Mutex<Box<dyn Grabber>>,
}

pub(super) fn lock<T: ?Sized>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(super) fn wait<'a>(
    changed: &Condvar,
    slot: MutexGuard<'a, Slot>,
    timeout: Duration,
) -> MutexGuard<'a, Slot> {
    changed
        .wait_timeout(slot, timeout)
        .map(|(slot, _)| slot)
        .unwrap_or_else(|error| error.into_inner().0)
}

/// Sleeps up to `pause`; answers the timer overshoot when the wait ran its
/// course (`None` when woken early by a command or an open poll).
pub(super) fn idle(shared: &Shared, pause: Duration) -> Option<Duration> {
    let slot = lock(&shared.slot);
    if slot.stop {
        return None;
    }
    let planned_wake = Instant::now() + pause;
    let (_slot, result) = shared
        .changed
        .wait_timeout(slot, pause)
        .unwrap_or_else(PoisonError::into_inner);
    let actual_wake = Instant::now();
    (result.timed_out() || actual_wake >= planned_wake)
        .then(|| actual_wake.saturating_duration_since(planned_wake))
}

/// Right before a readback: drops a picture nobody took and tells whether
/// the previous picture was handed out.
pub(super) fn release(shared: &Shared) -> bool {
    let mut slot = lock(&shared.slot);
    slot.reading = true;
    let delivered = slot.fresh.is_none();
    if !delivered {
        slot.fresh = None;
        slot.last = None;
    }
    delivered
}

/// Hands one capture result to the request side; true for a new picture.
pub(super) fn publish(shared: &Shared, result: io::Result<SourcePicture>, meta: Meta) -> bool {
    let mut slot = lock(&shared.slot);
    slot.reading = false;
    if slot.meta.generation != meta.generation {
        // A new capture session (rebuilt, or Graphics Capture after Desktop
        // Duplication): pictures of the old one are not repeated.
        slot.fresh = None;
        slot.last = None;
    }
    let mut picture = false;
    match result {
        Ok(SourcePicture::Frame(image)) => {
            slot.last = Some(image.clone());
            slot.fresh = Some(image);
            slot.paused = None;
            slot.published = slot.published.wrapping_add(1);
            note_frame();
            picture = true;
        }
        Ok(SourcePicture::Unchanged) => {}
        Ok(SourcePicture::Paused(state)) => {
            slot.fresh = None;
            slot.last = None;
            slot.paused = Some(state);
        }
        Err(error) => slot.error = Some(error),
    }
    let path = meta.path;
    let changed_path = slot.meta.path != path;
    slot.meta = meta;
    drop(slot);
    shared.changed.notify_all();
    if changed_path {
        update_report(|report| {
            report.path = path;
            if path != Some(CapturePath::GraphicsCapture) {
                report.rate_capped = false;
            }
        });
    }
    picture
}

/// Session-scoped atomic counters of the active `ThreadedGrabber` in this
/// `screen-host-worker` process (one active `ThreadedGrabber` per worker, N-09).
struct CaptureCounters {
    acquires: AtomicU64,
    frames: AtomicU64,
    empty_polls: AtomicU64,
    active: AtomicBool,
}

static COUNTERS: CaptureCounters = CaptureCounters {
    acquires: AtomicU64::new(0),
    frames: AtomicU64::new(0),
    empty_polls: AtomicU64::new(0),
    active: AtomicBool::new(false),
};

pub(super) fn reset_counters() {
    COUNTERS.acquires.store(0, Ordering::Release);
    COUNTERS.frames.store(0, Ordering::Release);
    COUNTERS.empty_polls.store(0, Ordering::Release);
    COUNTERS.active.store(true, Ordering::Release);
}

pub(super) fn deactivate_counters() {
    COUNTERS.active.store(false, Ordering::Release);
}

pub(super) fn note_acquire() {
    COUNTERS.acquires.fetch_add(1, Ordering::Relaxed);
}

pub(super) fn note_frame() {
    COUNTERS.frames.fetch_add(1, Ordering::Relaxed);
}

pub(super) fn note_empty_poll() {
    COUNTERS.empty_polls.fetch_add(1, Ordering::Relaxed);
}

pub(in crate::screen::os) fn capture_counters() -> Option<CaptureThreadTotals> {
    if !COUNTERS.active.load(Ordering::Acquire) {
        return None;
    }
    Some(CaptureThreadTotals {
        acquires: COUNTERS.acquires.load(Ordering::Relaxed),
        frames: COUNTERS.frames.load(Ordering::Relaxed),
        empty_polls: COUNTERS.empty_polls.load(Ordering::Relaxed),
    })
}
