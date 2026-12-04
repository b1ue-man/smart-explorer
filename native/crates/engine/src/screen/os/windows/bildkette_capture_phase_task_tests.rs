//! Task tests for plan 2026-12-04 M2: phase-chase elimination under recorded
//! 13.158 ms consumer polls, single acquisition per cycle under ±1 ms poll
//! jitter (`N-01`), `timeout_ms` ceiling rounding (`F-03`), and observable
//! `exact_frame` wake state (`F-04`, `N-08`).
use std::any::Any;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use super::*;
use crate::screen::core::capture_admission::CaptureOwner;
use crate::screen::core::capture_image::{CaptureImageBuilder, CapturedImage};
use crate::screen::core::capture_picture::{GpuPicture, GpuSurface, Picture, SourcePicture};
use crate::screen::core::frame_budget::FrameLimits;
use crate::screen::os::capture_dxgi::wait::{timeout_ms, Cadence, Schedule, Step};

const SIZE: FrameSize = FrameSize::new(16, 8);

#[derive(Clone, Copy)]
enum WakeMode {
    /// Coarse 15.625 ms system timer grid, woken early when an empty poll calls `notify_all`.
    Grid15Ms625,
    /// `ProcessTimer` 1 ms ceiling wait plus 0..=1 ms wake overshoot.
    HighRes1Ms,
    /// `ProcessTimer` 1 ms ceiling wait with ±1 ms consumer poll jitter around `due` (`N-01`).
    PollJitter1Ms,
}

fn simulate(mode: WakeMode, cycles: usize) -> usize {
    let base = Instant::now();
    let interval = Duration::from_micros(13_158);
    let cost = Duration::from_micros(450);
    let mut cadence = Cadence::default();
    let mut schedule = Schedule::default();
    // Seed a steady 76 B/s cadence and one served initial frame at `t = 0`.
    cadence.record(base);
    let start = base + interval;
    cadence.record(start);
    schedule.record_cost(cost);
    schedule.served(start);

    let mut fresh = false;
    let mut open_poll = false;
    let mut taken_at: Option<Instant> = None;
    let mut thread_now = start + cost;
    let mut acquires = 0usize;

    let poll_time = |index: usize| -> Instant {
        let nominal = start + interval * (index as u32);
        match mode {
            WakeMode::PollJitter1Ms => {
                let offsets_us: [i64; 6] = [950, -900, 1_000, -1_000, 0, 650];
                let delta = offsets_us[index % offsets_us.len()];
                if delta >= 0 {
                    nominal + Duration::from_micros(delta as u64)
                } else {
                    nominal - Duration::from_micros((-delta) as u64)
                }
            }
            _ => nominal,
        }
    };

    let timer_wake = |from: Instant, pause: Duration, step_idx: usize| -> Instant {
        let planned = from + pause;
        match mode {
            WakeMode::Grid15Ms625 => {
                let elapsed_us = planned.saturating_duration_since(base).as_micros() as u64;
                let tick_us = elapsed_us.div_ceil(15_625).max(1) * 15_625;
                base + Duration::from_micros(tick_us)
            }
            WakeMode::HighRes1Ms | WakeMode::PollJitter1Ms => {
                let rounded_ms = pause.as_nanos().div_ceil(1_000_000) as u64;
                let slop_us = ((step_idx * 373) % 1_001) as u64;
                from + Duration::from_millis(rounded_ms) + Duration::from_micros(slop_us)
            }
        }
    };

    let mut next_poll_idx = 1usize;
    let mut guard = 0usize;
    while next_poll_idx <= cycles || open_poll {
        guard += 1;
        assert!(guard <= cycles * 8, "schedule entered a sleep chase");

        // Advance any consumer polls that fall at or before `thread_now`.
        while next_poll_idx <= cycles && poll_time(next_poll_idx) <= thread_now {
            let at = poll_time(next_poll_idx);
            next_poll_idx += 1;
            cadence.record(at);
            if fresh {
                fresh = false;
                open_poll = false;
                taken_at = Some(at);
            } else {
                open_poll = true;
            }
        }
        if next_poll_idx > cycles && !open_poll {
            break;
        }

        if let Some(at) = taken_at.take() {
            schedule.served(at);
        }
        match schedule.step(thread_now, &cadence, open_poll) {
            Step::Sleep(pause) => {
                let planned = thread_now + pause;
                let timer_at = timer_wake(thread_now, pause, guard);
                // An empty poll before `timer_at` wakes `Condvar::wait_timeout` via `notify_all`.
                let empty_wake = (next_poll_idx <= cycles && !fresh)
                    .then(|| poll_time(next_poll_idx))
                    .filter(|poll_at| *poll_at < timer_at);
                if let Some(poll_at) = empty_wake {
                    thread_now = poll_at;
                    if thread_now >= planned {
                        schedule.record_wake_slop(thread_now - planned);
                    }
                } else {
                    thread_now = timer_at;
                    schedule.record_wake_slop(thread_now.saturating_duration_since(planned));
                }
            }
            Step::Acquire { wait, due } => {
                assert!(
                    timeout_ms(wait) >= 1,
                    "positive acquire wait must never truncate to 0 ms: {wait:?}"
                );
                open_poll = false;
                acquires += 1;
                thread_now += cost;
                fresh = true;
                schedule.record_cost(cost);
                if let Some(due) = due {
                    schedule.served(due);
                }
            }
        }
    }
    acquires
}

