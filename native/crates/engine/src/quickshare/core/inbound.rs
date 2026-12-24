//! Platform-independent Quick Share inbound session protocol machine.

pub use super::inbound_plan::{
    InboundCallbacks, InboundConfig, InboundDecision, InboundFileSink, InboundOutcome,
    InboundStorage,
};

use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::watch;

use super::bytes_reassembly::BytesReassembler;
use super::endpoint_info::EndpointInfo;
use super::frame_io::{read_raw_frame, write_raw_frame, EncryptedChannel, RecvPoll};
use super::inbound_plan::{finalize_text_payload, process_file_chunk, validate_introduction};
use super::proto_offline::{
    OfflineConnectionResponseFrame, OfflineFrame, BWU_EVENT_UPGRADE_PATH_AVAILABLE,
    BWU_EVENT_UPGRADE_PATH_REQUEST,
};
use super::proto_payload::{
    CONTROL_EVENT_PAYLOAD_CANCELED, CONTROL_EVENT_PAYLOAD_ERROR, PACKET_TYPE_CONTROL,
    PACKET_TYPE_DATA, PAYLOAD_TYPE_BYTES, PAYLOAD_TYPE_FILE,
};
use super::proto_sharing::{
    PairedKeyResultFrame, SharingConnectionResponseFrame, SharingFrame, WifiCredentials,
    PAIRED_RESULT_FAIL, PAIRED_RESULT_UNABLE, RESP_ACCEPT, RESP_NOT_ENOUGH_SPACE, RESP_REJECT,
    RESP_TIMED_OUT,
};
use super::session_common::{
    fallback_device_name, handle_control_or_sharing, send_paired_key_encryption,
    send_ukey_alert_if_any,
};
use super::types::{QsDeviceType, QsReceivedWifi, HANDSHAKE_TIMEOUT_SECS};
use super::ukey2::Ukey2Responder;

