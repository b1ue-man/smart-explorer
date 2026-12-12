//! Counterparts travel on the authenticated filesystem session, not the
//! presence server. The host adds its physical place and digest locally.
use crate::partner::{
    valid_request_id, PartnerAction, PartnerAnnouncement, PartnerCommand, PartnerResult,
};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FsPartnerUpdate {
    pub path: String,
    pub job_id: String,
    pub epoch: String,
    pub seq: u64,
    // Only an explicit null is a tombstone. A missing field is not a deletion.
    #[serde(deserialize_with = "record")]
    pub record: Option<PartnerAnnouncement>,
    #[serde(default)]
    pub results: Vec<PartnerResult>,
}

fn record<'de, D: Deserializer<'de>>(d: D) -> Result<Option<PartnerAnnouncement>, D::Error> {
    Option::deserialize(d)
}

/// Keep the 256 KiB admission frame unchanged. For large rule sets, only
/// the length travels there; one bounded data frame carries the same JSON
/// after stream authorization. A record is at most 2 MiB, plus results.
pub(in crate::share) const MAX_UPDATE_BYTES: usize = 4 * 1024 * 1024;
/// An outbox entry may itself be 4 MiB; leave room for its envelope.
pub(in crate::share) const PARTNER_FRAME_LIMIT: usize = 5 * 1024 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum PartnerPayload {
    Inline(Box<FsPartnerUpdate>),
    Framed { update_bytes: usize },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FsPartnerWatch {}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PartnerReply {
    #[serde(default)]
    pub held: bool,
    #[serde(default)]
    pub digest: Option<String>,
    #[serde(default)]
    pub commands: Vec<Value>,
    #[serde(default)]
    pub refused: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PartnerEvent {
    Ready,
    Alive,
    Commands {
        job_id: String,
        #[serde(default)]
        commands: Vec<Value>,
    },
    #[serde(other)]
    Unknown,
}

/// Decode each command independently. A later action or nested value with
/// a readable request ID still needs a result to leave the remote outbox.
pub fn partner_commands(
    commands: Vec<Value>,
    coordinator: &str,
) -> impl Iterator<Item = Result<PartnerCommand, PartnerResult>> {
    let message = format!("von {coordinator} nicht unterstützt (ältere Version)");
    commands.into_iter().filter_map(move |value| {
        let id = value.get("request_id")?.as_str()?;
        if !valid_request_id(id) {
            return None;
        }
        let request_id = id.to_owned();
        Some(match serde_json::from_value::<PartnerCommand>(value) {
            Ok(command) if command.action != PartnerAction::Unknown => Ok(command),
            _ => Err(PartnerResult {
                request_id,
                ok: false,
                message: message.clone(),
            }),
        })
    })
}
