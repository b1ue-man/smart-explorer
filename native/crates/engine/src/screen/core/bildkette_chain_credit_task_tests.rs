//! Task suite „Bildkette“ BK3b (plan 2026-11-14 B-27): the daemon grants a
//! self-paced host process its next credit when credit frees (an answered
//! picture, an acknowledgement after a refused one), not per tick of the
//! session loop, and its frame clock no longer rounds the host process's
//! cadence. Not registered yet (`docs/tests/register.tsv`): the manager adds
//! the rows.
use super::Chain;

fn chain(self_paced: bool, ready: bool, freed: bool) -> Chain {
    Chain {
        self_paced,
        ready,
        freed,
    }
}

#[test]
fn bildkette_task_chain_credit_follows_the_answer_not_the_tick() {
    // The stage answered its credit: the next one goes at once.
    assert!(chain(true, true, false).starts());
    // Pacer or sender budget refused it: nothing until an acknowledgement
    // frees the queue (no spinning on the refusal) ...
    assert!(!chain(true, false, false).starts());
    assert!(!chain(true, false, false).freed_idle(false));
    // ... and then at once, unless an operation runs (its end decides).
    assert!(chain(true, false, true).starts());
    assert!(chain(true, false, true).freed_idle(false));
    assert!(!chain(true, false, true).freed_idle(true));
    // A stage that captures on request keeps the tick of the session loop.
    assert!(!chain(false, true, true).starts());
    assert!(!chain(false, true, true).freed_idle(false));
}

