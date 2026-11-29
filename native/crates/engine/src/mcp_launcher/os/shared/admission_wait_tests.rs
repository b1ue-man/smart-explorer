//! A runtime that takes longer than the former fixed 10 s to acknowledge its
//! admission is still waited for (field failure 2026-11-29: several agent
//! sessions starting at once, the launcher ended the runtime after 10 s and
//! Claude Code then skipped the server for 15 minutes).
use crate::mcp_launcher::os;
use std::process::Command;
use std::time::{Duration, Instant};

/// Set for the copy of this test binary that plays the slow runtime.
const SLOW_RUNTIME: &str = "SE_TEST_SLOW_RUNTIME";
/// Longer than the former limit of the admission wait.
const DELAY: Duration = Duration::from_secs(11);

#[test]
fn mcp_launcher_task_slow_runtime_admission_is_awaited() {
    if std::env::var_os(SLOW_RUNTIME).is_some() {
        return;
    }
    let exe = std::env::current_exe().unwrap();
    let mut command = Command::new(&exe);
    command
        .args([
            "--exact",
            "mcp_launcher::admission::admission_wait_tests::slow_runtime_helper",
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(SLOW_RUNTIME, "1");
    let image = std::fs::File::open(&exe).unwrap();
    let started = Instant::now();
    let mut child = os::spawn_verified(command, image, false, true, false)
        .unwrap_or_else(|error| panic!("a slow runtime start was refused: {error}"));
    assert!(
        started.elapsed() >= DELAY,
        "the runtime acknowledged before its delay ({:?})",
        started.elapsed()
    );
    let status = child.process.wait().unwrap();
    assert!(status.success(), "the slow runtime failed: {status:?}");
}

/// The slow runtime: acknowledges its admission after `DELAY`.
#[test]
#[ignore = "helper process of mcp_launcher_task_slow_runtime_admission_is_awaited; Suite crates-task"]
fn slow_runtime_helper() {
    if std::env::var_os(SLOW_RUNTIME).is_none() {
        return;
    }
    std::thread::sleep(DELAY);
    let (mut channel, _, mut acknowledgement) = os::take_admission_channel()
        .unwrap()
        .expect("started with an admission channel");
    os::acknowledge(acknowledgement.as_mut().unwrap_or(&mut channel)).unwrap();
}
