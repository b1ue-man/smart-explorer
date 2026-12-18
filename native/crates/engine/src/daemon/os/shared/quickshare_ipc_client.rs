//! Authenticated daemon IPC client for Quick Share (desktop GUI, `se`, completions).
//!
//! All daemon connections dial exclusively through `crate::daemon::ipc_proof::connect`
//! (or `ipc_client::request_if_running`). Read-only peeks never start the daemon.

use std::time::Duration;

use super::ipc_protocol_quickshare::{QsSettingPatch, QuickShareIpcReply, QuickShareIpcRequest};
use crate::daemon::ipc_client::{ensure_worker_ready, request_if_running};
use crate::daemon::ipc_protocol::{
    read_response, set_stream_timeout, write_request, IpcRequest, IpcResponse,
};
use crate::daemon::ipc_storage::{read_ipc_addr, read_token};

use crate::quickshare::{
    now_unix_secs, QsBleStatus, QsSendPayload, QsSnapshot, QsVisibility, QuickShareSettings,
};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(2);
const CONTROL_TIMEOUT: Duration = Duration::from_secs(10);
const SEND_START_TIMEOUT: Duration = Duration::from_secs(20);

/// Builds an offline status snapshot from `quickshare.json` without starting the daemon.
pub fn quickshare_offline_snapshot() -> QsSnapshot {
    #[cfg(target_os = "android")]
    {
        crate::quickshare::unsupported_snapshot()
    }
    #[cfg(any(windows, target_os = "linux"))]
    {
        let now = now_unix_secs();
        let (settings, last_error) = match QuickShareSettings::load() {
            Ok(s) => (s, None),
            Err(e) => (QuickShareSettings::default(), Some(e)),
        };
        let device_name = settings
            .device_name
            .clone()
            .unwrap_or_else(crate::daemon::ipc_host::default_device_name);
        let download_dir = settings.download_dir.clone().unwrap_or_else(|| {
            crate::quickshare::default_download_dir()
                .to_string_lossy()
                .into_owned()
        });
        QsSnapshot {
            running: false,
            visibility: settings.effective_visibility(now),
            device_name,
            download_dir,
            configured_port: settings.listen_port,
            bound_port: None,
            ble_enabled: settings.ble_enabled,
            ble_status: QsBleStatus::Inactive,
            firewall_note: crate::quickshare::firewall_note(None, settings.listen_port),
            discovering: false,
            active_lease_count: 0,
            peers: Vec::new(),
            pending_offers: Vec::new(),
            transfers: Vec::new(),
            last_error,
        }
    }
}

fn exchange_ready(
    req: QuickShareIpcRequest,
    timeout: Duration,
) -> Result<QuickShareIpcReply, String> {
    ensure_worker_ready()?;
    let token = read_token().map_err(|e| format!("Background-Worker Token: {e}"))?;
    let addr = read_ipc_addr().ok_or_else(|| "Background-Worker IPC nicht bereit".to_string())?;
    let mut stream = crate::daemon::ipc_proof::connect(&addr, CONNECT_TIMEOUT)
        .map_err(|e| format!("Background-Worker IPC: {e}"))?;
    set_stream_timeout(&stream, Some(timeout));
    write_request(&mut stream, &IpcRequest::QuickShare { token, req })
        .map_err(|e| format!("Quick-Share-IPC senden: {e}"))?;
    match read_response(&mut stream).map_err(|e| format!("Quick-Share-IPC lesen: {e}"))? {
        IpcResponse::QuickShare(reply) => Ok(reply),
        IpcResponse::Err { msg, .. } => Err(msg),
        _ => Err("Unerwartete Antwort des Background-Workers".into()),
    }
}

fn exchange_if_running(
    req: QuickShareIpcRequest,
    timeout: Duration,
) -> Result<Option<QuickShareIpcReply>, String> {
    match request_if_running(
        |token| IpcRequest::QuickShare { token, req },
        timeout,
    )? {
        None => Ok(None),
        Some(IpcResponse::QuickShare(reply)) => Ok(Some(reply)),
        Some(IpcResponse::Err { msg, .. }) => Err(msg),
        Some(_) => Err("Unerwartete Antwort des Background-Workers".into()),
    }
}

fn expect_snapshot(reply: QuickShareIpcReply) -> Result<QsSnapshot, String> {
    match reply {
        QuickShareIpcReply::Snapshot(snap) => Ok(*snap),
        QuickShareIpcReply::SendStarted { snapshot, .. } => Ok(*snapshot),
    }
}

/// Reads Quick Share status from a running daemon without starting one (`Ok(None)` if stopped).
pub fn quickshare_status_peek() -> Result<Option<QsSnapshot>, String> {
    match exchange_if_running(QuickShareIpcRequest::Status, CONTROL_TIMEOUT)? {
        None => Ok(None),
        Some(reply) => expect_snapshot(reply).map(Some),
    }
}

