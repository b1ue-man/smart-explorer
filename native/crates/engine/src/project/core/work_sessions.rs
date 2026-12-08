//! The sessions of agent hosts that take part in a work order (plan C6;
//! split from `work.rs`): their marks, the order a state concerns, which
//! marks a start or submit binds and the key of open conflicts (Tor 2
//! R3-B-01, R32-N-01, R32-N-02).
use serde::{Deserialize, Serialize};

use super::{WorkFile, WorkState};

/// [`SessionMark::order`] of a session that called `project start`, or
/// `project submit` without a running order, before the order runs; the
/// start or the submit binds it to its order (Tor 2 R3-B-01, R32-N-01).
pub const STARTING_ORDER: i64 = -1;

/// How long an open mark ([`STARTING_ORDER`]) waits for the start or submit
/// that binds it (Tor 2 R32-N-02): a start or submit binds only a younger
/// one and drops an older one, and the stop hook keeps another session's
/// open mark no longer. The hook notes the mark before the host asks the
/// user to allow the call, so the time covers that question as well.
pub const STARTING_MAX_MS: i64 = 60 * 60 * 1000;

/// A session of an agent host that works on the order (C6).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionMark {
    pub session_id: String,
    /// The order the session takes part in ([`WorkFile::order_key`] when it
    /// was noted; [`STARTING_ORDER`] until its start or submit binds it; 0 =
    /// none). A mark of an earlier order holds the session no more
    /// (R3-B-01).
    #[serde(default)]
    pub order: i64,
    /// `claude` or `codex`.
    #[serde(default)]
    pub host: String,
    /// Consecutive stop blocks without a project action of this session.
    #[serde(default)]
    pub stop_blocks: u32,
    /// `wait` was called: the next stop passes once.
    #[serde(default)]
    pub free_next_stop: bool,
    #[serde(default)]
    pub last_ms: i64,
    /// Last time the stop hook let this session stop after
    /// `MAX_STOP_BLOCKS` blocks without a project action (C6
    /// „Endlosschutz“; `status` names it); 0 = never.
    #[serde(default)]
    pub released_ms: i64,
}

impl SessionMark {
    /// An open mark ([`STARTING_ORDER`]) noted less than
    /// [`STARTING_MAX_MS`] before `now_ms` (Tor 2 R32-N-02).
    pub fn is_open(&self, now_ms: i64) -> bool {
        self.order == STARTING_ORDER && now_ms.saturating_sub(self.last_ms) < STARTING_MAX_MS
    }
}

impl WorkFile {
    /// The order the state concerns (C6, R3-B-01): the running or submitted
    /// order; in `Conflicts` the [`conflict_order`](Self::conflict_order).
    pub fn order_key(&self) -> Option<i64> {
        match &self.state {
            WorkState::Active { seq, .. }
            | WorkState::Submitting { seq }
            | WorkState::Submitted { seq, .. } => Some(*seq),
            WorkState::Conflicts { .. } => self.conflict_order,
            WorkState::Idle => None,
        }
    }

    /// Whether the stop hook holds the session of `mark`: the state holds
    /// sessions and the mark belongs to the order it concerns.
    pub fn holds(&self, mark: &SessionMark) -> bool {
        self.state.holds_sessions() && mark.order > 0 && self.order_key() == Some(mark.order)
    }

    /// Binds the sessions that called `project start` to the order `seq`;
    /// an open mark older than [`STARTING_MAX_MS`] at `now_ms` goes instead,
    /// so a start from another source does not bind a call that never ran
    /// (Tor 2 R32-N-02).
    pub fn bind_starting(&mut self, seq: i64, now_ms: i64) {
        self.sessions
            .retain(|mark| mark.order != STARTING_ORDER || mark.is_open(now_ms));
        for mark in &mut self.sessions {
            if mark.order == STARTING_ORDER {
                mark.order = seq;
            }
        }
    }

    /// Binds the sessions of a submit without a running order to its order
    /// `seq` (Tor 2 R32-N-01): the open marks as [`bind_starting`] does and,
    /// in `Conflicts`, the marks of the open conflicts' key, so the
    /// conflicts this submit leaves hold them again. Call before the state
    /// changes.
    ///
    /// [`bind_starting`]: Self::bind_starting
    pub fn bind_submitting(&mut self, seq: i64, now_ms: i64) {
        let open = match self.state {
            WorkState::Conflicts { .. } => self.conflict_order,
            _ => None,
        };
        if let Some(key) = open {
            for mark in &mut self.sessions {
                if mark.order == key {
                    mark.order = seq;
                }
            }
        }
        self.bind_starting(seq, now_ms);
    }

    /// Keys the conflicts after a state change: in `Conflicts` the order
    /// `order` whose submit left them, the key of conflicts that were open
    /// already (`was_open`), else a fresh number (a background run).
    pub fn key_conflicts(&mut self, order: Option<i64>, was_open: bool) {
        if !matches!(self.state, WorkState::Conflicts { .. }) {
            return;
        }
        self.conflict_order = match (order, self.conflict_order) {
            (Some(order), _) => Some(order),
            (None, Some(key)) if was_open => Some(key),
            (None, _) => Some(self.next_seq(0)),
        };
    }

    /// The session mark of `session_id`, created when missing.
    pub fn session_mut(&mut self, session_id: &str, host: &str, now_ms: i64) -> &mut SessionMark {
        let index = match self
            .sessions
            .iter()
            .position(|mark| mark.session_id == session_id)
        {
            Some(index) => index,
            None => {
                self.sessions.push(SessionMark {
                    session_id: session_id.to_owned(),
                    host: host.to_owned(),
                    ..SessionMark::default()
                });
                self.sessions.len() - 1
            }
        };
        let mark = &mut self.sessions[index];
        mark.last_ms = now_ms;
        mark
    }
}
