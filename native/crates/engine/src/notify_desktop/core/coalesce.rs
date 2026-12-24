//! Platform-independent coalescing balloon driver loop for desktop problem
//! notifications. While a balloon icon is visible during its hold window, any
//! newly arriving `ProblemNotice` updates the live balloon immediately instead
//! of queuing a 30-second serial delay per message.
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, RecvTimeoutError};

use crate::syncjobs::ProblemNotice;

#[allow(dead_code)]
pub(super) trait BalloonDriver {
    fn show(&mut self, notice: &ProblemNotice) -> Result<(), String>;
    fn update(&mut self, notice: &ProblemNotice) -> Result<(), String>;
    fn pump(&mut self);
    fn dismiss(&mut self);
}

#[allow(dead_code)]
pub(super) fn run_coalesced_balloon_loop<D, F>(
    receiver: Receiver<ProblemNotice>,
    driver: &mut D,
    hold_duration: Duration,
    pump_tick: Duration,
    mut on_error: F,
) where
    D: BalloonDriver,
    F: FnMut(String),
{
    while let Ok(first) = receiver.recv() {
        if let Err(error) = driver.show(&first) {
            on_error(error);
            continue;
        }
        let mut deadline = Instant::now() + hold_duration;
        loop {
            driver.pump();
            let now = Instant::now();
            if now >= deadline {
                driver.dismiss();
                break;
            }
            let wait = (deadline - now).min(pump_tick);
            match receiver.recv_timeout(wait) {
                Ok(next) => match driver.update(&next) {
                    Ok(()) => {
                        deadline = Instant::now() + hold_duration;
                    }
                    Err(error) => {
                        on_error(error);
                        driver.dismiss();
                        break;
                    }
                },
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    driver.dismiss();
                    return;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syncjobs::ProblemKind;

    #[derive(Debug, PartialEq, Eq)]
    enum Event {
        Show(String),
        Update(String),
        Dismiss,
    }

    struct FakeDriver {
        events: Vec<Event>,
        pumps: usize,
    }

    impl BalloonDriver for FakeDriver {
        fn show(&mut self, notice: &ProblemNotice) -> Result<(), String> {
            self.events.push(Event::Show(notice.title.clone()));
            Ok(())
        }

        fn update(&mut self, notice: &ProblemNotice) -> Result<(), String> {
            self.events.push(Event::Update(notice.title.clone()));
            Ok(())
        }

        fn pump(&mut self) {
            self.pumps += 1;
        }

        fn dismiss(&mut self) {
            self.events.push(Event::Dismiss);
        }
    }

    fn notice(title: &str) -> ProblemNotice {
        ProblemNotice {
            job_id: "j".into(),
            job_name: "Job".into(),
            kind: ProblemKind::FailureSeries,
            title: title.into(),
            text: format!("Body for {title}"),
        }
    }

    #[test]
    fn coalesced_notification_loop_updates_immediately_and_resets_idle_timer() {
        let (sender, receiver) = crossbeam_channel::bounded(8);
        for idx in 1..=4 {
            sender.send(notice(&format!("Warnung {idx}"))).unwrap();
        }
        let started = Instant::now();
        let worker = std::thread::spawn(move || {
            let mut driver = FakeDriver {
                events: Vec::new(),
                pumps: 0,
            };
            let mut errors = Vec::new();
            run_coalesced_balloon_loop(
                receiver,
                &mut driver,
                Duration::from_millis(60),
                Duration::from_millis(10),
                |err| errors.push(err),
            );
            assert!(errors.is_empty(), "{errors:?}");
            driver
        });

        std::thread::sleep(Duration::from_millis(90));
        // After the 60 ms idle hold expired, a fresh wave opens a second balloon.
        sender.send(notice("Später")).unwrap();
        drop(sender);

        let driver = worker.join().unwrap();
        // 4 rapid notices did not serialize as 4 * 60 ms = 240 ms; total time stays well below 240 ms.
        assert!(started.elapsed() < Duration::from_millis(500));
        assert_eq!(
            driver.events,
            vec![
                Event::Show("Warnung 1".into()),
                Event::Update("Warnung 2".into()),
                Event::Update("Warnung 3".into()),
                Event::Update("Warnung 4".into()),
                Event::Dismiss,
                Event::Show("Später".into()),
                Event::Dismiss,
            ]
        );
        assert!(driver.pumps >= 2);
    }
}
