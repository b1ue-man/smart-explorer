//! The work state of a project on one device (plan C4 „Arbeitszustände“,
//! C5, C6) and the rest of `<AD>/projects/<id>.work.json`: participating
//! sessions, issued and processed sequence numbers, the freeze states of the
//! hub's pairs, the last valid states of the members, open requests and the
//! last results. Pure data.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use super::files::{HubAnswer, HubReplyFile, Request, RequestResult};

/// One conflict a submit or a sync run returned (C5).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConflictRecord {
    /// Work folder, relative to the project folder (`.` = whole folder).
    pub folder: String,
    /// Path relative to the work folder.
    pub path: String,
    /// The other device of the pair.
    pub device_id: String,
    pub device_label: String,
    /// Signature of this side's version as the sync recorded it.
    #[serde(default)]
    pub own_signature: String,
    /// Signature of the other side's version.
    #[serde(default)]
    pub other_signature: String,
    /// Kind of conflict as the sync reported it.
    pub detail: String,
    /// A `resolve both` that stopped after its first write (C5): the
    /// stored choice to finish with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interrupted: Option<String>,
}

impl ConflictRecord {
    /// Path relative to the project folder.
    pub fn project_path(&self) -> String {
        if self.folder.is_empty() || self.folder == "." {
            self.path.clone()
        } else {
            format!("{}/{}", self.folder, self.path)
        }
    }
}

/// Work state of a project on this device (C4 „Arbeitszustände“).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "phase", rename_all = "snake_case")]
pub enum WorkState {
    /// No work order; the work folders sync continuously.
    #[default]
    Idle,
    /// A work order runs; the work folders of this device are frozen.
    Active {
        seq: i64,
        goal: String,
        reason: String,
        since_ms: i64,
    },
    /// Hub only: the submit runs; writes into work folders wait for it.
    Submitting { seq: i64 },
    /// Member only: the submit is requested; the hub's tick answers.
    Submitted { seq: i64, request_id: String },
    /// Open conflicts of the last submit or a background run.
    Conflicts {
        conflicts: Vec<ConflictRecord>,
        /// A resolve of this member waits for the end of the hub's order.
        #[serde(default)]
        waiting_for_hub: bool,
    },
}

impl WorkState {
    /// A work order runs: other devices do not write into the work folders.
    pub fn is_frozen(&self) -> bool {
        matches!(
            self,
            WorkState::Active { .. } | WorkState::Submitting { .. }
        )
    }

    pub fn is_active(&self) -> bool {
        matches!(self, WorkState::Active { .. })
    }

    pub fn name(&self) -> &'static str {
        match self {
            WorkState::Idle => "idle",
            WorkState::Active { .. } => "active",
            WorkState::Submitting { .. } => "submitting",
            WorkState::Submitted { .. } => "submitted",
            WorkState::Conflicts { .. } => "conflicts",
        }
    }

    /// The sequence number of the running order.
    pub fn order_seq(&self) -> Option<i64> {
        match self {
            WorkState::Active { seq, .. } | WorkState::Submitting { seq } => Some(*seq),
            _ => None,
        }
    }

    pub fn goal(&self) -> Option<&str> {
        match self {
            WorkState::Active { goal, .. } => Some(goal),
            _ => None,
        }
    }

    /// Whether the stop hook keeps participating sessions working (C6).
    pub fn holds_sessions(&self) -> bool {
        match self {
            WorkState::Active { .. } | WorkState::Submitting { .. } => true,
            WorkState::Conflicts {
                waiting_for_hub, ..
            } => !waiting_for_hub,
            WorkState::Idle | WorkState::Submitted { .. } => false,
        }
    }
}

/// Freeze state of one of the hub's pairs (C4 „Bestätigung auf dem
/// Hauptgerät“).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum FreezeState {
    Confirmed,
    Pending { cause: String },
}

