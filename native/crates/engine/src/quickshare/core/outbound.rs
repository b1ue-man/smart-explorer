//! Platform-independent Quick Share outbound session protocol machine.

pub use super::outbound_stream::{
    OutboundCallbacks, OutboundConfig, OutboundFileItem, OutboundOutcome, OutboundPlan,
    OutboundSource,
};

use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::watch;

use super::bytes_reassembly::BytesReassembler;
use super::endpoint_info::EndpointInfo;
use super::frame_io::{read_raw_frame, write_raw_frame, EncryptedChannel, RecvPoll};
use super::outbound_stream::{
    build_introduction, stream_file_payload, validate_outbound_plan, StreamResult,
};
use super::proto_offline::{
    ConnectionRequestFrame, OfflineConnectionResponseFrame, OfflineFrame, MEDIUM_WIFI_LAN,
};
use super::proto_payload::{
    CONTROL_EVENT_PAYLOAD_CANCELED, CONTROL_EVENT_PAYLOAD_ERROR, PACKET_TYPE_CONTROL,
};
use super::proto_sharing::{
    PairedKeyResultFrame, SharingFrame, PAIRED_RESULT_FAIL, PAIRED_RESULT_UNABLE, RESP_ACCEPT,
    RESP_NOT_ENOUGH_SPACE, RESP_REJECT, RESP_TIMED_OUT, RESP_UNSUPPORTED_ATTACHMENT_TYPE,
};
use super::session_common::{
    handle_control_or_sharing, send_paired_key_encryption, send_ukey_alert_if_any,
};
use super::types::{QsDeviceType, HANDSHAKE_TIMEOUT_SECS};
use super::ukey2::Ukey2Initiator;

const POST_TRANSFER_WAIT: Duration = Duration::from_secs(10);

use crate::quickshare::os::source_handle::Sources;

pub async fn run_outbound_session<S, CB>(
    stream: S,
    cfg: OutboundConfig,
    plan: OutboundPlan,
    callbacks: &mut CB,
    cancel_rx: watch::Receiver<bool>,
) -> Result<OutboundOutcome, String>
where
    S: AsyncRead + AsyncWrite + Unpin,
    CB: OutboundCallbacks,
{
    // Direct protocol callers may construct a Path plan without the service.
    // Establish the same identity boundary before sending its introduction.
    let mut sources = Sources::default();
    if let OutboundPlan::Files(items) = &plan {
        for item in items {
            if let OutboundSource::Path(path) = &item.source {
                sources.remember(path)?;
            }
        }
    }
    run_with_sources(stream, cfg, plan, callbacks, cancel_rx, sources).await
}

