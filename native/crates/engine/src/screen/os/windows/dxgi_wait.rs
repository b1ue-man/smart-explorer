//! When the capture thread of a Windows source takes its next picture (plan
//! 2026-11-14 bildkette, B-10). The thread learns the frame interval from the
//! cadence of the pipeline's `Produce` requests and asks the compositor for a
//! picture shortly before the next request is due: Desktop Duplication waits
//! in `AcquireNextFrame` and Graphics Capture for `FrameArrived` at most until
//! that request. A request then gets the newest picture the compositor
//! delivered without starting a capture itself. Pure logic without a Windows
//! call (tests `bildkette_task_win_capture_*`).
use std::time::{Duration, Instant};

/// Request gaps remembered for the interval median [P].
const GAPS: usize = 8;
/// Recent request gaps and wake overshoots remembered for jitter and timer
/// slop (~0.3 s at 76 B/s, covering p95 scheduler spikes).
const JITTER_WINDOW: usize = 24;
/// Capture costs remembered for the readback lead [P].
const COSTS: usize = 8;
/// Shortest frame interval the cadence yields: 1 ms, far above every display
/// refresh rate (`core/pacing.rs` caps the pipeline at 240 pictures/s).
pub(in crate::screen::os) const MIN_INTERVAL: Duration = Duration::from_millis(1);
/// Longest frame interval: the first-picture wait of a source; a slower
/// cadence means the pipeline paused, not a frame rate.
pub(in crate::screen::os) const MAX_INTERVAL: Duration =
    crate::screen::os::capture_source::FIRST_FRAME_WAIT;
/// Longest single wait of the capture thread inside one capture call, so a
/// command of the request thread (pause, reopen) waits at most this long for
/// the native objects [P: a tenth of the first-picture wait].
pub(in crate::screen::os) const MAX_BLOCK: Duration = Duration::from_millis(100);

/// The cadence of the pipeline's requests.
#[derive(Clone, Debug, Default)]
pub(in crate::screen::os) struct Cadence {
    last: Option<Instant>,
    gaps: [Duration; JITTER_WINDOW],
    head: usize,
    len: usize,
}

impl Cadence {
    /// A request arrived at `at`.
    pub(in crate::screen::os) fn record(&mut self, at: Instant) {
        if let Some(last) = self.last {
            let gap = at.saturating_duration_since(last);
            // Two requests at once (a retry) say nothing about the rate.
            if gap >= MIN_INTERVAL {
                self.gaps[self.head] = gap.min(MAX_INTERVAL);
                self.head = (self.head + 1) % JITTER_WINDOW;
                self.len = (self.len + 1).min(JITTER_WINDOW);
            }
        }
        self.last = Some(at);
    }

    pub(in crate::screen::os) fn last(&self) -> Option<Instant> {
        self.last
    }

    fn recent_gap(&self, back: usize) -> Duration {
        self.gaps[(self.head + JITTER_WINDOW - 1 - back) % JITTER_WINDOW]
    }

    /// The frame interval the pipeline asks at: the median of the last `GAPS`
    /// remembered gaps (one skipped tick or one burst does not move it, and
    /// symmetric poll jitter around the period does not bias an even window).
    pub(in crate::screen::os) fn interval(&self) -> Option<Duration> {
        let count = self.len.min(GAPS);
        if count == 0 {
            return None;
        }
        let mut sorted = [Duration::ZERO; GAPS];
        for (slot, back) in sorted[..count].iter_mut().zip(0..count) {
            *slot = self.recent_gap(back);
        }
        sorted[..count].sort_unstable();
        let mid = if count >= 4 {
            (sorted[(count - 1) / 2] + sorted[count / 2]) / 2
        } else {
            sorted[(count - 1) / 2]
        };
        Some(mid.clamp(MIN_INTERVAL, MAX_INTERVAL))
    }

    /// How much shorter than `interval()` a recent request gap of the current
    /// cadence was, so a late poll (`+jitter`) followed by an early poll
    /// (`-jitter`) does not arrive before the capture thread wakes.
    pub(in crate::screen::os) fn jitter(&self) -> Duration {
        let Some(interval) = self.interval() else {
            return Duration::ZERO;
        };
        if self.len < 2 {
            return Duration::ZERO;
        }
        let mut min_gap = interval;
        let mut short_streak = 0usize;
        let mut streak_min = interval;
        for back in 0..self.len {
            let gap = self.recent_gap(back);
            if gap.saturating_mul(4) < interval.saturating_mul(3) {
                short_streak += 1;
                streak_min = streak_min.min(gap);
                if short_streak >= GAPS / 2 {
                    break;
                }
            } else {
                if short_streak > 0 {
                    min_gap = min_gap.min(streak_min);
                    short_streak = 0;
                    streak_min = interval;
                }
                min_gap = min_gap.min(gap);
            }
        }
        interval.saturating_sub(min_gap)
    }
}