pub async fn run_inbound_session<S, ST, CB>(
    mut stream: S,
    cfg: InboundConfig,
    mut storage: ST,
    callbacks: &mut CB,
    mut cancel_rx: watch::Receiver<bool>,
) -> Result<InboundOutcome, String>
where
    S: AsyncRead + AsyncWrite + Unpin,
    ST: InboundStorage,
    CB: InboundCallbacks,
{
    let hs_timeout = Duration::from_secs(HANDSHAKE_TIMEOUT_SECS);
    // 1. Plaintext CONNECTION_REQUEST
    let req_raw = read_raw_frame(&mut stream, hs_timeout)
        .await?
        .ok_or_else(|| "Verbindung vor CONNECTION_REQUEST geschlossen".to_string())?;
    let (sender_name, sender_device_type) = match OfflineFrame::decode(&req_raw)
        .map_err(|e| format!("CONNECTION_REQUEST ungültig: {e}"))?
    {
        OfflineFrame::ConnectionRequest(req) => {
            if let Ok(info) = EndpointInfo::decode_bytes(&req.endpoint_info) {
                (
                    info.device_name
                        .unwrap_or_else(|| fallback_device_name(&req.endpoint_name)),
                    info.device_type,
                )
            } else {
                (fallback_device_name(&req.endpoint_name), QsDeviceType::Unknown)
            }
        }
        _ => return Err("Erwartet OfflineFrame::ConnectionRequest".into()),
    };

    // 2. UKEY2 Responder Handshake
    let msg1 = read_raw_frame(&mut stream, hs_timeout)
        .await?
        .ok_or_else(|| "Verbindung vor UKEY2 ClientInit geschlossen".to_string())?;
    let (responder, msg2) = match Ukey2Responder::handle_client_init(&msg1) {
        Ok(pair) => pair,
        Err(err) => {
            send_ukey_alert_if_any(&mut stream, &err, hs_timeout).await;
            return Err(format!("UKEY2 ClientInit fehlgeschlagen: {err}"));
        }
    };
    write_raw_frame(&mut stream, &msg2, hs_timeout).await?;
    let msg3 = read_raw_frame(&mut stream, hs_timeout)
        .await?
        .ok_or_else(|| "Verbindung vor UKEY2 ClientFinish geschlossen".to_string())?;
    let ukey = match responder.handle_client_finish(&msg3) {
        Ok(out) => out,
        Err(err) => {
            send_ukey_alert_if_any(&mut stream, &err, hs_timeout).await;
            return Err(format!("UKEY2 ClientFinish fehlgeschlagen: {err}"));
        }
    };
    let pin_code = ukey.pin_code;

    // 3. Plaintext CONNECTION_RESPONSE (both directions)
    let our_resp = OfflineFrame::ConnectionResponse(OfflineConnectionResponseFrame::accept(
        cfg.os_type_offline,
    ));
    write_raw_frame(&mut stream, &our_resp.encode(), hs_timeout).await?;
    let peer_resp_raw = read_raw_frame(&mut stream, hs_timeout)
        .await?
        .ok_or_else(|| "Verbindung vor CONNECTION_RESPONSE geschlossen".to_string())?;
    match OfflineFrame::decode(&peer_resp_raw)
        .map_err(|e| format!("CONNECTION_RESPONSE ungültig: {e}"))?
    {
        OfflineFrame::ConnectionResponse(resp) if resp.is_accepted() => {}
        OfflineFrame::ConnectionResponse(_) => {
            return Err("Gegenstelle lehnte Nearby-Connections-Verbindung ab".into());
        }
        _ => return Err("Erwartet OfflineFrame::ConnectionResponse".into()),
    }

    // 4. Encrypted D2D channel + immediate simultaneous PairedKeyEncryption (deadlock-free)
    let mut chan = EncryptedChannel::new(stream, ukey.context, cfg.idle_timeout);
    let mut bytes_reasm = BytesReassembler::new();
    send_paired_key_encryption(&mut chan).await?;

    // 5. PairedKey exchange + IntroductionFrame (handles interleaved control frames)
    let mut sent_paired_result = false;
    let intro = loop {
        if *cancel_rx.borrow() {
            let _ = chan.send_sharing(&SharingFrame::Cancel).await;
            let _ = chan.send_disconnect(false, false).await;
            return Ok(InboundOutcome::Cancelled {
                sender_name,
                pin_code,
                reason: "Vor Angebotsannahme abgebrochen".into(),
            });
        }
        let Some(frame) = chan.recv_offline(hs_timeout).await? else {
            return Err("Gegenstelle trennte vor IntroductionFrame".into());
        };
        if let Some(sharing) = handle_control_or_sharing(&mut chan, &mut bytes_reasm, frame).await? {
            match sharing {
                SharingFrame::PairedKeyEncryption(_) => {
                    if !sent_paired_result {
                        chan.send_sharing(&SharingFrame::PairedKeyResult(PairedKeyResultFrame {
                            status: PAIRED_RESULT_UNABLE,
                            os_type: Some(cfg.os_type_sharing),
                        }))
                        .await?;
                        sent_paired_result = true;
                    }
                }
                SharingFrame::PairedKeyResult(res) => {
                    if res.status == PAIRED_RESULT_FAIL {
                        return Err("PairedKey-Prüfung vom Sender mit FAIL abgebrochen".into());
                    }
                }
                SharingFrame::Introduction(intro) => {
                    if !sent_paired_result {
                        chan.send_sharing(&SharingFrame::PairedKeyResult(PairedKeyResultFrame {
                            status: PAIRED_RESULT_UNABLE,
                            os_type: Some(cfg.os_type_sharing),
                        }))
                        .await?;
                    }
                    break intro;
                }
                SharingFrame::Cancel => {
                    return Ok(InboundOutcome::Cancelled {
                        sender_name,
                        pin_code,
                        reason: "Sender hat vor Angebotsbestätigung abgebrochen".into(),
                    });
                }
                _ => {}
            }
        }
    };

    // 6. Validate the introduction. Only Accept determines the target volume.
    let mut plan = match validate_introduction(
        &cfg.transfer_id,
        &sender_name,
        sender_device_type,
        &pin_code,
        cfg.offer_timeout,
        intro,
    ) {
        Ok(plan) => plan,
        Err(err) => {
            if let Some(code) = err.response_status {
                let _ = chan
                    .send_sharing(&SharingFrame::Response(SharingConnectionResponseFrame {
                        status: code,
                    }))
                    .await;
                let _ = chan.send_disconnect(false, false).await;
            }
            return Err(err.message);
        }
    };

    // 7. Await explicit user consent with KEEP_ALIVE handling
    let mut decision_rx = callbacks.on_offer(plan.summary.clone());
    let deadline = Instant::now() + cfg.offer_timeout;
    let mut keep_alive_seq: u32 = 1;
    loop {
        let now = Instant::now();
        if now >= deadline {
            let _ = chan
                .send_sharing(&SharingFrame::Response(SharingConnectionResponseFrame {
                    status: RESP_TIMED_OUT,
                }))
                .await;
            let _ = chan.send_disconnect(false, false).await;
            return Ok(InboundOutcome::TimedOut {
                sender_name,
                pin_code,
            });
        }
        let step_wait = (deadline - now).min(Duration::from_secs(10));
        tokio::select! {
            res = &mut decision_rx => {
                match res {
                    Ok(InboundDecision::Accept { download_dir_override }) => {
                        if let Some(dir) = download_dir_override {
                            storage.set_download_dir(dir);
                        }
                        break;
                    }
                    Ok(InboundDecision::Reject) | Err(_) => {
                        let _ = chan.send_sharing(&SharingFrame::Response(SharingConnectionResponseFrame {
                            status: RESP_REJECT,
                        })).await;
                        let _ = chan.send_disconnect(false, false).await;
                        return Ok(InboundOutcome::Rejected { sender_name, pin_code });
                    }
                    Ok(InboundDecision::Cancel) => {
                        let _ = chan.send_sharing(&SharingFrame::Cancel).await;
                        let _ = chan.send_disconnect(false, false).await;
                        return Ok(InboundOutcome::Cancelled {
                            sender_name,
                            pin_code,
                            reason: "Angebot lokal abgebrochen".into(),
                        });
                    }
                }
            }
            _ = cancel_rx.changed() => {
                if *cancel_rx.borrow() {
                    let _ = chan.send_sharing(&SharingFrame::Cancel).await;
                    let _ = chan.send_disconnect(false, false).await;
                    return Ok(InboundOutcome::Cancelled {
                        sender_name,
                        pin_code,
                        reason: "Angebot lokal abgebrochen".into(),
                    });
                }
            }
            incoming = chan.recv_offline_poll(step_wait) => {
                match incoming {
                    Ok(RecvPoll::Frame(OfflineFrame::Disconnection(d))) => {
                        if d.request_safe_to_disconnect {
                            let _ = chan.send_disconnect(false, true).await;
                        }
                        return Ok(InboundOutcome::Cancelled {
                            sender_name,
                            pin_code,
                            reason: "Sender trennte während Wartezeit auf Annahme".into(),
                        });
                    }
                    Ok(RecvPoll::Frame(frame)) => {
                        if let Some(SharingFrame::Cancel) =
                            handle_control_or_sharing(&mut chan, &mut bytes_reasm, frame).await?
                        {
                            return Ok(InboundOutcome::Cancelled {
                                sender_name,
                                pin_code,
                                reason: "Sender hat das Angebot zurückgezogen".into(),
                            });
                        }
                    }
                    Ok(RecvPoll::CleanEof) => {
                        return Ok(InboundOutcome::Cancelled {
                            sender_name,
                            pin_code,
                            reason: "Sender schloss Verbindung während Wartezeit".into(),
                        });
                    }
                    Ok(RecvPoll::IdleTimeout) => {
                        chan.send_keep_alive(false, keep_alive_seq).await?;
                        keep_alive_seq = keep_alive_seq.wrapping_add(1);
                    }
                    Err(e) => return Err(e),
                }
            }
        }
    }

    if let Some(avail) = storage.available_space() {
        if avail < plan.total_bytes {
            let _ = chan
                .send_sharing(&SharingFrame::Response(SharingConnectionResponseFrame {
                    status: RESP_NOT_ENOUGH_SPACE,
                }))
                .await;
            let _ = chan.send_disconnect(false, false).await;
            return Err(format!(
                "Nicht genügend Speicherplatz im gewählten Zielordner ({avail} < {} Bytes)",
                plan.total_bytes
            ));
        }
    }

    // 8. Send ACCEPT and receive strictly bound FILE and BYTES payloads
    chan.send_sharing(&SharingFrame::Response(SharingConnectionResponseFrame {
        status: RESP_ACCEPT,
    }))
    .await?;

    let mut saved_paths = Vec::new();
    let mut received_texts = Vec::new();
    let mut received_wifi = Vec::new();
    let mut transferred_bytes: u64 = 0;

    while plan.remaining_count() > 0 {
        let frame = tokio::select! {
            _ = cancel_rx.changed() => {
                if *cancel_rx.borrow() {
                    let _ = chan.send_sharing(&SharingFrame::Cancel).await;
                    let _ = chan.send_disconnect(false, false).await;
                    return Ok(InboundOutcome::Cancelled {
                        sender_name,
                        pin_code,
                        reason: "Empfang lokal abgebrochen".into(),
                    });
                }
                continue;
            }
            res = chan.recv_offline(cfg.idle_timeout) => {
                match res? {
                    Some(f) => f,
                    None => return Err("Verbindung während Übertragung vorzeitig geschlossen".into()),
                }
            }
        };

        match frame {
            OfflineFrame::KeepAlive(ka) => {
                if !ka.ack {
                    chan.send_keep_alive(true, ka.seq_num).await?;
                }
            }
            OfflineFrame::BandwidthUpgradeNegotiation(bwu) => {
                if matches!(
                    bwu.event_type,
                    BWU_EVENT_UPGRADE_PATH_AVAILABLE | BWU_EVENT_UPGRADE_PATH_REQUEST
                ) {
                    chan.send_upgrade_failure(bwu.medium).await?;
                }
            }
            OfflineFrame::Disconnection(d) => {
                if d.request_safe_to_disconnect {
                    let _ = chan.send_disconnect(false, true).await;
                }
                return Err("Sender trennte vor Abschluss aller Dateien".into());
            }
            OfflineFrame::PayloadTransfer(pt) => {
                if pt.packet_type == PACKET_TYPE_CONTROL {
                    if let Some(ctrl) = pt.control_message {
                        if matches!(
                            ctrl.event,
                            CONTROL_EVENT_PAYLOAD_CANCELED | CONTROL_EVENT_PAYLOAD_ERROR
                        ) {
                            return Ok(InboundOutcome::Cancelled {
                                sender_name,
                                pin_code,
                                reason: "Sender hat Payload abgebrochen".into(),
                            });
                        }
                    }
                    continue;
                }
                if pt.packet_type != PACKET_TYPE_DATA {
                    continue;
                }
                let header = pt
                    .payload_header
                    .ok_or_else(|| "PayloadTransferFrame ohne PayloadHeader".to_string())?;
                let chunk = pt
                    .payload_chunk
                    .ok_or_else(|| "PayloadTransferFrame ohne PayloadChunk".to_string())?;

                if header.payload_type == PAYLOAD_TYPE_FILE {
                    let before = saved_paths.len();
                    let result = process_file_chunk(
                        &cfg.transfer_id,
                        &storage,
                        &mut plan,
                        &header,
                        &chunk,
                        &mut saved_paths,
                    );
                    let delta = match result {
                        Ok(delta) => delta,
                        Err(error) => {
                            let _ = chan.send_payload_canceled(header.id, chunk.offset).await;
                            let _ = chan.send_sharing(&SharingFrame::Cancel).await;
                            return Err(error);
                        }
                    };
                    for path in &saved_paths[before..] {
                        callbacks.on_file_saved(path);
                    }
                    transferred_bytes = transferred_bytes.saturating_add(delta);
                    callbacks.on_progress(transferred_bytes, plan.total_bytes);
                } else if header.payload_type == PAYLOAD_TYPE_BYTES {
                    if let Some((pid, data)) = bytes_reasm.push(&header, &chunk)? {
                        if let Some(ptxt) = plan.texts.get_mut(&pid) {
                            if ptxt.completed {
                                return Err(format!("Doppelter Text-Payload {pid}"));
                            }
                            let rec = finalize_text_payload(
                                &cfg.transfer_id,
                                pid,
                                ptxt,
                                &data,
                                &storage,
                            )?;
                            transferred_bytes = transferred_bytes.saturating_add(data.len() as u64);
                            ptxt.completed = true;
                            callbacks.on_text_received(&rec);
                            received_texts.push(rec);
                            callbacks.on_progress(transferred_bytes, plan.total_bytes);
                        } else if let Some(pwifi) = plan.wifi.get_mut(&pid) {
                            if pwifi.completed {
                                return Err(format!("Doppelter WLAN-Payload {pid}"));
                            }
                            let creds = WifiCredentials::decode(&data)
                                .map_err(|e| format!("WifiCredentials ungültig: {e}"))?;
                            pwifi.completed = true;
                            let record = QsReceivedWifi {
                                ssid: pwifi.ssid.clone(),
                                security: pwifi.security,
                                password: creds.password,
                                hidden_ssid: creds.hidden_ssid,
                            };
                            callbacks.on_wifi_received(&record);
                            received_wifi.push(record);
                        } else {
                            let ctrl = SharingFrame::decode(&data)
                                .map_err(|e| format!("Steuerrahmen ungültig: {e}"))?;
                            if matches!(ctrl, SharingFrame::Cancel) {
                                return Ok(InboundOutcome::Cancelled {
                                    sender_name,
                                    pin_code,
                                    reason: "Sender hat die Übertragung abgebrochen".into(),
                                });
                            }
                        }
                    }
                } else {
                    return Err(format!("Nicht unterstützter PayloadType {}", header.payload_type));
                }
            }
            _ => {}
        }
    }

    let _ = chan.send_disconnect(false, false).await;
    chan.shutdown().await;
    Ok(InboundOutcome::Completed {
        sender_name,
        pin_code,
        saved_paths,
        received_texts,
        received_wifi,
        total_bytes: plan.total_bytes,
    })
}
