use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::core::{hex, hex_decode, public_fingerprint, random_bytes, random_hex_token};
use super::direct_ledger::DirectRequestEntry;
use super::direct_request_tombstone::DirectRequestTombstone;
use super::exec_policy::{reset_all_for_legacy_migration, ExecGrant};
use super::fs::ShareExportConfig;
use super::legacy_direct_request::{LegacyDirectRequestEntry, LegacyDirectRequestTombstone};
use super::profile_migration::AutoHomeMigration;
use super::removed_direct_peers::RemovedDirectPeer;
use super::room_relation::RoomRelationMaterial;
use super::types::{DirectContact, DirectGrant, DirectGrantState, PeerPresence, RoomProfile};

const DIRECT_CONTACT_SECRET_PREFIX: &str = "share:direct-contact:";
const ROOM_SECRET_PREFIX: &str = "share:room:";
pub(super) const SHARE_PROFILE_VERSION: u32 = 8;
/// W9 (review 2026-10-31): a profile that carries rights records of the
/// connect flow (folders per device, open confirmations, the Direct code's
/// rights, a room's member access) is written with this version. Versions
/// up to 0.5.189 accept only 3 to 8 and refuse it, so none of them reads a
/// device without folders as one with every folder, or saves the profile
/// without those records. Profiles without them stay version 8.
pub(super) const RIGHTS_SHARE_PROFILE_VERSION: u32 = 9;
pub(super) const REMOVED_PEERS_PREVIOUS_VERSION: u32 = 7;
pub(super) const TOMBSTONE_SHARE_PROFILE_VERSION: u32 = 6;
pub(super) const PREVIOUS_SHARE_PROFILE_VERSION: u32 = 5;
pub(super) const LEGACY_SHARE_PROFILE_VERSION: u32 = 4;
pub(super) const OLDEST_SHARE_PROFILE_VERSION: u32 = 3;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum ProfileRevision {
    #[default]
    Untracked,
    Missing,
    Digest([u8; 32]),
}

