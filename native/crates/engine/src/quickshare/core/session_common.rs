//! Shared encrypted-channel helpers for Quick Share inbound & outbound sessions.

use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite};

use super::bytes_reassembly::BytesReassembler;
use super::frame_io::{write_raw_frame, EncryptedChannel};
use super::proto_offline::{
    OfflineFrame, BWU_EVENT_UPGRADE_PATH_AVAILABLE, BWU_EVENT_UPGRADE_PATH_REQUEST,
};
use super::proto_payload::{PACKET_TYPE_DATA, PAYLOAD_TYPE_BYTES};
use super::proto_sharing::{PairedKeyEncryptionFrame, SharingFrame};
use super::ukey2::Ukey2Error;

pub async fn send_paired_key_encryption<S: AsyncRead + AsyncWrite + Unpin>(
    chan: &mut EncryptedChannel<S>,
) -> Result<(), String> {
    let mut signed_data = [0u8; 72];
    let mut secret_id_hash = [0u8; 6];
    getrandom::getrandom(&mut signed_data)
        .map_err(|e| format!("Zufallsquelle (PairedKey) fehlgeschlagen: {e}"))?;
    getrandom::getrandom(&mut secret_id_hash)
        .map_err(|e| format!("Zufallsquelle (PairedKey) fehlgeschlagen: {e}"))?;
    chan.send_sharing(&SharingFrame::PairedKeyEncryption(PairedKeyEncryptionFrame {
        signed_data: signed_data.to_vec(),
        secret_id_hash: secret_id_hash.to_vec(),
        optional_signed_data: None,
    }))
    .await
}

/// Processes `KEEP_ALIVE`, `BANDWIDTH_UPGRADE_NEGOTIATION`, `DISCONNECTION`,
/// and `BYTES` control frames during handshake / offer / waiting phases.
pub async fn handle_control_or_sharing<S: AsyncRead + AsyncWrite + Unpin>(
    chan: &mut EncryptedChannel<S>,
    reasm: &mut BytesReassembler,
    frame: OfflineFrame,
) -> Result<Option<SharingFrame>, String> {
    match frame {
        OfflineFrame::KeepAlive(ka) => {
            if !ka.ack {
                chan.send_keep_alive(true, ka.seq_num).await?;
            }
            Ok(None)
        }
        OfflineFrame::BandwidthUpgradeNegotiation(bwu) => {
            if matches!(
                bwu.event_type,
                BWU_EVENT_UPGRADE_PATH_AVAILABLE | BWU_EVENT_UPGRADE_PATH_REQUEST
            ) {
                chan.send_upgrade_failure(bwu.medium).await?;
            }
            Ok(None)
        }
        OfflineFrame::PayloadTransfer(pt) if pt.packet_type == PACKET_TYPE_DATA => {
            let hdr = pt
                .payload_header
                .ok_or_else(|| "PayloadTransferFrame ohne Header".to_string())?;
            let chunk = pt
                .payload_chunk
                .ok_or_else(|| "PayloadTransferFrame ohne Chunk".to_string())?;
            if hdr.payload_type != PAYLOAD_TYPE_BYTES {
                return Err("Unerwarteter nicht-BYTES-Payload während Steuerphase".into());
            }
            if let Some((_, data)) = reasm.push(&hdr, &chunk)? {
                let sf = SharingFrame::decode(&data)
                    .map_err(|e| format!("Quick-Share-Steuerrahmen ungültig: {e}"))?;
                return Ok(Some(sf));
            }
            Ok(None)
        }
        OfflineFrame::Disconnection(d) => {
            if d.request_safe_to_disconnect {
                let _ = chan.send_disconnect(false, true).await;
            }
            Err("Gegenstelle hat die Verbindung getrennt".into())
        }
        _ => Ok(None),
    }
}

pub async fn send_ukey_alert_if_any<S: AsyncWrite + Unpin>(
    stream: &mut S,
    err: &Ukey2Error,
    timeout: Duration,
) {
    if let Ukey2Error::Alert { alert_wire, .. } = err {
        let _ = write_raw_frame(stream, alert_wire, timeout).await;
    }
}

pub fn fallback_device_name(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        "Unbekanntes Gerät".into()
    } else {
        trimmed.to_string()
    }
}