pub(crate) async fn run_with_sources<S, CB>(
    mut stream: S,
    cfg: OutboundConfig,
    plan: OutboundPlan,
    callbacks: &mut CB,
    mut cancel_rx: watch::Receiver<bool>,
    sources: Sources,
) -> Result<OutboundOutcome, String>
where
    S: AsyncRead + AsyncWrite + Unpin,
    CB: OutboundCallbacks,
{
    validate_outbound_plan(&plan)?;
    let hs_timeout = Duration::from_secs(HANDSHAKE_TIMEOUT_SECS);
    let total_bytes = plan.total_bytes();

    // 1. Plaintext CONNECTION_REQUEST
    let ep_info = EndpointInfo::new_visible(&cfg.local_device_name, QsDeviceType::Laptop)?;
    let mut nonce_raw = [0u8; 4];
    getrandom::getrandom(&mut nonce_raw)
        .map_err(|e| format!("Zufallsquelle (Nonce) fehlgeschlagen: {e}"))?;
    let conn_req = OfflineFrame::ConnectionRequest(ConnectionRequestFrame {
        endpoint_id: cfg.local_endpoint_id.clone(),
        endpoint_name: cfg.local_device_name.clone(),
        handshake_data: Vec::new(),
        nonce: i32::from_be_bytes(nonce_raw),
        mediums: vec![MEDIUM_WIFI_LAN],
        endpoint_info: ep_info.encode_bytes(),
        keep_alive_interval_millis: Some(5_000),
        keep_alive_timeout_millis: Some(30_000),
    });
    write_raw_frame(&mut stream, &conn_req.encode(), hs_timeout).await?;

    // 2. UKEY2 Initiator Handshake
    let (initiator, msg1) = Ukey2Initiator::start()?;
    write_raw_frame(&mut stream, &msg1, hs_timeout).await?;
    let msg2 = read_raw_frame(&mut stream, hs_timeout)
        .await?
        .ok_or_else(|| "Gegenstelle schloss Verbindung vor UKEY2 ServerInit".to_string())?;
    let (msg3, ukey) = match initiator.handle_server_init(&msg2) {
        Ok(res) => res,
        Err(err) => {
            send_ukey_alert_if_any(&mut stream, &err, hs_timeout).await;
            return Err(format!("UKEY2 ServerInit fehlgeschlagen: {err}"));
        }
    };
    write_raw_frame(&mut stream, &msg3, hs_timeout).await?;
    let pin_code = ukey.pin_code;

    // 3. Plaintext CONNECTION_RESPONSE (both directions)
    let our_resp = OfflineFrame::ConnectionResponse(OfflineConnectionResponseFrame::accept(
        cfg.os_type_offline,
    ));
    write_raw_frame(&mut stream, &our_resp.encode(), hs_timeout).await?;
    let peer_resp_raw = read_raw_frame(&mut stream, hs_timeout)
        .await?
        .ok_or_else(|| "Gegenstelle schloss Verbindung vor CONNECTION_RESPONSE".to_string())?;
    match OfflineFrame::decode(&peer_resp_raw)
        .map_err(|e| format!("CONNECTION_RESPONSE ungültig: {e}"))?
    {
        OfflineFrame::ConnectionResponse(resp) if resp.is_accepted() => {}
        OfflineFrame::ConnectionResponse(_) => {
            return Err("Empfänger lehnte Nearby-Connections-Verbindung ab".into());
        }
        _ => return Err("Erwartet OfflineFrame::ConnectionResponse".into()),
    }

    // 4. Encrypted D2D channel, emit Sender-PIN immediately, simultaneous PairedKeyEncryption
    callbacks.on_pin_ready(&pin_code);
    let mut chan = EncryptedChannel::new(stream, ukey.context, cfg.idle_timeout);
    let mut bytes_reasm = BytesReassembler::new();
    send_paired_key_encryption(&mut chan).await?;

    // 5. Complete PairedKey exchange (deadlock-free, handles interleaved frames)
    let mut got_peer_pke = false;
    let mut got_peer_pkr = false;
    while !(got_peer_pke && got_peer_pkr) {
        if *cancel_rx.borrow() {
            let _ = chan.send_sharing(&SharingFrame::Cancel).await;
            let _ = chan.send_disconnect(false, false).await;
            return Ok(OutboundOutcome::Cancelled {
                pin_code,
                reason: "Vor Angebotsversand lokal abgebrochen".into(),
            });
        }
        let Some(frame) = chan.recv_offline(hs_timeout).await? else {
            return Err("Empfänger trennte während PairedKey-Austausch".into());
        };
        if let Some(sf) = handle_control_or_sharing(&mut chan, &mut bytes_reasm, frame).await? {
            match sf {
                SharingFrame::PairedKeyEncryption(_) => {
                    if !got_peer_pke {
                        got_peer_pke = true;
                        chan.send_sharing(&SharingFrame::PairedKeyResult(PairedKeyResultFrame {
                            status: PAIRED_RESULT_UNABLE,
                            os_type: Some(cfg.os_type_sharing),
                        }))
                        .await?;
                    }
                }
                SharingFrame::PairedKeyResult(res) => {
                    if res.status == PAIRED_RESULT_FAIL {
                        return Err("Empfänger meldete PairedKey FAIL".into());
                    }
                    got_peer_pkr = true;
                }
                SharingFrame::Cancel => {
                    return Ok(OutboundOutcome::Cancelled {
                        pin_code,
                        reason: "Empfänger brach während PairedKey ab".into(),
                    });
                }
                _ => {}
            }
        }
    }

    // 6. Send IntroductionFrame
    let (intro, planned_ids) = build_introduction(&mut chan, &plan);
    chan.send_sharing(&SharingFrame::Introduction(intro)).await?;

    // 7. Await SharingFrame::Response with KEEP_ALIVE & cancel watch
    let deadline = Instant::now() + cfg.accept_timeout;
    let mut ka_seq: u32 = 1;
    loop {
        let now = Instant::now();
        if now >= deadline {
            let _ = chan.send_sharing(&SharingFrame::Cancel).await;
            let _ = chan.send_disconnect(false, false).await;
            return Ok(OutboundOutcome::TimedOut { pin_code });
        }
        let wait_step = (deadline - now).min(Duration::from_secs(10));
        tokio::select! {
            _ = cancel_rx.changed() => {
                if *cancel_rx.borrow() {
                    let _ = chan.send_sharing(&SharingFrame::Cancel).await;
                    let _ = chan.send_disconnect(false, false).await;
                    return Ok(OutboundOutcome::Cancelled {
                        pin_code,
                        reason: "Warten auf Annahme lokal abgebrochen".into(),
                    });
                }
            }
            incoming = chan.recv_offline_poll(wait_step) => {
                match incoming {
                    Ok(RecvPoll::Frame(frame)) => {
                        if let Some(sf) = handle_control_or_sharing(&mut chan, &mut bytes_reasm, frame).await? {
                            match sf {
                                SharingFrame::Response(resp) => match resp.status {
                                    RESP_ACCEPT => break,
                                    RESP_REJECT => return Ok(OutboundOutcome::Rejected { pin_code }),
                                    RESP_TIMED_OUT => return Ok(OutboundOutcome::TimedOut { pin_code }),
                                    RESP_NOT_ENOUGH_SPACE => {
                                        return Err("Empfänger hat nicht genügend Speicherplatz (NOT_ENOUGH_SPACE)".into());
                                    }
                                    RESP_UNSUPPORTED_ATTACHMENT_TYPE => {
                                        return Err("Empfänger unterstützt diesen Anhangtyp nicht (UNSUPPORTED_ATTACHMENT_TYPE)".into());
                                    }
                                    other => {
                                        return Err(format!("Unerwarteter Quick-Share-Antwortstatus {other}"));
                                    }
                                },
                                SharingFrame::Cancel => {
                                    return Ok(OutboundOutcome::Cancelled {
                                        pin_code,
                                        reason: "Empfänger hat das Angebot abgebrochen".into(),
                                    });
                                }
                                _ => {}
                            }
                        }
                    }
                    Ok(RecvPoll::CleanEof) => return Err("Empfänger schloss Verbindung vor Angebotsantwort".into()),
                    Ok(RecvPoll::IdleTimeout) => {
                        chan.send_keep_alive(false, ka_seq).await?;
                        ka_seq = ka_seq.wrapping_add(1);
                    }
                    Err(e) => return Err(e),
                }
            }
        }
    }

    // 8. Stream all payloads
    let mut transferred: u64 = 0;
    match &plan {
        OutboundPlan::Files(items) => {
            for (item, &payload_id) in items.iter().zip(planned_ids.iter()) {
                if *cancel_rx.borrow() {
                    let _ = chan.send_payload_canceled(payload_id, 0).await;
                    let _ = chan.send_sharing(&SharingFrame::Cancel).await;
                    let _ = chan.send_disconnect(false, false).await;
                    return Ok(OutboundOutcome::Cancelled {
                        pin_code,
                        reason: "Übertragung lokal abgebrochen".into(),
                    });
                }
                let before = transferred;
                match stream_file_payload(
                    &mut chan,
                    payload_id,
                    item,
                    &mut transferred,
                    total_bytes,
                    callbacks,
                    &cancel_rx,
                    &sources,
                )
                .await
                {
                    Err(error) => {
                        let offset = transferred.saturating_sub(before) as i64;
                        let _ = chan.send_payload_canceled(payload_id, offset).await;
                        let _ = chan.send_sharing(&SharingFrame::Cancel).await;
                        return Err(error);
                    }
                    Ok(StreamResult::Done) => {}
                    Ok(StreamResult::Cancelled) => {
                        return Ok(OutboundOutcome::Cancelled {
                            pin_code,
                            reason: "Übertragung lokal abgebrochen".into(),
                        });
                    }
                }
            }
        }
        OutboundPlan::Text { text, .. } => {
            chan.send_bytes_payload(planned_ids[0], text.as_bytes())
                .await?;
            transferred = text.len() as u64;
            callbacks.on_progress(transferred, total_bytes);
        }
    }

    // 9. Wait up to 10s for receiver DISCONNECTION or clean EOF
    if receiver_cancelled(&mut chan, &mut bytes_reasm).await? {
        return Ok(OutboundOutcome::Cancelled {
            pin_code,
            reason: "Empfänger brach beim Abschluss ab".into(),
        });
    }
    chan.shutdown().await;
    Ok(OutboundOutcome::Completed {
        pin_code,
        total_bytes,
    })
}