/// One pair of the hub (one managed setup) under the current order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairFreeze {
    /// Managed setup ID (`prj-…`).
    pub job_id: String,
    /// Pair lock ID the freeze mark sits under.
    pub lock_id: String,
    /// The member of the pair.
    pub device_id: String,
    /// Work folder of the pair.
    pub folder: String,
    #[serde(flatten)]
    pub state: FreezeState,
    /// Order sequence number this state belongs to.
    pub seq: i64,
    /// The ID before a relocation; its mark `hub` goes once the pair is
    /// confirmed under the new ID (C4 „Kennung der Marke“).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_lock_id: Option<String>,
}

/// [`SessionMark::order`] of a session that called `project start` before
/// an order runs; the start binds it to the order (Tor 2 R3-B-01).
pub const STARTING_ORDER: i64 = -1;

/// A session of an agent host that works on the order (C6).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionMark {
    pub session_id: String,
    /// The order the session takes part in ([`WorkFile::order_key`] when it
    /// was noted; [`STARTING_ORDER`] until its start binds it; 0 = none). A
    /// mark of an earlier order holds the session no more (R3-B-01).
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

/// What the hub last validly read of a member's state (C4, C5).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemberSeen {
    pub device_id: String,
    /// Sequence number of the last valid state file.
    pub seq: i64,
    pub frozen: bool,
    /// Order sequence number of the member's running order.
    #[serde(default)]
    pub order_seq: i64,
    #[serde(default)]
    pub goal: String,
    /// A valid state file was read at least once.
    pub ever_valid: bool,
    /// The member left (`left: true`).
    #[serde(default)]
    pub left: bool,
    /// ID of the last request of this member the hub executed.
    #[serde(default)]
    pub last_request_id: String,
}

/// The rest of `<AD>/projects/<id>.work.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkFile {
    #[serde(default)]
    pub state: WorkState,
    #[serde(default)]
    pub sessions: Vec<SessionMark>,
    /// Highest sequence number this device issued (C1 „Folgenummern“).
    #[serde(default)]
    pub last_seq: i64,
    /// Last processed sequence number per `<sender>/<kind>` (C1).
    #[serde(default)]
    pub processed: BTreeMap<String, i64>,
    /// The order sequence number for which the share host is quiet (C4
    /// „Nebenläufigkeit im Share-Host“).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host_quiet_seq: Option<i64>,
    /// Hub: freeze state of every pair under the current order.
    #[serde(default)]
    pub pairs: Vec<PairFreeze>,
    /// Hub: last valid state per member.
    #[serde(default)]
    pub members: Vec<MemberSeen>,
    /// Member: own requests not yet acknowledged by the hub.
    #[serde(default)]
    pub requests: Vec<Request>,
    /// Member: the hub's last answer to this device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hub_answer: Option<HubAnswer>,
    /// Last results (newest last, at most [`MAX_RESULTS`]).
    #[serde(default)]
    pub results: Vec<RequestResult>,
    /// Project files that were refused, newest last (C1: „ungültige
    /// Projektdatei <Ort>: <Grund>“).
    #[serde(default)]
    pub refused: Vec<String>,
    /// Managed setup ID → current pair lock ID (C4 „Kennung der Marke“,
    /// kept by the tick).
    #[serde(default)]
    pub lock_ids: BTreeMap<String, String>,
    /// Hub: what it last told each member (C5 „Antwortdatei des
    /// Hauptgeräts“); the signed `state/hub/<X>.json` is written from it.
    #[serde(default)]
    pub replies: BTreeMap<String, HubReplyFile>,
    /// The key of the open conflicts in `Conflicts`: the order whose submit
    /// left them, else a number of its own for a background run (R3-B-01).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conflict_order: Option<i64>,
    /// The open conflicts this device last learned of (hub: every pair,
    /// its own view; member: the hub's reply), also while an order runs
    /// (C4: „die Konflikte bleiben in `status`“).
    #[serde(default)]
    pub conflicts: Vec<ConflictRecord>,
    /// Member: sequence number of the hub's last heartbeat file and since
    /// when (own clock) this device sees it unchanged (C9, B5-04).
    #[serde(default)]
    pub hub_beat_seq: i64,
    #[serde(default)]
    pub hub_beat_since_ms: i64,
}

