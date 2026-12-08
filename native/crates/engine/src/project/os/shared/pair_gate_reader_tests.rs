//! A run reads a member while the tick's open of the same location hangs
//! (Tor 2 R24-B-01): only the tick's own opens go through `member_open`; a
//! run opens the location itself, so a running open of the tick never makes
//! a reachable member „nicht lesbar – übersprungen“ for it.
use std::sync::atomic::AtomicBool;
use std::sync::mpsc;
use std::time::Duration;

use super::*;
use crate::project::core::work::WorkState;
use crate::project::os::member_open::{self, STILL_OPENING};
use crate::project::os::start::start_in;
use crate::project::os::submit::submit_in;
use crate::project::os::test_pair::{cleanup, pair_with, waits};
use crate::project::os::{member_reply, requests, tick};
use crate::syncjobs::Runner;

#[test]
fn project_sync_task_run_reads_a_member_while_the_tick_opens_it() {
    let dir = tempfile::tempdir().unwrap();
    let pair = pair_with(dir.path(), &["src", "docs"]);
    let cancel = AtomicBool::new(false);
    start_in(&pair.member, "Demo", "Parser", "Fehler", waits(), &cancel).unwrap();
    for folder in ["src", "docs"] {
        std::fs::write(pair.member_root.join(folder).join("b.txt"), folder).unwrap();
    }
    let report = submit_in(&pair.member, "Demo", Duration::ZERO, &cancel).unwrap();
    assert!(
        matches!(report.state, WorkState::Submitted { .. }),
        "{report:?}"
    );
    // The hub's tick reads X and queues its submit request.
    let outcome = tick::background_tick(&pair.hub, false, false);
    assert_eq!(outcome.queued.len(), 1, "{outcome:?}");
    let queued = &outcome.queued[0];

    // Then an open of X's location by the tick hangs, like a Share
    // connection attempt.
    let member = &pair.hub_record.members[0];
    let key = member_open::claim_key(&member.device_id, &member.location);
    let (release, hold) = mpsc::channel::<()>();
    let held = member_open::within(&key, Duration::from_millis(50), move || {
        let _ = hold.recv_timeout(Duration::from_secs(60));
        Ok(())
    });
    assert!(held.is_err(), "{held:?}");

    // The run of the request reads X before and after each of its two
    // pairs and runs both; the service's 30-s memory stays clear.
    let ran = crate::daemon::job_project::with_project_lock(
        &pair.hub_record.id,
        Duration::from_secs(5),
        &cancel,
        |guard| {
            requests::execute(
                &pair.hub,
                &pair.hub_record,
                &queued.device_id,
                &queued.requests,
                false,
                Runner::Daemon,
                guard,
                &cancel,
            )
        },
    )
    .unwrap()
    .unwrap();
    assert_eq!(ran, 1);
    for folder in ["src", "docs"] {
        let copied = std::fs::read(pair.hub_root.join(folder).join("b.txt")).unwrap();
        assert_eq!(copied, folder.as_bytes(), "{folder}");
    }
    assert!(recently_unreadable(&member.device_id).is_none());
    member_reply::poll(&pair.member, &pair.member_record).unwrap();
    let work = pair.member.store.work_file(&pair.member_record.id).unwrap();
    assert_eq!(work.state, WorkState::Idle, "{work:?}");
    assert!(
        work.results.last().is_some_and(|result| result.ok),
        "{work:?}"
    );

    // Only the tick's own opens wait for it.
    let again = member_open::open_within(
        &member.device_id,
        &member.location,
        Duration::from_millis(50),
    );
    assert_eq!(again.err().as_deref(), Some(STILL_OPENING));
    release.send(()).unwrap();
    cleanup(&pair);
}