/// What the capture thread does next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::screen::os) enum Step {
    /// Nothing is due yet; sleep this long (interrupted by commands).
    Sleep(Duration),
    /// Ask the compositor, waiting at most this long; `due` is the request
    /// the picture is for, when the cadence is known.
    Acquire {
        wait: Duration,
        due: Option<Instant>,
    },
}

/// The schedule of the capture thread.
#[derive(Clone, Debug, Default)]
pub(in crate::screen::os) struct Schedule {
    served: Option<Instant>,
    costs: [Duration; COSTS],
    next_cost: usize,
    wake_slop: [Duration; JITTER_WINDOW],
    next_slop: usize,
}

impl Schedule {
    /// One capture from the start of its read until the picture was ready.
    pub(in crate::screen::os) fn record_cost(&mut self, cost: Duration) {
        self.costs[self.next_cost] = cost.min(MAX_INTERVAL);
        self.next_cost = (self.next_cost + 1) % COSTS;
    }

    /// Overshoot of `Condvar::wait_timeout` past its planned wake instant.
    pub(in crate::screen::os) fn record_wake_slop(&mut self, slop: Duration) {
        self.wake_slop[self.next_slop] = slop.min(MAX_INTERVAL);
        self.next_slop = (self.next_slop + 1) % JITTER_WINDOW;
    }

    /// How long before a request the read starts: longest recent read plus
    /// longest recent timer wake overshoot.
    pub(in crate::screen::os) fn lead(&self) -> Duration {
        let max_cost = self.costs.iter().copied().max().unwrap_or_default();
        let max_wake_slop = self.wake_slop.iter().copied().max().unwrap_or_default();
        max_cost.saturating_add(max_wake_slop).min(MAX_INTERVAL)
    }

    /// A picture for the request due at `due` is ready; the next read is
    /// for a later request.
    pub(in crate::screen::os) fn served(&mut self, due: Instant) {
        self.served = Some(self.served.map_or(due, |served| served.max(due)));
    }

    /// The step at `now`. Without a known cadence every compositor picture
    /// is taken (the first requests of a session). When `open_poll` is set,
    /// an unserved consumer poll or `exact_frame` waits right now and is
    /// answered immediately without sleeping.
    pub(in crate::screen::os) fn step(
        &self,
        now: Instant,
        cadence: &Cadence,
        open_poll: bool,
    ) -> Step {
        let unknown = Step::Acquire {
            wait: MAX_BLOCK,
            due: None,
        };
        let (Some(last), Some(interval)) = (cadence.last(), cadence.interval()) else {
            return unknown;
        };
        if open_poll {
            return Step::Acquire {
                wait: interval.min(MAX_BLOCK),
                due: Some(last),
            };
        }
        let Some(mut due) = last.checked_add(interval) else {
            return unknown;
        };
        // The first request after the one already served that is still
        // open: a request stays open for one interval, so a thread that
        // overslept the start of its read (a timer tick of the system, or a
        // read too short for the lead to cover the jitter) takes the picture
        // late instead of chasing the next request for ever.
        let open_after = now.checked_sub(interval);
        for floor in [self.served, open_after].into_iter().flatten() {
            if due <= floor {
                let behind = floor.saturating_duration_since(due).as_nanos();
                let cycles = behind / interval.as_nanos().max(1) + 1;
                let advanced = u32::try_from(cycles)
                    .ok()
                    .and_then(|cycles| interval.checked_mul(cycles))
                    .and_then(|ahead| due.checked_add(ahead));
                let Some(advanced) = advanced else {
                    return unknown;
                };
                due = advanced;
            }
        }
        if due <= now {
            // Late: the request waits already; the next compositor picture
            // serves it, at most until the request after it.
            return Step::Acquire {
                wait: interval.min(MAX_BLOCK),
                due: Some(due),
            };
        }
        let lead = self.lead().saturating_add(cadence.jitter()).min(interval);
        let start = due.checked_sub(lead).unwrap_or(now);
        if now < start {
            return Step::Sleep((start - now).min(MAX_BLOCK));
        }
        Step::Acquire {
            wait: due.saturating_duration_since(now).min(MAX_BLOCK),
            due: Some(due),
        }
    }
}

/// The `AcquireNextFrame` timeout of a wait, rounded up to whole milliseconds
/// so a sub-millisecond wait never collapses into `AcquireNextFrame(0)`.
pub(in crate::screen::os) fn timeout_ms(wait: Duration) -> u32 {
    if wait.is_zero() {
        0
    } else {
        u32::try_from(wait.as_nanos().div_ceil(1_000_000)).unwrap_or(u32::MAX)
    }
}
