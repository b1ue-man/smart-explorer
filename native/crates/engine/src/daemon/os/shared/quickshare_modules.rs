//! Daemon integration modules for Quick Share (`daemon/mod.rs` includes this once).

#[path = "ipc_protocol_quickshare.rs"]
pub mod ipc_protocol_quickshare;
#[path = "ipc_host_quickshare.rs"]
pub(in crate::daemon) mod ipc_host_quickshare;
#[path = "quickshare_ipc.rs"]
pub(in crate::daemon) mod quickshare_ipc;
#[path = "quickshare_ipc_client.rs"]
pub mod quickshare_ipc_client;
#[cfg(test)]
#[path = "quickshare_ipc_tests.rs"]
mod quickshare_ipc_tests;

pub use ipc_protocol_quickshare::{QsSettingPatch, QuickShareIpcReply, QuickShareIpcRequest};
pub use quickshare_ipc_client::{
    quickshare_accept_offer, quickshare_cancel_transfer, quickshare_offline_snapshot,
    quickshare_reject_offer, quickshare_release_discovery_lease, quickshare_renew_discovery_lease,
    quickshare_send, quickshare_set_visibility, quickshare_status_offline_or_peek,
    quickshare_status_peek, quickshare_update_settings,
};
