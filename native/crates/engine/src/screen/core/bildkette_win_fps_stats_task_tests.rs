//! Plan 2026-12-04 M6 (including R3-2): `CAPTURE_COUNTERS` wire roundtrip,
//! `StreamWire` backward compatibility, elapsed-time capture-thread rates
//! (`Δzähler × 1_000_000 / Δt_µs`, `> 2.5 s` staleness), and `pong_rtt_ms`.
use super::*;
use crate::screen::core::frame_timing::CaptureThreadTotals;
use crate::screen::core::host_stage::StageRequest;
use crate::screen::core::metrics::pong_rtt_ms;
use crate::screen::core::negotiate::{CodecChoice, CodecKind};
use crate::screen::core::pixel_convert::{FrameSize, MAX_FRAME_PIXELS};
use crate::screen::core::wire_control::Pong;
use crate::screen::core::worker_wire::{
    decode_capture_counters, read_message, send_capture_counters, tag_limit, StreamOrder,
    WorkerRequest, CAPTURE_COUNTERS, STREAM,
};

fn base_rates() -> RateFacts {
    RateFacts {
        target_fps: 76,
        wanted_fps: 120,
        capacity_fps: Some(76),
        sent_fps: 76,
        target_bps: 20_000_000,
        ceiling_bps: 20_000_000,
        user_ceiling_bps: None,
        back_pressure: false,
        resets: 0,
        limit: None,
        encoder_bps: None,
        honour: None,
    }
}

