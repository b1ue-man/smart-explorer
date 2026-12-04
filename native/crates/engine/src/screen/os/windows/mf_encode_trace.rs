//! Input-credit wait and throttled 64-sample sub-stage timing of the
//! asynchronous Media Foundation hardware encoder (`mf_encoder.rs`, plan
//! 2026-12-04 M3). Heap-free on the frame path; logs nearest-rank p50/p95
//! every 120 encoded frames (at most once every 5 s) to `stderr`.
use std::io;
use std::time::{Duration, Instant};

use super::{AsyncEncoder, Event};

const TRACE_WINDOW: usize = 64;
const LOG_EVERY_FRAMES: u32 = 120;
const LOG_MIN_GAP: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct StageSample {
    pub(super) need_input_us: u64,
    pub(super) sample_submit_us: u64,
    pub(super) have_output_us: u64,
    pub(super) process_output_us: u64,
}

pub(super) struct EncodeTrace {
    samples: [StageSample; TRACE_WINDOW],
    len: usize,
    next: usize,
    since_log: u32,
    last_log: Option<Instant>,
}

impl Default for EncodeTrace {
    fn default() -> Self {
        Self {
            samples: [StageSample::default(); TRACE_WINDOW],
            len: 0,
            next: 0,
            since_log: 0,
            last_log: None,
        }
    }
}

pub(super) fn micros(duration: Duration) -> u64 {
    u64::try_from(duration.as_micros()).unwrap_or(u64::MAX)
}

fn percentiles(values: &mut [u64]) -> (u64, u64) {
    if values.is_empty() {
        return (0, 0);
    }
    values.sort_unstable();
    let rank = |share: usize| {
        let index = (values.len() * share).div_ceil(100);
        values[index.clamp(1, values.len()) - 1]
    };
    (rank(50), rank(95))
}

impl EncodeTrace {
    pub(super) fn reset(&mut self) {
        self.len = 0;
        self.next = 0;
        self.since_log = 0;
    }

    pub(super) fn record(&mut self, sample: StageSample, name: &str) {
        if let Some(line) = self.record_at(sample, Instant::now(), name) {
            eprintln!("{line}");
        }
    }

    fn record_at(&mut self, sample: StageSample, now: Instant, name: &str) -> Option<String> {
        self.samples[self.next] = sample;
        self.next = (self.next + 1) % TRACE_WINDOW;
        self.len = (self.len + 1).min(TRACE_WINDOW);
        self.since_log = self.since_log.saturating_add(1);
        let due = self.since_log >= LOG_EVERY_FRAMES
            && self
                .last_log
                .is_none_or(|last| now.saturating_duration_since(last) >= LOG_MIN_GAP);
        if !due {
            return None;
        }
        self.since_log = 0;
        self.last_log = Some(now);
        let mut need = [0u64; TRACE_WINDOW];
        let mut submit = [0u64; TRACE_WINDOW];
        let mut have = [0u64; TRACE_WINDOW];
        let mut proc_out = [0u64; TRACE_WINDOW];
        for index in 0..self.len {
            let item = self.samples[index];
            need[index] = item.need_input_us;
            submit[index] = item.sample_submit_us;
            have[index] = item.have_output_us;
            proc_out[index] = item.process_output_us;
        }
        let (need_p50, need_p95) = percentiles(&mut need[..self.len]);
        let (sub_p50, sub_p95) = percentiles(&mut submit[..self.len]);
        let (have_p50, have_p95) = percentiles(&mut have[..self.len]);
        let (out_p50, out_p95) = percentiles(&mut proc_out[..self.len]);
        Some(format!(
            "screen encoder {name} stages (n={}): need_input_us={need_p50}/{need_p95} \
             sample_submit_us={sub_p50}/{sub_p95} have_output_us={have_p50}/{have_p95} \
             process_output_us={out_p50}/{out_p95}",
            self.len
        ))
    }
}

impl AsyncEncoder {
    /// Waits for `METransformNeedInput` unless a credit is left.
    pub(super) fn await_input(&mut self, deadline: Instant) -> io::Result<()> {
        while self.credits == 0 {
            match self.next_event(deadline)? {
                Event::NeedInput => {
                    self.credits = self
                        .credits
                        .checked_add(1)
                        .ok_or_else(|| io::Error::other("MF input credit overflow"))?
                }
                Event::HaveOutput => {
                    return Err(io::Error::other(
                        "the hardware encoder gave a picture without its frame",
                    ))
                }
                Event::Other => (),
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn win_fps_fix_task_mf_encode_trace_percentiles_throttle_and_reset() {
        assert_eq!(super::super::EVENT_DEADLINE, Duration::from_secs(2));
        let start = Instant::now();
        let mut trace = EncodeTrace::default();
        for i in 1..=119u64 {
            let sample = StageSample {
                need_input_us: i * 10,
                sample_submit_us: i * 20,
                have_output_us: i * 100,
                process_output_us: i * 5,
            };
            assert!(trace.record_at(sample, start, "Test MFT").is_none());
        }
        // Frame 120 emits the latest 64 samples (57..=120): p50 is rank 32 (= 88), p95 is rank 61 (= 117).
        let line = trace
            .record_at(
                StageSample {
                    need_input_us: 1200,
                    sample_submit_us: 2400,
                    have_output_us: 12_000,
                    process_output_us: 600,
                },
                start,
                "Test MFT",
            )
            .expect("120th frame emits stage trace");
        assert!(line.contains("n=64"), "{line}");
        assert!(line.contains("need_input_us=880/1170"), "{line}");
        assert!(line.contains("sample_submit_us=1760/2340"), "{line}");
        assert!(line.contains("have_output_us=8800/11700"), "{line}");
        assert!(line.contains("process_output_us=440/585"), "{line}");

        // Another 120 frames within 2 s stay throttled (< 5 s); at 5 s the next frame logs.
        let sample = StageSample {
            need_input_us: 50,
            sample_submit_us: 60,
            have_output_us: 700,
            process_output_us: 80,
        };
        for _ in 0..120 {
            assert!(trace
                .record_at(sample, start + Duration::from_secs(2), "Test MFT")
                .is_none());
        }
        assert!(trace
            .record_at(sample, start + Duration::from_secs(5), "Test MFT")
            .is_some());

        trace.reset();
        assert_eq!((trace.len, trace.next, trace.since_log), (0, 0, 0));
    }
}
