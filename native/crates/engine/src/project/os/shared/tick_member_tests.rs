//! The member's tick against a hub that does not answer (plan C9 „nur
//! kurze Schritte“; Tor 2 after round 3): the member opens the hub's
//! location within [`READ_LIMIT`] for the reply and for the heartbeat, and
//! while an earlier open still runs it does not wait at all.
use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::tick_tests::publish_beat;
use super::*;
use crate::project::os::member_open::{self, STILL_OPENING};
use crate::project::os::member_reply::Polled;
use crate::project::os::test_pair::{cleanup, pair};

#[test]
fn project_sync_task_member_tick_waits_for_the_hub_at_most_its_limit() {
    let dir = tempfile::tempdir().unwrap();
    let pair = pair(dir.path());
    let id = pair.member_record.id.clone();
    publish_beat(&pair, now_ms());
    let location = pair.member_record.hub_location().unwrap().to_owned();
    // An open of the hub's location that does not answer, like a Share
    // connection attempt to an unreachable device (up to 45 s).
    let (release, hold) = mpsc::channel::<()>();
    let key = member_open::claim_key(&pair.member_record.hub_device_id, &location);
    let held = member_open::within(&key, Duration::from_millis(50), move || {
        let _ = hold.recv_timeout(Duration::from_secs(30));
        Ok(())
    });
    assert!(held.is_err(), "{held:?}");

    // The reply poll, the heartbeat and a whole pass of the member's tick
    // go on without waiting for it.
    let started = Instant::now();
    assert_eq!(
        member_reply::poll_within(&pair.member, &pair.member_record, READ_LIMIT),
        Ok(Polled::Unreadable(STILL_OPENING.to_owned()))
    );
    watch_heartbeat(&pair.member, &pair.member_record).unwrap();
    let _ = background_tick(&pair.member, false, false);
    let waited = started.elapsed();
    assert!(waited < Duration::from_secs(2), "{waited:?}");
    let work = pair.member.store.work_file(&id).unwrap();
    assert_eq!(work.hub_beat_seq, 0, "the heartbeat was not read");

    // Once the open ended, the member reads the hub again.
    release.send(()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while pair.member.store.work_file(&id).unwrap().hub_beat_seq == 0 {
        assert!(Instant::now() < deadline, "the heartbeat was never read");
        std::thread::sleep(Duration::from_millis(10));
        watch_heartbeat(&pair.member, &pair.member_record).unwrap();
    }
    let polled = member_reply::poll_within(&pair.member, &pair.member_record, READ_LIMIT);
    assert!(
        matches!(polled, Ok(Polled::Missing | Polled::Unchanged)),
        "{polled:?}"
    );
    cleanup(&pair);
}
