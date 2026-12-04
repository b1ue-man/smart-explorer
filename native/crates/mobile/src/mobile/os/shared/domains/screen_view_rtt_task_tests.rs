//! Round-trip (`PONG` → `rttMs`), capture-takt `chain` camelCase fields, and
//! moved codec-offer test for the Android viewer bridge (plan 2026-12-04 M6).
use super::json_shapes::stats_fields;
use super::run::open_for_tests;
use super::*;
use crate::screen::core::frame_timing::ChainReport;
use crate::screen::core::wire_control::{HostStats, Pong};

/// The app's decoder list goes to the host through the core's `chosen_decoders`: under a
/// named codec it holds that codec alone, no tiles (the host reads the choice from it and
/// never replaces it); under „Automatisch“ the tiles stay the last fallback.
#[test]
fn wahlgilt_named_codec_offers_no_tiles_to_the_host() {
    use crate::screen::core::negotiate::CodecKind;
    let request = |codec: &str| {
        let args = json!({
            "codec": codec,
            "decoders": [
                { "codec": "h264", "profile": "high", "hardware": true },
                { "codec": "hevc", "profile": "main", "hardware": true },
                { "codec": "tiles" },
            ],
        });
        let (codec, decoder) = super::codecs::codec_args(&args).unwrap();
        crate::daemon::StreamRequest {
            expected_node: None,
            mode: SessionMode::View,
            source: None,
            decoders: super::codecs::decoders_arg(&args, SessionMode::View).unwrap(),
            display_size: None,
            frame_capabilities: None,
            max_fps: 30,
            max_rate_bps: None,
            codec,
            decoder,
            gop_continue: false,
            gop_continue_decoders: Vec::new(),
            virtual_display: None,
            delivery: None,
        }
        .chosen_decoders()
    };
    let kinds = |codec: &str| -> Vec<CodecKind> {
        request(codec).iter().map(|offer| offer.codec).collect()
    };
    assert_eq!(kinds("hevc"), vec![CodecKind::Hevc]);
    assert_eq!(kinds("h264"), vec![CodecKind::H264]);
    assert!(kinds("auto").contains(&CodecKind::Tiles));
    assert!(!kinds("sharp").contains(&CodecKind::Av1));
    assert_eq!(kinds("lossless"), vec![CodecKind::Tiles]);
}

#[test]
fn win_fps_fix_task_android_view_pong_populates_and_epoch_resets_rtt_ms() {
    let session = open_for_tests(SessionMode::View, None);
    session.begin_connection();
    assert_eq!(session.rtt_ms(), None);

    // 18.6 ms round trip minus 2.0 ms host turnaround = 16.6 ms -> 17 ms.
    let pong = Pong {
        sequence: 3,
        ping_sent_us: 1_000_000,
        received_us: 5_008_000,
        sent_us: 5_010_000,
    };
    session.note_pong(&pong, 1_018_600);
    assert_eq!(session.rtt_ms(), Some(17));

    let fields = stats_fields(
        &HostStats {
            chain: Some(ChainReport {
                fps_limit: Some("source".into()),
                capture_compositor_fps: Some(0),
                capture_acquires_fps: Some(76),
                capture_empty_polls_fps: Some(76),
                ..ChainReport::default()
            }),
            ..HostStats::default()
        },
        session.rtt_ms(),
    );
    assert_eq!(fields["rttMs"], 17);
    assert_eq!(fields["chain"]["fpsLimit"], "source");
    assert_eq!(fields["chain"]["captureCompositorFps"], 0);
    assert_eq!(fields["chain"]["captureAcquiresFps"], 76);
    assert_eq!(fields["chain"]["captureEmptyPollsFps"], 76);

    // A rebuilt host session (`Accepted` #2) clears the previous epoch's RTT.
    session.begin_connection();
    assert_eq!(session.rtt_ms(), None);
    let cleared = stats_fields(&HostStats::default(), session.rtt_ms());
    assert!(cleared["rttMs"].is_null());
    session.close();
}