async fn receiver_cancelled<S: AsyncRead + AsyncWrite + Unpin>(
    chan: &mut EncryptedChannel<S>,
    bytes_reasm: &mut BytesReassembler,
) -> Result<bool, String> {
    let drain_deadline = Instant::now() + POST_TRANSFER_WAIT;
    while Instant::now() < drain_deadline {
        let rem = drain_deadline.saturating_duration_since(Instant::now());
        match chan.recv_offline(rem).await {
            Ok(None) => break,
            Ok(Some(OfflineFrame::Disconnection(d))) => {
                if d.request_safe_to_disconnect {
                    let _ = chan.send_disconnect(false, true).await;
                }
                break;
            }
            Ok(Some(OfflineFrame::KeepAlive(ka))) if !ka.ack => {
                let _ = chan.send_keep_alive(true, ka.seq_num).await;
            }
            Ok(Some(OfflineFrame::PayloadTransfer(pt))) if pt.packet_type == PACKET_TYPE_CONTROL => {
                if let Some(ctrl) = pt.control_message {
                    if matches!(
                        ctrl.event,
                        CONTROL_EVENT_PAYLOAD_CANCELED | CONTROL_EVENT_PAYLOAD_ERROR
                    ) {
                        return Ok(true);
                    }
                }
            }
            Ok(Some(OfflineFrame::PayloadTransfer(pt)))
                if pt.packet_type == super::proto_payload::PACKET_TYPE_DATA
                    && pt.payload_header.as_ref().is_some_and(|header| {
                        header.payload_type == super::proto_payload::PAYLOAD_TYPE_BYTES
                    }) =>
            {
                let frame = OfflineFrame::PayloadTransfer(pt);
                if let Some(SharingFrame::Cancel) =
                    handle_control_or_sharing(chan, bytes_reasm, frame).await?
                {
                    return Ok(true);
                }
            }
            Ok(Some(_)) => {}
            Err(_) => break,
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quickshare::core::d2d_crypto::D2DConnectionContextV1;

    #[test]
    fn quickshare_completion_honors_bytes_and_control_cancel_but_allows_old_disconnect() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            for mode in 0..4 {
                let (a, b) = tokio::io::duplex(16 * 1024);
                let context = |init| D2DConnectionContextV1::from_next_secret(&[9; 32], init).unwrap();
                let mut tx = EncryptedChannel::new(a, context(true), Duration::from_secs(2));
                let mut rx = EncryptedChannel::new(b, context(false), Duration::from_secs(2));
                match mode {
                    0 => tx.send_sharing(&SharingFrame::Cancel).await.unwrap(),
                    1 => tx.send_payload_canceled(42, 0).await.unwrap(),
                    2 => tx.send_disconnect(false, false).await.unwrap(),
                    _ => {}
                }
                tx.shutdown().await;
                let cancelled = receiver_cancelled(&mut rx, &mut BytesReassembler::new()).await.unwrap();
                assert_eq!(cancelled, mode < 2);
            }
        });
    }
}
