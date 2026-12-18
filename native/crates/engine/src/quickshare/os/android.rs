//! Android no-op platform stub for Quick Share.
//!
//! Android uses the native OS Quick Share implementation directly; this stub
//! keeps `smart_explorer_engine` compiling cleanly on `aarch64-linux-android`
//! and `x86_64-linux-android` without desktop LAN/BLE runtime dependencies.

use std::path::PathBuf;

use crate::quickshare::core::types::{QsBleStatus, QsSnapshot, QsVisibility};

pub fn default_download_dir() -> PathBuf {
    crate::support_dirs::app_data_dir().join("quickshare-downloads")
}

pub fn unsupported_snapshot() -> QsSnapshot {
    QsSnapshot {
        running: false,
        visibility: QsVisibility::Off,
        device_name: String::new(),
        download_dir: default_download_dir().to_string_lossy().into_owned(),
        configured_port: None,
        bound_port: None,
        ble_enabled: false,
        ble_status: QsBleStatus::Unavailable {
            reason: "Android nutzt das systemeigene Quick Share".into(),
        },
        firewall_note: String::new(),
        discovering: false,
        active_lease_count: 0,
        peers: Vec::new(),
        pending_offers: Vec::new(),
        transfers: Vec::new(),
        last_error: None,
    }
}