/// Reads live daemon Quick Share status if running, or falls back to `quickshare.json` offline.
pub fn quickshare_status_offline_or_peek() -> Result<QsSnapshot, String> {
    match quickshare_status_peek()? {
        Some(snap) => Ok(snap),
        None => Ok(quickshare_offline_snapshot()),
    }
}

pub fn quickshare_set_visibility(visibility: QsVisibility) -> Result<QsSnapshot, String> {
    if matches!(visibility, QsVisibility::Off) {
        if let Some(reply) = exchange_if_running(
            QuickShareIpcRequest::SetVisibility { visibility },
            CONTROL_TIMEOUT,
        )? {
            return expect_snapshot(reply);
        }
        QuickShareSettings::update(|s| {
            s.visibility = QsVisibility::Off;
            Ok(())
        })?;
        return Ok(quickshare_offline_snapshot());
    }
    expect_snapshot(exchange_ready(
        QuickShareIpcRequest::SetVisibility { visibility },
        CONTROL_TIMEOUT,
    )?)
}

pub fn quickshare_renew_discovery_lease(
    client_id: String,
    ttl_secs: Option<u64>,
) -> Result<QsSnapshot, String> {
    expect_snapshot(exchange_ready(
        QuickShareIpcRequest::RenewDiscoveryLease {
            client_id,
            ttl_secs,
        },
        CONTROL_TIMEOUT,
    )?)
}

pub fn quickshare_release_discovery_lease(client_id: String) -> Result<Option<QsSnapshot>, String> {
    match exchange_if_running(
        QuickShareIpcRequest::ReleaseDiscoveryLease { client_id },
        CONTROL_TIMEOUT,
    )? {
        None => Ok(None),
        Some(reply) => expect_snapshot(reply).map(Some),
    }
}

pub fn quickshare_send(
    target: String,
    payload: QsSendPayload,
    timeout_secs: Option<u64>,
) -> Result<(String, QsSnapshot), String> {
    match exchange_ready(
        QuickShareIpcRequest::Send {
            target,
            payload,
            timeout_secs,
        },
        SEND_START_TIMEOUT,
    )? {
        QuickShareIpcReply::SendStarted {
            transfer_id,
            snapshot,
        } => Ok((transfer_id, *snapshot)),
        QuickShareIpcReply::Snapshot(_) => Err("Unerwartete Antwort beim Starten des Versands".into()),
    }
}

pub fn quickshare_accept_offer(
    offer_id: String,
    download_dir: Option<String>,
) -> Result<QsSnapshot, String> {
    match exchange_if_running(
        QuickShareIpcRequest::AcceptOffer {
            offer_id,
            download_dir,
        },
        CONTROL_TIMEOUT,
    )? {
        Some(reply) => expect_snapshot(reply),
        None => Err("Hintergrunddienst läuft nicht; kein offenes Quick-Share-Angebot".into()),
    }
}

pub fn quickshare_reject_offer(offer_id: String) -> Result<QsSnapshot, String> {
    match exchange_if_running(
        QuickShareIpcRequest::RejectOffer { offer_id },
        CONTROL_TIMEOUT,
    )? {
        Some(reply) => expect_snapshot(reply),
        None => Err("Hintergrunddienst läuft nicht; kein offenes Quick-Share-Angebot".into()),
    }
}

pub fn quickshare_cancel_transfer(transfer_id: String) -> Result<QsSnapshot, String> {
    match exchange_if_running(
        QuickShareIpcRequest::CancelTransfer { transfer_id },
        CONTROL_TIMEOUT,
    )? {
        Some(reply) => expect_snapshot(reply),
        None => Err("Hintergrunddienst läuft nicht; keine aktive Quick-Share-Übertragung".into()),
    }
}

pub fn quickshare_update_settings(
    device_name: QsSettingPatch<String>,
    download_dir: QsSettingPatch<String>,
    listen_port: QsSettingPatch<u16>,
    ble_enabled: Option<bool>,
) -> Result<QsSnapshot, String> {
    let req = QuickShareIpcRequest::UpdateSettings {
        device_name: device_name.clone(),
        download_dir: download_dir.clone(),
        listen_port: listen_port.clone(),
        ble_enabled,
    };
    if let Some(reply) = exchange_if_running(req, CONTROL_TIMEOUT)? {
        return expect_snapshot(reply);
    }
    QuickShareSettings::update(|s| {
        if let Some(v) = device_name.into_option_patch() {
            s.device_name = v;
        }
        if let Some(v) = download_dir.into_option_patch() {
            s.download_dir = v;
        }
        if let Some(v) = listen_port.into_option_patch() {
            s.listen_port = v;
        }
        if let Some(v) = ble_enabled {
            s.ble_enabled = v;
        }
        Ok(())
    })?;
    Ok(quickshare_offline_snapshot())
}