impl ProfileRevision {
    pub fn from_contents(contents: &str) -> Self {
        Self::Digest(Sha256::digest(contents.as_bytes()).into())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ShareProfiles {
    #[serde(skip)]
    pub storage_revision: ProfileRevision,
    #[serde(default)]
    pub schema_version: u32,
    #[serde(default = "default_true")]
    pub auto_connect: bool,
    #[serde(default)]
    pub default_direct_exports: ShareExportConfig,
    /// Durable explanation of the one-time implicit Home restriction.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub auto_home_migrations: Vec<AutoHomeMigration>,
    #[serde(default)]
    pub direct_contacts: Vec<DirectContact>,
    #[serde(default)]
    pub direct_grants: Vec<DirectGrant>,
    #[serde(default)]
    pub direct_requests: Vec<DirectRequestEntry>,
    #[serde(default)]
    pub direct_request_tombstones: Vec<DirectRequestTombstone>,
    #[serde(default)]
    pub legacy_direct_requests: Vec<LegacyDirectRequestEntry>,
    #[serde(default)]
    pub legacy_direct_request_tombstones: Vec<LegacyDirectRequestTombstone>,
    /// Devices the user removed; blocks automatic re-installation until the
    /// user pairs them again deliberately.
    #[serde(default)]
    pub removed_direct_peers: Vec<RemovedDirectPeer>,
    /// Event cursor survives readmission and is independent of wall time.
    #[serde(default)]
    pub removal_revision: u64,
    #[serde(default)]
    pub rooms: Vec<RoomProfile>,
    /// F1 „Rechte offen“ (plan 2026-10-31): connections that exist without
    /// rights until the user confirms or cancels. Absent in older profiles.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pending_rights: Vec<crate::share::connection_rights::PendingRights>,
    /// F5/F6: the rights chosen in advance for devices that connect with
    /// this device's Direct code (also the automatic acceptance). `None`:
    /// such devices connect without rights and wait for confirmation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code_rights: Option<crate::share::connection_rights::ConnectionRights>,
    /// Changes of commands, terminal or screen of Direct grants that a
    /// profile transaction chose but only the Exec-grant journal may store
    /// (`exec_follow_up.rs`). Absent in older profiles; an older version
    /// drops them, which leaves the grants without those rights.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exec_follow_ups: Vec<crate::share::exec_follow_up::ExecFollowUp>,
}

impl Default for ShareProfiles {
    fn default() -> Self {
        Self {
            storage_revision: ProfileRevision::Untracked,
            schema_version: SHARE_PROFILE_VERSION,
            auto_connect: true,
            default_direct_exports: ShareExportConfig::default(),
            auto_home_migrations: Vec::new(),
            direct_contacts: Vec::new(),
            direct_grants: Vec::new(),
            direct_requests: Vec::new(),
            direct_request_tombstones: Vec::new(),
            legacy_direct_requests: Vec::new(),
            legacy_direct_request_tombstones: Vec::new(),
            removed_direct_peers: Vec::new(),
            removal_revision: 0,
            rooms: Vec::new(),
            pending_rights: Vec::new(),
            code_rights: None,
            exec_follow_ups: Vec::new(),
        }
    }
}

fn default_true() -> bool {
    true
}

impl ShareProfiles {
    /// The version this profile is written with (W9): 9 when it carries a
    /// rights record older versions would misread or drop, else 8.
    pub fn stored_schema_version(&self) -> u32 {
        let rooms_use_rights = self.rooms.iter().any(|room| {
            !room.policy.member_access.is_empty()
                || !room.policy.member_follow_ups.is_empty()
                || !room.exports.device_folders.is_empty()
        });
        if !self.pending_rights.is_empty()
            || self.code_rights.is_some()
            || !self.exec_follow_ups.is_empty()
            || !self.default_direct_exports.device_folders.is_empty()
            || rooms_use_rights
        {
            RIGHTS_SHARE_PROFILE_VERSION
        } else {
            SHARE_PROFILE_VERSION
        }
    }

    pub fn direct_contact_id_from_code(&self, code: &str) -> Result<Option<String>, String> {
        let parsed = DirectCode::parse(code)?;
        Ok(self
            .direct_contacts
            .iter()
            .find(|c| c.lookup_id == parsed.lookup_id)
            .map(|c| c.id.clone()))
    }

    pub fn grant_for(&self, device_id: &str) -> Option<&DirectGrant> {
        self.direct_grants.iter().find(|g| g.device_id == device_id)
    }

    pub fn set_direct_grant(
        &mut self,
        presence: &PeerPresence,
        state: DirectGrantState,
    ) -> Result<(), String> {
        let now = super::core::now_secs();
        let withdrawn = state == DirectGrantState::Ignored;
        if let Some(g) = self
            .direct_grants
            .iter_mut()
            .find(|g| g.device_id == presence.device_id)
        {
            let identity_changed = g.public_key != presence.public_key
                || g.fingerprint != presence.fingerprint
                || g.node_id != presence.node_id;
            if identity_changed {
                return Err(format!(
                    "direct grant identity conflicts with the saved key for device {}",
                    presence.device_id
                ));
            } else if state != DirectGrantState::Accepted {
                g.exec.disable_without_decision(now);
            }
            // W6: accepting an ignored grant again is a new connection.
            let readmitted =
                state == DirectGrantState::Accepted && g.state == DirectGrantState::Ignored;
            g.device_name = presence.device_name.clone();
            g.public_key = presence.public_key.clone();
            g.fingerprint = presence.fingerprint.clone();
            g.node_id = presence.node_id.clone();
            g.state = state;
            g.updated_at = now;
            if readmitted {
                self.settle_new_direct_grant(
                    &presence.device_id,
                    super::connection_rights::RightsOrigin::Readmitted,
                    None,
                    now,
                );
            }
        } else {
            self.direct_grants.push(DirectGrant {
                device_id: presence.device_id.clone(),
                device_name: presence.device_name.clone(),
                public_key: presence.public_key.clone(),
                fingerprint: presence.fingerprint.clone(),
                node_id: presence.node_id.clone(),
                state,
                updated_at: now,
                exec: ExecGrant::default(),
                write: super::direct_relation::NEW_DIRECT_GRANT_WRITE,
            });
            // F1: a new grant has no right until confirmed.
            self.settle_new_direct_grant(
                &presence.device_id,
                super::connection_rights::RightsOrigin::Request,
                None,
                now,
            );
        }
        if withdrawn {
            self.withdraw_direct_key(
                &super::direct_protocol::DirectPeerIdentity {
                    device_id: presence.device_id.clone(),
                    device_name: presence.device_name.clone(),
                    public_key: presence.public_key.clone(),
                    fingerprint: presence.fingerprint.clone(),
                    node_id: presence.node_id.clone(),
                },
                now,
            );
        }
        Ok(())
    }

    pub(super) fn reset_exec_for_legacy_migration(&mut self) {
        reset_all_for_legacy_migration(self);
    }

    pub fn new_room_code() -> Result<String, String> {
        let room_id = random_hex_token::<12>()
            .map_err(|error| format!("Sichere Raum-ID erzeugen: {error}"))?;
        let secret = random_bytes::<32>()
            .map_err(|error| format!("Sicheres Raum-Secret erzeugen: {error}"))?;
        Ok(format!("SE-R3-{room_id}-{}", hex(&secret)))
    }
}

pub(super) fn direct_contact_secret_account(id: &str) -> String {
    format!("{DIRECT_CONTACT_SECRET_PREFIX}{id}")
}

pub(super) fn room_secret_account(id: &str) -> String {
    format!("{ROOM_SECRET_PREFIX}{id}")
}

pub(super) struct DirectCode {
    pub(super) lookup_id: String,
    pub(super) secret: Vec<u8>,
    pub(super) fingerprint: String,
    pub(super) node_id: String,
}

impl std::fmt::Debug for DirectCode {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DirectCode")
            .field("lookup_id", &self.lookup_id)
            .field("secret", &"[REDACTED]")
            .field("fingerprint", &self.fingerprint)
            .field("node_id", &self.node_id)
            .finish()
    }
}

impl Drop for DirectCode {
    fn drop(&mut self) {
        self.secret.fill(0);
    }
}

impl DirectCode {
    pub(super) fn parse(code: &str) -> Result<Self, String> {
        let rest = code
            .trim()
            .strip_prefix("SE-D3-")
            .ok_or_else(|| "Ungueltiger Direkt-Code".to_string())?;
        let parts: Vec<&str> = rest.rsplitn(4, '-').collect();
        if parts.len() != 4 || parts[3].trim().is_empty() {
            return Err("Ungueltiger Direkt-Code".into());
        }
        let node_id = parts[0].trim().to_string();
        let fingerprint = parts[1].to_ascii_lowercase();
        if fingerprint.len() < 16 || !fingerprint.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err("Direkt-Code enthaelt keinen gueltigen Fingerprint".into());
        }
        if node_id.is_empty() {
            return Err("Direkt-Code enthaelt keine Iroh NodeId".into());
        }
        let mut secret = hex_decode(parts[2])?;
        if secret.len() != 32 {
            secret.fill(0);
            return Err("Direkt-Code enthaelt kein gueltiges Secret".into());
        }
        Ok(Self {
            lookup_id: parts[3].to_string(),
            secret,
            fingerprint,
            node_id,
        })
    }
}