#[test]
fn win_fps_fix_task_capture_counters_wire_and_r3_2_elapsed_rates() {
    assert_eq!(tag_limit(CAPTURE_COUNTERS), Some(24));
    let sample = CaptureThreadTotals {
        acquires: 77,
        frames: 76,
        empty_polls: 1,
    };
    let mut buf = Vec::new();
    send_capture_counters(&mut buf, sample).unwrap();
    let mut cursor = std::io::Cursor::new(buf);
    let (tag, payload) = read_message(&mut cursor).unwrap().unwrap();
    assert_eq!(tag, CAPTURE_COUNTERS);
    assert_eq!(decode_capture_counters(&payload).unwrap(), sample);
    assert!(decode_capture_counters(&payload[..23]).is_err());

    // StreamWire backward compatibility: omitted `capture_counters` decodes as `false`.
    let order = StreamOrder {
        request: StageRequest {
            frame_id: 1,
            frame_contract: None,
            visible_rects: None,
            keyframe: true,
            target_bps: 1_000_000,
            size: FrameSize::new(64, 64),
            choice: CodecChoice {
                codec: CodecKind::Tiles,
                profile: None,
                encoder_hardware: false,
                decoder_hardware: false,
                max_size: FrameSize::MAX,
                max_pixels: MAX_FRAME_PIXELS,
                max_macroblocks_per_second: None,
            },
            encoder_epoch: 1,
            fps: 60,
        },
        granted: 1,
        ahead: 0,
        key_serial: 1,
        cadence_fps: 60,
        recover_serial: 0,
        last_good: 0,
        quality_target: None,
        capture_counters: true,
    };
    let (tag, encoded) = WorkerRequest::Stream(order.clone()).encode().unwrap();
    assert_eq!(
        WorkerRequest::decode(tag, &encoded).unwrap(),
        WorkerRequest::Stream(order.clone())
    );
    let mut legacy: serde_json::Value = serde_json::from_slice(&encoded).unwrap();
    legacy.as_object_mut().unwrap().remove("capture_counters");
    let decoded = WorkerRequest::decode(STREAM, &serde_json::to_vec(&legacy).unwrap()).unwrap();
    assert_eq!(
        decoded,
        WorkerRequest::Stream(StreamOrder {
            capture_counters: false,
            ..order
        })
    );

    // R3-2 + N-03 + N-09: 1.013 s intervals, 2 s gap without false None or doubled rate,
    // > 2.5 s staleness -> None, and saturating_sub on grabber reset.
    let mut meter = ChainMeter::default();
    let r = base_rates();
    assert_eq!(meter.report_at(&r, 1_000_000).capture_acquires_fps, None);
    meter.on_capture_counters(
        CaptureThreadTotals {
            acquires: 0,
            frames: 0,
            empty_polls: 0,
        },
        1_000_000,
    );
    assert_eq!(meter.report_at(&r, 1_000_000).capture_acquires_fps, None);
    meter.on_capture_counters(
        CaptureThreadTotals {
            acquires: 77,
            frames: 77,
            empty_polls: 0,
        },
        2_013_000,
    );
    let s1 = meter.report_at(&r, 2_013_000);
    assert_eq!(
        (
            s1.capture_compositor_fps,
            s1.capture_acquires_fps,
            s1.capture_empty_polls_fps,
        ),
        (Some(76), Some(76), Some(0))
    );
    // 2 s gap before next snapshot: stays reported (<= 2.5 s), then 152 ticks over 2 s = 76/s.
    assert_eq!(
        meter.report_at(&r, 4_013_000).capture_acquires_fps,
        Some(76)
    );
    meter.on_capture_counters(
        CaptureThreadTotals {
            acquires: 229,
            frames: 77,
            empty_polls: 152,
        },
        4_013_000,
    );
    let s2 = meter.report_at(&r, 6_513_000);
    assert_eq!(
        (
            s2.capture_compositor_fps,
            s2.capture_acquires_fps,
            s2.capture_empty_polls_fps,
        ),
        (Some(0), Some(76), Some(76))
    );
    let stale = meter.report_at(&r, 6_513_001);
    assert_eq!(
        (
            stale.capture_compositor_fps,
            stale.capture_acquires_fps,
            stale.capture_empty_polls_fps,
        ),
        (None, None, None)
    );
    // O-06: after a pause > 2.5 s (3.5 s here), `counters_prev` is discarded so the first
    // snapshot re-anchors without reporting a rate diluted across the pause.
    meter.on_capture_counters(
        CaptureThreadTotals {
            acquires: 305,
            frames: 153,
            empty_polls: 152,
        },
        7_513_000,
    );
    assert_eq!(meter.report_at(&r, 7_513_000).capture_acquires_fps, None);
    meter.on_capture_counters(
        CaptureThreadTotals {
            acquires: 381,
            frames: 229,
            empty_polls: 152,
        },
        8_513_000,
    );
    assert_eq!(
        meter.report_at(&r, 8_513_000).capture_acquires_fps,
        Some(76)
    );
    // Grabber reset to 0 within <= 2.5 s (`N-09`): saturating_sub avoids underflow.
    meter.on_capture_counters(
        CaptureThreadTotals {
            acquires: 10,
            frames: 10,
            empty_polls: 0,
        },
        9_513_000,
    );
    assert_eq!(meter.report_at(&r, 9_513_000).capture_acquires_fps, Some(0));
    meter.on_capture_counters(
        CaptureThreadTotals {
            acquires: 86,
            frames: 86,
            empty_polls: 0,
        },
        10_513_000,
    );
    assert_eq!(
        meter.report_at(&r, 10_513_000).capture_acquires_fps,
        Some(76)
    );
}

#[test]
fn win_fps_fix_task_pong_rtt_ms_rounds_and_ignores_backwards_clocks() {
    let sample = |ping_sent_us, received_us, sent_us| Pong {
        sequence: 1,
        ping_sent_us,
        received_us,
        sent_us,
    };
    assert_eq!(pong_rtt_ms(&sample(1_000, 5_000, 6_000), 14_400), Some(12));
    assert_eq!(pong_rtt_ms(&sample(1_000, 5_000, 6_000), 14_500), Some(13));
    assert_eq!(pong_rtt_ms(&sample(10_000, 5_000, 6_000), 9_000), None);
    assert_eq!(pong_rtt_ms(&sample(1_000, 6_000, 5_000), 15_000), None);
}
