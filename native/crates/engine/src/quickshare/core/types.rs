//! Pure domain types and protocol limits for Quick Share.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::net::SocketAddr;
use std::time::{SystemTime, UNIX_EPOCH};

/// Nearby Sharing mDNS service type: first 6 bytes of SHA-256("NearbySharing") in hex.
pub const MDNS_SERVICE_TYPE: &str = "_FC9F5ED42C8A._tcp.local.";
/// First 3 bytes of SHA-256("NearbySharing") encoded in WifiLanServiceInfo.
pub const SERVICE_ID_HASH: [u8; 3] = [0xFC, 0x9F, 0x5E];

/// Hard upper bound for a single length-prefixed TCP frame (5 MiB).
pub const MAX_FRAME_LEN: usize = 5 * 1024 * 1024;
/// Hard upper bound for any Nearby Connections `BYTES` payload (1 MiB).
pub const MAX_BYTES_PAYLOAD_LEN: usize = 1_048_576;
/// Upper bound for inline text preview carried over daemon IPC snapshots (4 KiB).
pub const MAX_INLINE_TEXT_PREVIEW: usize = 4096;
/// Maximum number of files permitted in a single Quick Share transfer.
pub const MAX_FILES_PER_TRANSFER: usize = 1000;
/// Maximum concurrent inbound TCP connections accepted simultaneously.
pub const MAX_CONCURRENT_INCOMING: usize = 8;
/// Maximum simultaneous unconfirmed incoming offers awaiting user consent.
pub const MAX_PENDING_OFFERS: usize = 8;
/// Maximum simultaneously open incomplete `BYTES` reassembly buffers per connection.
pub const MAX_INCOMPLETE_BYTES_BUFFERS: usize = 8;
/// Ring buffer limit for transfer history exposed in IPC snapshots.
pub const MAX_HISTORY_ENTRIES: usize = 50;
/// File streaming chunk size matching Nearby Connections LAN throughput.
pub const FILE_CHUNK_SIZE: usize = 512 * 1024;

/// Default TTL of a client discovery lease (seconds).
pub const DISCOVERY_LEASE_TTL_SECS: u64 = 25;
/// Timeout waiting for user Accept/Reject on an incoming offer (seconds).
pub const OFFER_TIMEOUT_SECS: u64 = 60;
/// Timeout for initial connection + UKEY2 + PairedKey handshake (seconds).
pub const HANDSHAKE_TIMEOUT_SECS: u64 = 15;
/// Idle timeout while streaming payload chunks (seconds).
pub const TRANSFER_IDLE_TIMEOUT_SECS: u64 = 30;
/// Minimum non-privileged configurable TCP listen port.
pub const MIN_CONFIGURED_PORT: u16 = 1024;