#[test]
fn win_fps_fix_task_capture_schedule_defeats_phase_chase_and_jitter() {
    let cycles = 120;
    // Without `ProcessTimer` (15.625 ms system grid > 13.158 ms frame interval), M2 eliminates
    // phase chase and double acquires (`118` of `120` cycles while `wake_slop` saturates to
    // `interval`), whereas M1 (`ProcessTimer` 1 ms grid) achieves `120/120` from cycle 1.
    let grid_acquires = simulate(WakeMode::Grid15Ms625, cycles);
    assert!(
        (cycles - 4..=cycles).contains(&grid_acquires),
        "15.625 ms grid: expected phase-chase-free rate in {}..={cycles}, got {grid_acquires}",
        cycles - 4
    );
    assert_eq!(grid_acquires, 118);

    for (label, mode) in [
        ("1 ms high-res + wake slop", WakeMode::HighRes1Ms),
        ("+-1 ms consumer poll jitter", WakeMode::PollJitter1Ms),
    ] {
        let acquires = simulate(mode, cycles);
        assert_eq!(
            acquires, cycles,
            "{label}: expected exactly 1 acquire per consumer cycle"
        );
    }
}

#[test]
fn win_fps_fix_task_timeout_ms_rounds_up_sub_millisecond_waits() {
    assert_eq!(timeout_ms(Duration::ZERO), 0);
    assert_eq!(timeout_ms(Duration::from_nanos(1)), 1);
    assert_eq!(timeout_ms(Duration::from_micros(499)), 1);
    assert_eq!(timeout_ms(Duration::from_millis(1)), 1);
    assert_eq!(timeout_ms(Duration::from_micros(1_001)), 2);
}

struct DummyGpu;

