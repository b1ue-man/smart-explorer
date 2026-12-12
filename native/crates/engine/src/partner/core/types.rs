//! Records of two-sided sync setups (plan
//! `docs/plaene/2026-12-12-zweiseitige-syncs`, C3/C4/D1): the counterpart a
//! device holds for a setup another device coordinates, the commands it
//! sends back and their results. Wire and disk share these forms; every
//! field added later carries `serde(default)`.
use serde::{Deserialize, Serialize};

/// The device that coordinates a setup (C1): its ID from the Share
/// principal, its name as the coordinator announced it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceRef {
    pub device_id: String,
    #[serde(default)]
    pub label: String,
}

/// How the coordinator reaches this device.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Relation {
    Direct,
    Room { room_id: String },
}

/// A side of a setup in the coordinator's view (`source` = A, `target` = B).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    A,
    B,
}

impl Side {
    pub fn other(self) -> Side {
        match self {
            Side::A => Side::B,
            Side::B => Side::A,
        }
    }
}

/// What the counterpart device may do on the other side through the
/// coordinator's exports (C5 `rights(G, O)`), ordered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rights {
    #[default]
    None,
    Read,
    Write,
}

impl Rights {
    pub fn as_str(self) -> &'static str {
        match self {
            Rights::None => "none",
            Rights::Read => "read",
            Rights::Write => "write",
        }
    }
}

/// The side of the setup that is not this device's (C3).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OtherSide {
    /// Display without credentials or physical paths (C3).
    pub display: String,
    /// The device of that side when it is the coordinator or a third
    /// Share device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_id: Option<String>,
    /// Digest of that place as its owner computed it (C6).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub digest: Option<String>,
}

/// State of the setup at the coordinator (C3). No free text of the
/// coordinator: its notes and error texts name local paths (Tor 1 R2
/// B-07); the counterpart forms its own texts from these values.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PartnerStatus {
    pub enabled: bool,
    #[serde(default)]
    pub last_run: i64,
    #[serde(default)]
    pub running: bool,
    /// The safety stop that waits for a confirmation: the `BlockKind` JSON
    /// in the coordinator's view (B1-32; `block_for_display` for the view).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked: Option<serde_json::Value>,
    /// Unix seconds of the last finished run (0 = none).
    #[serde(default)]
    pub last_when: i64,
    #[serde(default)]
    pub last_errors: u64,
    #[serde(default)]
    pub last_conflicts: u64,
    #[serde(default)]
    pub last_deleted: u64,
    /// `FailureKind` name of the latest failed attempt (`unreachable`, …).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_failure: Option<String>,
    /// Files the last run brought to this device's side.
    #[serde(default)]
    pub last_to_own: u64,
    /// Files the last run brought to the other side.
    #[serde(default)]
    pub last_to_other: u64,
}

/// What a coordinator announces for one setup and one Share side (C4
/// `PartnerUpdate.record`). It carries no physical path and no digest of
/// this device's side: the host adds those from its own resolution.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PartnerAnnouncement {
    pub coordinator_label: String,
    pub relation: Relation,
    pub own_side: Side,
    /// The Share place of the receiving device's side (`/<export>/<path>`).
    pub own_place: String,
    pub other: OtherSide,
    /// `serialize_kv` text in the coordinator's view, sides replaced by
    /// their display, commands emptied (C3).
    pub settings: String,
    #[serde(default)]
    pub has_commands: bool,
    pub status: PartnerStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    #[serde(default)]
    pub rights: Rights,
}

/// The counterpart of one setup on one device (C3), as stored there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PartnerRecord {
    pub coordinator: DeviceRef,
    pub job_id: String,
    pub epoch: String,
    pub seq: u64,
    pub received_ms: i64,
    /// Physical place of this device's side, from its own resolution;
    /// never sent anywhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own_physical: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own_digest: Option<String>,
    pub announced: PartnerAnnouncement,
}

/// Cause of a run a counterpart asks for (C2, C7).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunCauseWire {
    #[default]
    Manual,
    Startup,
    Connect,
}

impl RunCauseWire {
    pub fn as_str(self) -> &'static str {
        match self {
            RunCauseWire::Manual => "manual",
            RunCauseWire::Startup => "startup",
            RunCauseWire::Connect => "connect",
        }
    }
}

/// One changed key of an edit (B-10): `serialize_kv` key in the
/// coordinator's view, the value the edit was based on and the new value.
/// List keys (`ignore`) carry their lines joined with `\n`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyChange {
    pub key: String,
    pub from: String,
    pub to: String,
}

/// A command of a counterpart (C4/C5). `Unknown` answers a command of a
/// newer version (UA-06).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PartnerAction {
    Run {
        #[serde(default)]
        cause: RunCauseWire,
    },
    SetEnabled {
        enabled: bool,
    },
    Edit {
        base_seq: u64,
        changes: Vec<KeyChange>,
    },
    Delete,
    Cancel,
    /// `block` is the `BlockKind` JSON in the coordinator's view (UA-13);
    /// the field cannot be named `kind`, the tag of this enum.
    ConfirmBlock {
        block: serde_json::Value,
    },
    #[serde(other)]
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PartnerCommand {
    /// The announced epoch and sequence this command was issued against.
    /// Field edits still compare individual values within this endpoint pair.
    #[serde(default)]
    pub basis: (String, u64),
    pub request_id: String,
    pub action: PartnerAction,
    #[serde(default)]
    pub issued_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartnerResult {
    pub request_id: String,
    pub ok: bool,
    #[serde(default)]
    pub message: String,
}
