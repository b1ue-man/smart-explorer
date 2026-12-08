//! What the devices of a project tell each other through files below
//! `.se-project/` (plan C1, C4, C5): the payloads of the signed project
//! files. Every file has one kind ([`FileKind`]); the kind is part of the
//! signed bytes, so a file of one kind fails at the place of another.
use serde::{Deserialize, Serialize};

use super::work::{ConflictRecord, Keep};

/// The kinds of signed project files (C1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FileKind {
    /// `project.json`, from the hub, for every reader.
    Project,
    /// `member.json`, from a member, for the hub.
    Member,
    /// `state/<member>.json`, from a member, for the hub.
    MemberState,
    /// `state/hub/<member>.json`, from the hub, for that member.
    HubReply,
    /// `state/hub/heartbeat.json`, from the hub, for every reader.
    Heartbeat,
}

impl FileKind {
    pub fn name(self) -> &'static str {
        match self {
            FileKind::Project => "project",
            FileKind::Member => "member",
            FileKind::MemberState => "member-state",
            FileKind::HubReply => "hub-reply",
            FileKind::Heartbeat => "heartbeat",
        }
    }

    /// Whether every device reads the file (recipient `*`).
    pub fn for_everyone(self) -> bool {
        matches!(self, FileKind::Project | FileKind::Heartbeat)
    }
}

/// Recipient of a file every device reads.
pub const EVERYONE: &str = "*";

/// `member.json`: the member names itself (C1 „Beitritt“).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemberFile {
    pub label: String,
    /// se version of the member when it joined.
    #[serde(default)]
    pub se_version: String,
}

/// What a request asks the hub to do (C5).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RequestKind {
    /// Sync this member's pairs (after its order).
    Submit,
    /// Resolve one conflict of this member's pairs.
    Resolve { path: String, keep: Keep },
}

/// One open request of a member; it stays in the member's state file until
/// the hub's reply acknowledges its `id` (C5 „Anfragen in der
/// Zustandsdatei von X“).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Request {
    pub id: String,
    #[serde(flatten)]
    pub kind: RequestKind,
}

/// `state/<member>.json`: the member's state for the hub (C4, C5).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemberStateFile {
    /// A work order runs on the member: the hub leaves its pairs alone.
    pub frozen: bool,
    /// Sequence number of the running order (0 without one).
    #[serde(default)]
    pub order_seq: i64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub goal: String,
    #[serde(default)]
    pub requests: Vec<Request>,
    /// The member left the project (`leave`).
    #[serde(default)]
    pub left: bool,
}

/// The hub's answer to a member's order (C4 „Bestätigung“; for the member
/// only information).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubAnswer {
    /// Order sequence number of the member the answer belongs to.
    pub order_seq: i64,
    /// `true`: the hub holds the member's pairs; `false`: pending.
    pub confirmed: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub cause: String,
}

/// Result of one request, or of the hub's own submit (C5).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestResult {
    /// ID of the request it answers (empty for the hub's own submit).
    #[serde(default)]
    pub request_id: String,
    /// `submit` or `resolve`.
    pub kind: String,
    pub ok: bool,
    /// Text for the agent and the user.
    pub text: String,
    #[serde(default)]
    pub at_ms: i64,
    /// The request waits for the end of the hub's own order and stays open
    /// (C5 „Sonderfälle“); a later result answers it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub waiting: bool,
}

/// `state/hub/<member>.json`: everything the hub tells one member (C5
/// „Antwortdatei des Hauptgeräts“).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubReplyFile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<HubAnswer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<RequestResult>,
    /// Open conflicts of the member's pairs.
    #[serde(default)]
    pub conflicts: Vec<ConflictRecord>,
    /// ID of the last request of this member the hub executed.
    #[serde(default)]
    pub last_request_id: String,
}

/// `state/hub/heartbeat.json`: the hub's sign of life (C9).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeartbeatFile {
    /// The hub's background service is paused.
    #[serde(default)]
    pub paused: bool,
    /// Goal of the hub's own running order, if any.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub hub_goal: String,
}
