//! The time limit of opening another device's location (plan C9; Tor 2
//! R23-B-01).
use std::time::{Duration, Instant};

use super::{within, STILL_OPENING};

#[test]
fn project_sync_task_member_open_waits_at_most_its_limit_and_once_per_device() {
    // A key of its own: the set of running opens belongs to the process.
    let device = super::claim_key(&format!("dev-open-{}", std::process::id()), "/p");
    let (release, wait) = std::sync::mpsc::channel::<()>();
    let started = Instant::now();
    let slow = within(&device, Duration::from_millis(100), move || {
        let _ = wait.recv_timeout(Duration::from_secs(30));
        Ok(1)
    });
    let waited = started.elapsed();
    let error = slow.expect_err("the open outlives its limit");
    assert!(error.contains("keine Antwort binnen 100 ms"), "{error}");
    assert!(waited < Duration::from_secs(5), "{waited:?}");
    // While it runs the same key is not opened a second time.
    assert_eq!(
        within(&device, Duration::from_secs(5), || Ok(2)),
        Err(STILL_OPENING.to_owned())
    );
    // Another key never waits; once the open ended, the key opens again.
    assert_eq!(
        within("dev-open-other", Duration::from_secs(5), || Ok(3)),
        Ok(3)
    );
    release.send(()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        match within(&device, Duration::from_secs(5), || Ok(4)) {
            Ok(value) => break assert_eq!(value, 4),
            Err(error) if error == STILL_OPENING && Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(error) => panic!("{error}"),
        }
    }
    // An error of the open is its answer.
    assert_eq!(
        within::<()>(&device, Duration::from_secs(5), || Err(
            "nicht verbunden".into()
        )),
        Err("nicht verbunden".to_owned())
    );
}
