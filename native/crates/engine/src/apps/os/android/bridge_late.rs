//! Timed-out launches may still settle an unknown receipt. A late reply
//! consumes no active admission and can be correlated at most once.
use std::collections::VecDeque;
use std::time::{Duration, Instant};

pub(super) const MAX_PENDING: usize = 64;
const LATE_WINDOW: Duration = Duration::from_secs(5 * 60);

pub(super) struct Replies<T>(VecDeque<(Instant, String, T)>);

impl<T> Default for Replies<T> {
    fn default() -> Self {
        Self(VecDeque::new())
    }
}

impl<T> Replies<T> {
    fn expire(&mut self, now: Instant) {
        while self.0.front().is_some_and(|(at, _, _)| {
            now.saturating_duration_since(*at) >= LATE_WINDOW
        }) {
            self.0.pop_front();
        }
    }

    pub(super) fn retain_for_reply(&mut self, challenge: String, attempt: T, now: Instant) {
        self.expire(now);
        if self.0.len() >= MAX_PENDING {
            self.0.pop_front();
        }
        self.0.push_back((now, challenge, attempt));
    }

    pub(super) fn take(&mut self, challenge: &str, now: Instant) -> Option<T> {
        self.expire(now);
        let index = self.0.iter().position(|(_, key, _)| key == challenge)?;
        self.0.remove(index).map(|(_, _, attempt)| attempt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apps_task_late_launch_replies_expire_and_evict_in_fifo_order() {
        let now = Instant::now();
        let mut replies = Replies::default();
        for index in 0..=MAX_PENDING {
            replies.retain_for_reply(index.to_string(), index, now);
        }
        assert_eq!(replies.0.len(), MAX_PENDING);
        assert_eq!(replies.take("0", now), None);
        assert_eq!(replies.take("1", now), Some(1));
        assert_eq!(replies.take("1", now), None);
        assert_eq!(replies.take("2", now + LATE_WINDOW), None);
        assert!(replies.0.is_empty());
    }
}