pub(super) struct RoomCode {
    pub(super) room_id: String,
    pub(super) secret: Vec<u8>,
}

impl std::fmt::Debug for RoomCode {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RoomCode")
            .field("room_id", &self.room_id)
            .field("secret", &"[REDACTED]")
            .finish()
    }
}

impl Drop for RoomCode {
    fn drop(&mut self) {
        self.secret.fill(0);
    }
}

impl RoomCode {
    pub(super) fn parse(code: &str) -> Result<Self, String> {
        let rest = code
            .trim()
            .strip_prefix("SE-R3-")
            .ok_or_else(|| "Ungueltiger Raum-Code".to_string())?;
        let parts: Vec<&str> = rest.rsplitn(2, '-').collect();
        if parts.len() != 2 || parts[1].trim().is_empty() {
            return Err("Ungueltiger Raum-Code".into());
        }
        let mut secret = hex_decode(parts[0])?;
        if secret.len() != 32 {
            secret.fill(0);
            return Err("Raum-Code enthaelt kein gueltiges Secret".into());
        }
        Ok(Self {
            room_id: parts[1].to_string(),
            secret,
        })
    }

    pub(super) fn into_relation_material(mut self) -> Result<RoomRelationMaterial, String> {
        let room_id = std::mem::take(&mut self.room_id);
        let secret = std::mem::take(&mut self.secret);
        RoomRelationMaterial::new(room_id, secret).map_err(|error| error.to_string())
    }
}

