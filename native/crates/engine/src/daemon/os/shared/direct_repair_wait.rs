//! A Share configuration change of the worker waits for a running Direct
//! repair. After a pairing the reciprocal transport repair holds the node's
//! runtime transition slot for a few seconds, and a change in that time failed
//! at once with "Direct repair is active" (suite ai-plugin-task on 2026-11-29
//! and again on 2026-12-03: `se share grants exec enable` right after the
//! accept). The repair runs on the signal thread, so the worker retries from
//! its own thread instead of blocking that one.
use std::time::{Duration, Instant};

/// The error `ShareIrohNode::begin_runtime_transition` reports.
const REPAIR_ACTIVE: &str = "Direct repair is active";
/// Far above a repair's few seconds; the change fails with the repair's
/// message after it.
const REPAIR_WAIT: Duration = Duration::from_secs(30);
const PAUSE: Duration = Duration::from_millis(200);

pub(super) fn after_direct_repair<T>(
    attempt: impl FnMut() -> Result<T, String>,
) -> Result<T, String> {
    after_direct_repair_within(REPAIR_WAIT, PAUSE, attempt)
}

fn after_direct_repair_within<T>(
    limit: Duration,
    pause: Duration,
    mut attempt: impl FnMut() -> Result<T, String>,
) -> Result<T, String> {
    let deadline = Instant::now() + limit;
    loop {
        match attempt() {
            Err(error) if error.contains(REPAIR_ACTIVE) && Instant::now() < deadline => {
                std::thread::sleep(pause)
            }
            other => return other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A grant change right after a pairing waits for the repair, other
    /// errors return at once, and a repair beyond the limit names itself.
    #[test]
    fn direct_repair_task_configuration_change_waits_for_the_running_repair() {
        let pause = Duration::from_millis(1);
        let mut calls = 0;
        let waited = after_direct_repair_within(Duration::from_secs(5), pause, || {
            calls += 1;
            if calls < 3 {
                Err(format!("apply: {REPAIR_ACTIVE}"))
            } else {
                Ok(calls)
            }
        });
        assert_eq!(waited, Ok(3));
        let mut calls = 0;
        let other: Result<(), String> =
            after_direct_repair_within(Duration::from_secs(5), pause, || {
                calls += 1;
                Err("Share-Identitaet nicht verfuegbar".into())
            });
        assert_eq!(
            (other.unwrap_err().as_str(), calls),
            ("Share-Identitaet nicht verfuegbar", 1)
        );
        let endless: Result<(), String> =
            after_direct_repair_within(Duration::from_millis(20), pause, || {
                Err(REPAIR_ACTIVE.into())
            });
        assert_eq!(endless.unwrap_err(), REPAIR_ACTIVE);
    }
}
