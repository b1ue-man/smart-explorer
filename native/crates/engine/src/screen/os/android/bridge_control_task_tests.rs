//! Regression tests for Android prepared input sinks, accessibility limits,
//! and single-finger touch move coalescing (M-C1).
use super::*;
use crate::screen::core::input_model::TouchPhase;

#[test]
fn screen_task_android_prepared_sink_limits_and_touch_merge() {
    let _guard = fresh();

    // M-C1.5: accessibility limits appear only when accessibility is off/restricted.
    register_app("off");
    assert!(BridgeBackend
        .limits()
        .iter()
        .any(|l| l == "android_accessibility_off"));
    register_app("restricted");
    assert!(BridgeBackend
        .limits()
        .iter()
        .any(|l| l == "android_accessibility_restricted"));
    register_app("on");
    assert!(!BridgeBackend
        .limits()
        .iter()
        .any(|l| l.starts_with("android_accessibility_")));

    // M-C1.1 + M-C1.3: AndroidPrepared exposes a session-bound sink BEFORE
    // activation, disables stale-reference masking, and checks its own channel.
    let (prepared_a, _adm_a) = prepare();
    let (prepared_b, _adm_b) = prepare();
    let sink_a = prepared_a
        .input_sink()
        .expect("AndroidPrepared exposes input_sink before activation");
    let sink_b = prepared_b
        .input_sink()
        .expect("second AndroidPrepared exposes input_sink");
    assert!(!sink_a.checks_reference_generation());

    let ids: Vec<u64> = channels::channels().iter().map(|c| c.id).collect();
    assert_eq!(ids.len(), 2);
    let (id_a, _id_b) = (ids[0], ids[1]);
    // Only channel A is ready: sink_b must NOT inject via channel A's readiness.
    ready(id_a, true);
    let text = [InputEvent::Text { text: "ok".into() }];
    assert_eq!(
        sink_b.inject(&text, 1, true),
        Err(ControlBlock::ControlUnavailable)
    );
    assert_eq!(sink_a.inject(&text, 1, true), Ok(()));
    let queued = drain(channels::INPUT_CHANNEL);
    assert_eq!(queued.len(), 1);
    assert!(
        queued[0].contains(&format!("\"session\":{id_a}")),
        "expected session {id_a}, got {}",
        queued[0]
    );

    // M-C1.4: single-finger TouchPhase::Move batches coalesce above MERGE_FROM,
    // while Start/End and multi-touch batches stay intact.
    for step in 0..160u16 {
        let ev = [InputEvent::Touch {
            id: 0,
            phase: TouchPhase::Move,
            x: step * 10,
            y: 500,
        }];
        assert_eq!(sink_a.inject(&ev, 1, true), Ok(()));
    }
    let multi = [
        InputEvent::Touch {
            id: 0,
            phase: TouchPhase::Move,
            x: 100,
            y: 200,
        },
        InputEvent::Touch {
            id: 1,
            phase: TouchPhase::Move,
            x: 300,
            y: 400,
        },
    ];
    let end = [InputEvent::Touch {
        id: 0,
        phase: TouchPhase::End,
        x: 1600,
        y: 500,
    }];
    assert_eq!(sink_a.inject(&multi, 1, true), Ok(()));
    assert_eq!(sink_a.inject(&end, 1, true), Ok(()));
    let batches = drain(channels::INPUT_CHANNEL);
    assert!(
        batches.len() <= 16,
        "single-finger touch moves should coalesce, got {} batches",
        batches.len()
    );
    assert!(batches.iter().any(|b| b.contains("\"id\":1")));
    assert!(batches.last().is_some_and(|b| b.contains("\"end\"")));
}