pub fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Truncates `text` cleanly at a UTF-8 character boundary to at most `max_bytes`.
/// Returns `(prefix, was_truncated)`.
pub fn truncate_utf8_bytes(text: &str, max_bytes: usize) -> (&str, bool) {
    if text.len() <= max_bytes {
        return (text, false);
    }
    let mut end = max_bytes;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    (&text[..end], true)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum QsVisibility {
    #[default]
    Off,
    Everyone,
    Temporary {
        until_unix: u64,
    },
}

impl QsVisibility {
    pub fn is_active_at(self, now_unix: u64) -> bool {
        match self {
            Self::Off => false,
            Self::Everyone => true,
            Self::Temporary { until_unix } => until_unix > now_unix,
        }
    }

    pub fn normalized_at(self, now_unix: u64) -> Self {
        if self.is_active_at(now_unix) {
            self
        } else {
            Self::Off
        }
    }

    pub fn remaining_secs(self, now_unix: u64) -> Option<u64> {
        match self {
            Self::Temporary { until_unix } => Some(until_unix.saturating_sub(now_unix)),
            Self::Off | Self::Everyone => None,
        }
    }

    pub fn label(self, now_unix: u64) -> String {
        match self.normalized_at(now_unix) {
            Self::Off => "Aus".to_string(),
            Self::Everyone => "Für alle sichtbar".to_string(),
            Self::Temporary { until_unix } => {
                let mins = until_unix.saturating_sub(now_unix).div_ceil(60);
                format!("Zeitlich sichtbar (noch ca. {mins} Min.)")
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QsDeviceType {
    #[default]
    Unknown,
    Phone,
    Tablet,
    Laptop,
    Car,
    Foldable,
    Xr,
}

impl QsDeviceType {
    pub fn from_u8(raw: u8) -> Self {
        match raw {
            1 => Self::Phone,
            2 => Self::Tablet,
            3 => Self::Laptop,
            4 => Self::Car,
            5 => Self::Foldable,
            6 => Self::Xr,
            _ => Self::Unknown,
        }
    }

    pub fn as_u8(self) -> u8 {
        match self {
            Self::Unknown => 0,
            Self::Phone => 1,
            Self::Tablet => 2,
            Self::Laptop => 3,
            Self::Car => 4,
            Self::Foldable => 5,
            Self::Xr => 6,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Unknown => "Gerät",
            Self::Phone => "Smartphone",
            Self::Tablet => "Tablet",
            Self::Laptop => "Computer",
            Self::Car => "Auto",
            Self::Foldable => "Foldable",
            Self::Xr => "XR-Gerät",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QsPeer {
    pub endpoint_id: String,
    pub name: String,
    pub device_type: QsDeviceType,
    pub addresses: Vec<SocketAddr>,
    pub last_seen_unix: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QsBleMode {
    Silent,
    Notify,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum QsBleStatus {
    #[default]
    Inactive,
    Active {
        mode: QsBleMode,
    },
    Unavailable {
        reason: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QsAttachmentKind {
    File,
    Text,
    Url,
    Wifi,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QsTextKind {
    #[default]
    Plain,
    Url,
    Address,
    PhoneNumber,
}

impl QsTextKind {
    pub fn from_proto(raw: i32) -> Self {
        match raw {
            2 => Self::Url,
            3 => Self::Address,
            4 => Self::PhoneNumber,
            _ => Self::Plain,
        }
    }

    pub fn to_proto(self) -> i32 {
        match self {
            Self::Plain => 1,
            Self::Url => 2,
            Self::Address => 3,
            Self::PhoneNumber => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QsWifiSecurity {
    #[default]
    Unknown,
    Open,
    WpaPsk,
    Wep,
    Sae,
}

impl QsWifiSecurity {
    pub fn from_proto(raw: i32) -> Self {
        match raw {
            1 => Self::Open,
            2 => Self::WpaPsk,
            3 => Self::Wep,
            4 => Self::Sae,
            _ => Self::Unknown,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Unknown => "Unbekannt",
            Self::Open => "Offen",
            Self::WpaPsk => "WPA/WPA2-PSK",
            Self::Wep => "WEP",
            Self::Sae => "WPA3-SAE",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QsOfferFile {
    pub name: String,
    pub parent_folder: Option<String>,
    pub size: u64,
    pub mime_type: String,
    pub file_type: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QsOfferSummary {
    pub offer_id: String,
    pub sender_name: String,
    pub sender_device_type: QsDeviceType,
    pub pin_code: String,
    pub received_at_unix: u64,
    pub expires_at_unix: u64,
    pub total_bytes: u64,
    pub files: Vec<QsOfferFile>,
    pub text_title: Option<String>,
    pub text_kind: Option<QsTextKind>,
    pub wifi_ssid: Option<String>,
    pub wifi_security: Option<QsWifiSecurity>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QsTransferDirection {
    Incoming,
    Outgoing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QsTransferState {
    Connecting,
    WaitingForAccept,
    InProgress,
    Completed,
    Rejected,
    Cancelled,
    TimedOut,
    Failed,
}

impl QsTransferState {
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Completed | Self::Rejected | Self::Cancelled | Self::TimedOut | Self::Failed
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QsReceivedText {
    pub title: Option<String>,
    pub kind: QsTextKind,
    pub preview: String,
    pub truncated: bool,
    pub saved_path: Option<String>,
    /// Populated exclusively when the received URL passed strict `http://`/`https://` validation.
    pub safe_open_url: Option<String>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QsReceivedWifi {
    pub ssid: String,
    pub security: QsWifiSecurity,
    pub password: String,
    pub hidden_ssid: bool,
}

impl fmt::Debug for QsReceivedWifi {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("QsReceivedWifi")
            .field("ssid", &self.ssid)
            .field("security", &self.security)
            .field("password", &"<redacted>")
            .field("hidden_ssid", &self.hidden_ssid)
            .finish()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QsTransferRecord {
    pub transfer_id: String,
    pub direction: QsTransferDirection,
    pub peer_name: String,
    pub peer_endpoint_id: String,
    pub pin_code: Option<String>,
    pub state: QsTransferState,
    pub total_bytes: u64,
    pub transferred_bytes: u64,
    pub file_count: usize,
    pub started_at_unix: u64,
    pub updated_at_unix: u64,
    pub saved_paths: Vec<String>,
    pub received_texts: Vec<QsReceivedText>,
    pub received_wifi: Vec<QsReceivedWifi>,
    pub skipped_links: Vec<String>,
    pub note: Option<String>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum QsSendPayload {
    Files {
        paths: Vec<String>,
    },
    Text {
        text: String,
        title: Option<String>,
    },
    Url {
        url: String,
        title: Option<String>,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QsSnapshot {
    pub running: bool,
    pub visibility: QsVisibility,
    pub device_name: String,
    pub download_dir: String,
    pub configured_port: Option<u16>,
    pub bound_port: Option<u16>,
    pub ble_enabled: bool,
    pub ble_status: QsBleStatus,
    pub firewall_note: String,
    pub discovering: bool,
    pub active_lease_count: usize,
    pub peers: Vec<QsPeer>,
    pub pending_offers: Vec<QsOfferSummary>,
    pub transfers: Vec<QsTransferRecord>,
    pub last_error: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quickshare_types_visibility_redaction_and_utf8_truncation() {
        let vis = QsVisibility::Temporary { until_unix: 1_000 };
        assert!(vis.is_active_at(999));
        assert!(!vis.is_active_at(1_000));
        assert_eq!(vis.normalized_at(1_000), QsVisibility::Off);

        let wifi = QsReceivedWifi {
            ssid: "Studio-WiFi".into(),
            security: QsWifiSecurity::WpaPsk,
            password: "SuperSecretPassword!".into(),
            hidden_ssid: false,
        };
        let debug_out = format!("{wifi:?}");
        assert!(debug_out.contains("<redacted>"));
        assert!(!debug_out.contains("SuperSecretPassword"));

        let text = "aäöü€";
        let (cut, truncated) = truncate_utf8_bytes(text, 4);
        assert!(truncated);
        assert_eq!(cut, "aä");
        assert!(cut.len() <= 4);
    }
}
