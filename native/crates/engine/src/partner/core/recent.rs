//! The request IDs a coordinator already ran for one setup (plan C4
//! „Zustellung“): commands arrive at least once, each runs once. The last
//! 64 are kept.
use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

/// Request IDs kept per setup.
pub const RECENT_IDS: usize = 64;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RecentIds(VecDeque<String>);

impl RecentIds {
    pub fn contains(&self, request_id: &str) -> bool {
        self.0.iter().any(|known| known == request_id)
    }

    /// Records `request_id`; `false` when it was already there (the command
    /// ran before and must not run again).
    pub fn insert(&mut self, request_id: &str) -> bool {
        if self.contains(request_id) {
            return false;
        }
        self.0.push_back(request_id.to_string());
        while self.0.len() > RECENT_IDS {
            self.0.pop_front();
        }
        true
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