/// Most results and refusals kept.
pub const MAX_RESULTS: usize = 20;

impl WorkFile {
    /// The next sequence number this device issues: `max(now, last + 1)`
    /// (C1); remembered at once.
    pub fn next_seq(&mut self, now_ms: i64) -> i64 {
        let seq = now_ms.max(self.last_seq.saturating_add(1));
        self.last_seq = seq;
        seq
    }

    /// Compares `seq` from `sender` of `kind` with the last processed one:
    /// greater = new, equal = unchanged, smaller = refused (C1, B5-08).
    pub fn seq_order(&self, sender: &str, kind: &str, seq: i64) -> std::cmp::Ordering {
        let last = self.processed.get(&processed_key(sender, kind)).copied();
        match last {
            None => std::cmp::Ordering::Greater,
            Some(last) => seq.cmp(&last),
        }
    }

    pub fn mark_processed(&mut self, sender: &str, kind: &str, seq: i64) {
        self.processed.insert(processed_key(sender, kind), seq);
    }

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

    /// Binds the sessions that called `project start` to the order `seq`.
    pub fn bind_starting(&mut self, seq: i64) {
        for mark in &mut self.sessions {
            if mark.order == STARTING_ORDER {
                mark.order = seq;
            }
        }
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

    pub fn member_seen_mut(&mut self, device_id: &str) -> &mut MemberSeen {
        let index = match self
            .members
            .iter()
            .position(|seen| seen.device_id == device_id)
        {
            Some(index) => index,
            None => {
                self.members.push(MemberSeen {
                    device_id: device_id.to_owned(),
                    ..MemberSeen::default()
                });
                self.members.len() - 1
            }
        };
        &mut self.members[index]
    }

    pub fn push_result(&mut self, result: RequestResult) {
        self.results.push(result);
        trim_front(&mut self.results, MAX_RESULTS);
    }

    pub fn push_refused(&mut self, text: String) {
        if self.refused.last() == Some(&text) {
            return;
        }
        self.refused.push(text);
        trim_front(&mut self.refused, MAX_RESULTS);
    }

    /// Hub: whether every pair of the current order is confirmed.
    pub fn all_confirmed(&self, seq: i64) -> bool {
        self.pairs
            .iter()
            .all(|pair| pair.seq == seq && pair.state == FreezeState::Confirmed)
    }
}

/// The requests the hub has not executed yet: those after `last_done` in
/// the member's list, or all when `last_done` is not in it (C5 „Anfragen in
/// der Zustandsdatei von X“: the member removes acknowledged requests, the
/// rest keeps its order).
pub fn open_requests<'a>(requests: &'a [Request], last_done: &str) -> &'a [Request] {
    match requests.iter().position(|request| request.id == last_done) {
        Some(index) if !last_done.is_empty() => &requests[index + 1..],
        _ => requests,
    }
}

/// Member: removes the requests up to and including `last_done`, the last
/// one the hub executed; returns whether any went.
pub fn acknowledge(requests: &mut Vec<Request>, last_done: &str) -> bool {
    if last_done.is_empty() {
        return false;
    }
    match requests.iter().position(|request| request.id == last_done) {
        Some(index) => {
            requests.drain(..=index);
            true
        }
        None => false,
    }
}

fn processed_key(sender: &str, kind: &str) -> String {
    format!("{sender}/{kind}")
}

fn trim_front<T>(items: &mut Vec<T>, max: usize) {
    if items.len() > max {
        let drop = items.len() - max;
        items.drain(..drop);
    }
}

/// Which version `resolve` keeps (C5 „Lösen“).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Keep {
    This,
    Other,
    Both,
}

impl Keep {
    pub fn parse(text: &str) -> Result<Self, String> {
        match text.trim().to_ascii_lowercase().as_str() {
            "this" => Ok(Keep::This),
            "other" => Ok(Keep::Other),
            "both" => Ok(Keep::Both),
            other => Err(format!(
                "`keep` ist `this`, `other` oder `both`, nicht `{other}`."
            )),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Keep::This => "this",
            Keep::Other => "other",
            Keep::Both => "both",
        }
    }
}