/// Source text of the daemon's pipeline and session loop.
fn source(name: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src/screen/core")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

#[test]
fn bildkette_task_chain_session_tick_no_longer_rounds_a_self_paced_rate() {
    let produce = source("host_pipeline_produce.rs");
    // The frame clock gates only a stage that captures on request.
    assert!(produce.contains("if !self.self_paced && !self.clock.take(now)"));
    // The cadence still goes to the host process with every credit (B-02).
    assert!(produce.contains("cadence_fps: (1_000_000 / self.clock.interval_us().max(1))"));
    // Pacer and sender budget still decide before every credit.
    assert!(produce.contains("self.pacer.decide(now, target, path, rtt_us)"));
    // Unthrottled (2026-11-25) the budget gets a rate that holds nothing back.
    assert!(produce.contains("self.sender.admit(admit_bps, path, rtt_us, now, keyframe)"));
    let session = source("host_session.rs");
    // The end of a picture operation, not the next tick, starts the next.
    assert!(session.contains("if missed_tick || self.pipeline.chained()"));
    assert!(session.contains("self.pipeline.credit_freed()"));
    assert!(session.contains("self.pipeline.begin_chained()"));
}

#[test]
fn win_fps_fix_task_overtaken_snapshot_requeues_only_on_error_not_after_finish() {
    use std::io;
    use std::sync::atomic::AtomicU32;
    use std::sync::Arc;
    use std::time::Duration;

    use crate::screen::core::host_backend::{
        ScreenEncoder, ScreenHostBackend, ScreenSource, SourceFrame, SourceRefusal,
    };
    use crate::screen::core::host_pipeline::{
        Pipeline, PipelineActor, PipelineError, WorkCompletion,
    };
    use crate::screen::core::input_model::{InputCapabilities, InputEvent};
    use crate::screen::core::negotiate::{
        negotiate_for_contract, CodecChoice, CodecOffer, CodecPreference,
    };
    use crate::screen::core::pixel_convert::FrameSize;
    use crate::screen::core::screen_metadata_runtime_fixtures as fixtures;
    use crate::screen::core::window_list::{ListSource, MonitorInfo, SourceId, WindowList};
    use crate::screen::core::wire_control::ControlBlock;
    use crate::screen::core::wire_hello::HostPlatform;

    struct TestSource;
    impl ScreenSource for TestSource {
        fn size(&self) -> FrameSize {
            FrameSize::new(640, 360)
        }
        fn capture(&mut self, _frame_id: u64, _keyframe: bool) -> io::Result<SourceFrame> {
            Err(io::Error::other("unused"))
        }
    }

    struct TestBackend;
    impl ScreenHostBackend for TestBackend {
        fn platform(&self) -> HostPlatform {
            HostPlatform::Windows
        }
        fn graphical_session(&self) -> bool {
            true
        }
        fn monitors(&self) -> Vec<MonitorInfo> {
            Vec::new()
        }
        fn encoders(&self) -> Vec<CodecOffer> {
            vec![CodecOffer::tiles()]
        }
        fn input(&self) -> InputCapabilities {
            InputCapabilities::default()
        }
        fn limits(&self) -> Vec<String> {
            Vec::new()
        }
        fn windows(&self) -> io::Result<WindowList> {
            Ok(WindowList {
                windows: Vec::new(),
                apps: Vec::new(),
                list_source: ListSource::Unknown,
                limits: Vec::new(),
            })
        }
        fn open_source(
            &self,
            _source: &SourceId,
            _wanted: Option<FrameSize>,
        ) -> Result<Box<dyn ScreenSource>, SourceRefusal> {
            Err(SourceRefusal::new("unused"))
        }
        fn open_encoder(
            &self,
            _choice: &CodecChoice,
            _size: FrameSize,
        ) -> io::Result<Box<dyn ScreenEncoder>> {
            Err(io::Error::other("unused"))
        }
        fn inject(&self, _events: &[InputEvent]) -> Result<(), ControlBlock> {
            Ok(())
        }
    }

    fixtures::run(true, async {
        tokio::time::timeout(Duration::from_secs(10), async {
            let link = fixtures::link().await;
            let tiles = [CodecOffer::tiles()];
            let choice = negotiate_for_contract(&tiles, &tiles, CodecPreference::Auto, None)[0];
            let pipeline = Pipeline::new(
                Arc::new(TestBackend),
                Box::new(TestSource),
                choice,
                &link.host,
                30,
                None,
                Arc::new(AtomicU32::new(0)),
            );
            let mut actor = PipelineActor::new(pipeline, link.host.clone());
            let full = Some(FrameSize::new(640, 360));
            let small = Some(FrameSize::new(320, 200));

            // 1. Overtaken `Snapshot(Err(_))` maps to `Interrupted` and re-queues `job_snapshot`.
            let p = actor.pipeline.take().unwrap();
            actor.job_epoch = actor.work.epoch();
            actor.job_snapshot = Some(full);
            actor.work.interrupt();
            let err = PipelineError::capture(io::Error::other("aborted before finish"));
            actor.settle(Ok((p, WorkCompletion::Snapshot(Err(err)))));
            assert!(actor.completion.is_none());
            assert_eq!(actor.pending.snapshot, Some(full));
            assert_eq!(actor.job_snapshot, None);

            // 2. Overtaken `Snapshot(Ok(()))` (already sent via `gop.finish()`) stays `Ok(())`
            // and never re-queues `job_snapshot` (nor overwrites a newly queued snapshot).
            actor.pending.snapshot = None;
            let p = actor.pipeline.take().unwrap();
            actor.job_epoch = actor.work.epoch();
            actor.job_snapshot = Some(full);
            actor.work.interrupt();
            actor.settle(Ok((p, WorkCompletion::Snapshot(Ok(())))));
            assert!(matches!(
                actor.completion.take(),
                Some(WorkCompletion::Snapshot(Ok(())))
            ));
            assert_eq!(actor.pending.snapshot, None);
            assert_eq!(actor.job_snapshot, None);

            actor.pending.snapshot = Some(small);
            let p = actor.pipeline.take().unwrap();
            actor.job_epoch = actor.work.epoch();
            actor.job_snapshot = Some(full);
            actor.work.interrupt();
            actor.settle(Ok((p, WorkCompletion::Snapshot(Ok(())))));
            assert!(matches!(
                actor.completion.take(),
                Some(WorkCompletion::Snapshot(Ok(())))
            ));
            assert_eq!(actor.pending.snapshot, Some(small));

            drop(actor);
            link.close().await;
        })
        .await
        .expect("snapshot overtake test deadline");
    });
}
