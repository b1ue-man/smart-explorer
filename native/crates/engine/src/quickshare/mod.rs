//! Quick Share (Google Nearby Share / Nearby Connections v1 over Wi-Fi LAN
//! plus BLE Fast Initiation).
//!
//! Strict separation: `core/` contains pure protocol, cryptography, quarantine,
//! state machines, domain types and portable settings without OS imports.

pub mod core {
    pub mod bytes_reassembly;
    pub mod d2d_crypto;
    pub mod endpoint_info;
    pub mod frame_io;
    pub mod inbound;
    pub mod inbound_plan;
    pub mod outbound;
    pub mod outbound_stream;
    pub mod proto_offline;
    pub mod proto_payload;
    pub mod proto_secure_message;
    pub mod proto_sharing;
    pub mod proto_ukey;
    pub mod proto_wire;
    pub mod quarantine;
    pub mod session_common;
    pub mod settings;
    pub mod types;
    pub mod ukey2;
}

pub mod os {
    #[path = "shared/source_handle.rs"]
    pub(crate) mod source_handle;
    #[cfg(any(target_os = "linux", target_os = "android"))]
    #[path = "unix_source.rs"]
    pub(crate) mod source;
    #[cfg(windows)]
    #[path = "windows/source.rs"]
    pub(crate) mod source;
    #[cfg(windows)]
    pub mod windows;
    #[cfg(target_os = "linux")]
    pub mod linux_os;
    #[cfg(target_os = "android")]
    pub mod android;

    #[cfg(windows)]
    pub use windows::ble as ble_platform;
    #[cfg(windows)]
    pub use windows::platform;
    #[cfg(target_os = "linux")]
    pub use linux_os::ble as ble_platform;
    #[cfg(target_os = "linux")]
    pub use linux_os::platform;

    #[cfg(any(windows, target_os = "linux"))]
    pub mod shared {
        pub mod ble;
        pub mod framing;
        pub mod mdns;
        #[cfg(test)]
        mod protocol_security_tests;
        #[cfg(test)]
        mod protocol_tests;
        pub mod service;
        pub mod service_actor;
        pub mod service_state;
        #[cfg(test)]
        mod service_tests;
        pub mod staging;
    }
}

#[cfg(any(windows, target_os = "linux"))]
pub use os::platform::{default_download_dir, firewall_note};
#[cfg(any(windows, target_os = "linux"))]
pub use os::shared::service::QuickShareService;
#[cfg(target_os = "android")]
pub use os::android::{default_download_dir, unsupported_snapshot};

pub use core::quarantine::{
    sanitize_leaf_name, sanitize_parent_folder, validate_safe_http_url,
};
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
