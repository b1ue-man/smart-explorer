//! Authenticated daemon IPC wire types for Quick Share (`IpcRequest::QuickShare`).

use serde::{Deserialize, Serialize};

use crate::quickshare::{QsSendPayload, QsSnapshot, QsVisibility};

/// Lossless tri-state field update for optional settings in JSON IPC.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", content = "value", rename_all = "snake_case")]
pub enum QsSettingPatch<T> {
    #[default]
    Keep,
    Clear,
    Set(T),
}

impl<T> QsSettingPatch<T> {
    pub fn into_option_patch(self) -> Option<Option<T>> {
        match self {
            Self::Keep => None,
            Self::Clear => Some(None),
            Self::Set(value) => Some(Some(value)),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum QuickShareIpcRequest {
    Status,
    SetVisibility {
        visibility: QsVisibility,
    },
    RenewDiscoveryLease {
        client_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ttl_secs: Option<u64>,
    },
    ReleaseDiscoveryLease {
        client_id: String,
    },
    Send {
        target: String,
        payload: QsSendPayload,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        timeout_secs: Option<u64>,
    },
    AcceptOffer {
        offer_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        download_dir: Option<String>,
    },
    RejectOffer {
        offer_id: String,
    },
    CancelTransfer {
        transfer_id: String,
    },
    UpdateSettings {
        #[serde(default)]
        device_name: QsSettingPatch<String>,
        #[serde(default)]
        download_dir: QsSettingPatch<String>,
        #[serde(default)]
        listen_port: QsSettingPatch<u16>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ble_enabled: Option<bool>,
    },
}

impl QuickShareIpcRequest {
    /// Read-only status queries and lease release never lift the drive-restore
    /// restriction (`run_start_reason.rs`).
    pub fn promotes_daemon(&self) -> bool {
        !matches!(self, Self::Status | Self::ReleaseDiscoveryLease { .. })
    }

    /// Inspection and cancellation requests that need no MCP operation lease
    /// (`runtime_hello.rs`).
    pub fn is_observation(&self) -> bool {
        matches!(
            self,
            Self::Status | Self::ReleaseDiscoveryLease { .. } | Self::CancelTransfer { .. }
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum QuickShareIpcReply {
    Snapshot(Box<QsSnapshot>),
    SendStarted {
        transfer_id: String,
        snapshot: Box<QsSnapshot>,
    },
}
