//! Quick Share (Google Nearby Share / Nearby Connections v1 over Wi-Fi LAN
//! plus BLE Fast Initiation).
//!
//! Strict separation: `core/` contains pure protocol, cryptography, quarantine,
//! state machines, domain types and portable settings without OS imports.

pub mod core {
    pub mod d2d_crypto;
    pub mod endpoint_info;
    pub mod proto_offline;
    pub mod proto_payload;
    pub mod proto_secure_message;
    pub mod proto_sharing;
    pub mod proto_ukey;
    pub mod proto_wire;
    pub mod settings;
    pub mod types;
    pub mod ukey2;
}

pub use core::settings::{QuickShareSettings, SETTINGS_FILE_NAME};
pub use core::types::{
    now_unix_secs, truncate_utf8_bytes, QsAttachmentKind, QsBleMode, QsBleStatus, QsDeviceType,
    QsOfferFile, QsOfferSummary, QsPeer, QsReceivedText, QsReceivedWifi, QsSendPayload, QsSnapshot,
    QsTextKind, QsTransferDirection, QsTransferRecord, QsTransferState, QsVisibility,
    QsWifiSecurity, DISCOVERY_LEASE_TTL_SECS, FILE_CHUNK_SIZE, HANDSHAKE_TIMEOUT_SECS,
    MAX_BYTES_PAYLOAD_LEN, MAX_CONCURRENT_INCOMING, MAX_FILES_PER_TRANSFER, MAX_FRAME_LEN,
    MAX_HISTORY_ENTRIES, MAX_INLINE_TEXT_PREVIEW, MAX_PENDING_OFFERS, MDNS_SERVICE_TYPE,
    OFFER_TIMEOUT_SECS, SERVICE_ID_HASH, TRANSFER_IDLE_TIMEOUT_SECS,
};