impl GpuSurface for DummyGpu {
    fn native(&self) -> FrameSize {
        SIZE
    }
    fn slot(&self) -> u64 {
        1
    }
    fn held(&self) -> bool {
        true
    }
    fn read_back(
        &self,
        _size: FrameSize,
        _limits: FrameLimits,
        _grant: &CaptureGrant,
        _owner: CaptureOwner,
    ) -> io::Result<CapturedImage> {
        Err(io::Error::from(io::ErrorKind::WouldBlock))
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

struct ExactRig {
    queue: Arc<(Mutex<VecDeque<Option<u8>>>, Condvar)>,
    gpu_ready: Arc<(Mutex<usize>, Condvar)>,
    acquires: Arc<AtomicUsize>,
    reopened: Arc<AtomicUsize>,
    grant: CaptureGrant,
}

impl Grabber for ExactRig {
    fn size(&self) -> FrameSize {
        SIZE
    }
    fn capture_grant(&self) -> Option<CaptureGrant> {
        Some(self.grant.clone())
    }
    fn capture(&mut self, _keyframe: bool) -> io::Result<SourceFrame> {
        Ok(SourceFrame::Unchanged)
    }
    fn capture_waiting_picture(
        &mut self,
        _keyframe: bool,
        wait: Duration,
        release: &mut dyn FnMut() -> bool,
    ) -> io::Result<SourcePicture> {
        self.acquires.fetch_add(1, Ordering::SeqCst);
        let (lock, cvar) = &*self.queue;
        let mut guard = lock.lock().unwrap();
        if guard.is_empty() {
            let (next_guard, _) = cvar
                .wait_timeout(guard, wait.min(Duration::from_millis(40)))
                .unwrap();
            guard = next_guard;
        }
        let item = guard.pop_front();
        drop(guard);
        match item {
            Some(None) => {
                let pic = Picture::Gpu(GpuPicture::new(
                    Arc::new(DummyGpu),
                    SIZE,
                    FrameLimits::LEGACY,
                    &self.grant,
                )?);
                let (ready_lock, ready_cvar) = &*self.gpu_ready;
                *ready_lock.lock().unwrap() += 1;
                ready_cvar.notify_all();
                Ok(SourcePicture::Frame(pic))
            }
            Some(Some(mark)) => {
                let _ = release();
                let mut image = CaptureImageBuilder::new(
                    SIZE,
                    FrameLimits::LEGACY,
                    &self.grant,
                    CaptureOwner::SourcePixels,
                )?;
                image.pixels_mut()[0] = mark;
                Ok(SourcePicture::Frame(Picture::Cpu(image.freeze())))
            }
            None => Ok(SourcePicture::Unchanged),
        }
    }
    fn reopen(&mut self) -> io::Result<()> {
        self.reopened.fetch_add(1, Ordering::SeqCst);
        let (lock, cvar) = &*self.queue;
        lock.lock().unwrap().push_back(Some(99));
        cvar.notify_all();
        Ok(())
    }
}

struct ActiveProbe;

impl StateProbe for ActiveProbe {
    fn session_active(&mut self) -> bool {
        true
    }
    fn on_secure_desktop(&mut self) -> bool {
        false
    }
    fn window_exists(&mut self) -> bool {
        true
    }
    fn window_minimized(&mut self) -> bool {
        false
    }
}

#[test]
fn win_fps_fix_task_exact_frame_wakes_sleeping_capture_via_open_poll() {
    let queue = Arc::new((Mutex::new(VecDeque::from([None])), Condvar::new()));
    let gpu_ready = Arc::new((Mutex::new(0usize), Condvar::new()));
    let acquires = Arc::new(AtomicUsize::new(0));
    let reopened = Arc::new(AtomicUsize::new(0));
    let grant = crate::screen::core::capture_test_support::grant(SIZE, None);
    let mut grabber = thread::start(
        Box::new(ExactRig {
            queue: queue.clone(),
            gpu_ready: gpu_ready.clone(),
            acquires: acquires.clone(),
            reopened: reopened.clone(),
            grant,
        }),
        Box::new(ActiveProbe),
        false,
    );
    // O-05: establish a 250 ms cadence (> MAX_BLOCK = 100 ms, within MAX_INTERVAL = 1 s)
    // with one clean poll per GPU picture so `screen-capture` sleeps with > 200 ms left
    // until `due` and only `open_poll` can wake it before `renew` at `MAX_BLOCK`.
    let first = grabber.capture_picture(false).unwrap();
    let first_poll = Instant::now();
    assert!(matches!(first, SourcePicture::Frame(Picture::Gpu(_))));
    {
        let (lock, cvar) = &*queue;
        lock.lock().unwrap().push_back(None);
        cvar.notify_all();
    }
    {
        let (ready_lock, ready_cvar) = &*gpu_ready;
        let mut seen = ready_lock.lock().unwrap();
        while *seen < 2 {
            seen = ready_cvar.wait(seen).unwrap();
        }
    }
    let wait_gap = Duration::from_millis(255)
        .saturating_sub(first_poll.elapsed())
        .max(Duration::from_millis(5));
    std::thread::sleep(wait_gap);
    let second = grabber.capture_picture(false).unwrap();
    assert!(matches!(second, SourcePicture::Frame(Picture::Gpu(_))));
    std::thread::sleep(Duration::from_millis(15));

    let before = acquires.load(Ordering::SeqCst);
    let feed_queue = queue.clone();
    let feeder = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(10));
        let (lock, cvar) = &*feed_queue;
        lock.lock().unwrap().push_back(Some(42));
        cvar.notify_all();
    });
    let exact = grabber.exact_frame(second).unwrap();
    feeder.join().unwrap();
    let SourceFrame::Frame(cpu) = exact else {
        panic!("expected exact CPU frame");
    };
    assert_eq!(cpu.view().row(0)[0], 42);
    assert_eq!(
        reopened.load(Ordering::SeqCst),
        0,
        "open_poll wake delivers the queued picture without reopening"
    );
    assert!(
        acquires.load(Ordering::SeqCst) > before,
        "exact_frame triggered a capture acquisition"
    );
    let totals = capture_counters().expect("active threaded grabber exposes counters");
    assert!(totals.acquires >= 3 && totals.frames >= 3);
}