pub fn fingerprint_matches(public_key_b64: &str, expected: &str) -> bool {
    public_fingerprint(public_key_b64.as_bytes()) == expected.to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::{DirectCode, RoomCode, ShareProfiles};
    use crate::share::types::{DirectGrantState, PeerPresence};
    use crate::share::ExecGrant;

    #[test]
    fn direct_code_parses_lookup_ids_with_dashes() {
        let secret = "00".repeat(32);
        let fp = "11".repeat(16);
        let parsed = DirectCode::parse(&format!("SE-D3-look-up-{secret}-{fp}-node123")).unwrap();
        assert_eq!(parsed.lookup_id, "look-up");
        assert_eq!(parsed.secret.len(), 32);
        assert_eq!(parsed.fingerprint, fp);
        assert_eq!(parsed.node_id, "node123");
    }

    #[test]
    fn room_code_parses_room_ids_with_dashes() {
        let secret = "22".repeat(32);
        let parsed = RoomCode::parse(&format!("SE-R3-room-id-{secret}")).unwrap();
        assert_eq!(parsed.room_id, "room-id");
        assert_eq!(parsed.secret.len(), 32);
    }

    #[test]
    fn legacy_codes_are_rejected() {
        let secret = "00".repeat(32);
        let fp = "11".repeat(16);
        assert!(DirectCode::parse(&format!("SE-D1-look-up-{secret}-{fp}")).is_err());
        assert!(RoomCode::parse(&format!("SE-R1-room-id-{secret}")).is_err());
    }

    #[test]
    fn direct_grant_upsert_persists_state_by_device() {
        let mut profiles = ShareProfiles::default();
        let presence = PeerPresence {
            kind: "direct".into(),
            relation_id: "lookup".into(),
            device_id: "dev-a".into(),
            device_name: "Device A".into(),
            public_key: "pk".into(),
            fingerprint: "fp".into(),
            node_id: "node".into(),
            relay_url: "http://relay".into(),
            candidates: Vec::new(),
            expires_at: 1,
            nonce: "n".into(),
            proof: "proof".into(),
        };
        profiles
            .set_direct_grant(&presence, DirectGrantState::Accepted)
            .unwrap();
        assert_eq!(profiles.direct_grants.len(), 1);
        assert_eq!(
            profiles.grant_for("dev-a").unwrap().state,
            DirectGrantState::Accepted
        );
        profiles.direct_grants[0].exec = ExecGrant {
            enabled: true,
            policy_revision: 7,
            ..ExecGrant::default()
        };
        profiles
            .set_direct_grant(&presence, DirectGrantState::Accepted)
            .unwrap();
        assert!(profiles.direct_grants[0].exec.enabled);
        assert_eq!(profiles.direct_grants[0].exec.policy_revision, 7);

        let mut changed_identity = presence.clone();
        changed_identity.node_id = "changed-node".into();
        assert!(profiles
            .set_direct_grant(&changed_identity, DirectGrantState::Accepted)
            .unwrap_err()
            .contains("conflicts"));
        assert!(profiles.direct_grants[0].exec.enabled);
        assert_eq!(profiles.direct_grants[0].exec.policy_revision, 7);
        assert_eq!(profiles.direct_grants[0].node_id, "node");

        profiles.direct_grants[0].exec.enabled = true;
        profiles
            .set_direct_grant(&presence, DirectGrantState::Ignored)
            .unwrap();
        assert_eq!(profiles.direct_grants.len(), 1);
        assert_eq!(
            profiles.grant_for("dev-a").unwrap().state,
            DirectGrantState::Ignored
        );
        assert!(!profiles.direct_grants[0].exec.enabled);
        assert_eq!(profiles.direct_grants[0].exec.policy_revision, 8);
    }
}
