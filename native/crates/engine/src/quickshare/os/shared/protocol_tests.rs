//! Loopback TCP end-to-end tests for Quick Share file, subfolder, 0-byte,
//! collision-free promotion, text/large-autosave, URL, and Wi-Fi transfers.

use std::path::PathBuf;
use std::time::Duration;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{oneshot, watch};

use crate::quickshare::core::bytes_reassembly::BytesReassembler;
use crate::quickshare::core::d2d_crypto::D2DConnectionContextV1;
use crate::quickshare::core::endpoint_info::EndpointInfo;
use crate::quickshare::core::frame_io::{read_raw_frame, write_raw_frame, EncryptedChannel};
use crate::quickshare::core::inbound::{
    run_inbound_session, InboundCallbacks, InboundConfig, InboundDecision, InboundOutcome,
};
use crate::quickshare::core::outbound::{
    run_outbound_session, OutboundCallbacks, OutboundConfig, OutboundOutcome, OutboundPlan,
};
use crate::quickshare::core::proto_offline::{
    BandwidthUpgradeNegotiationFrame, ConnectionRequestFrame, KeepAliveFrame,
    OfflineConnectionResponseFrame, OfflineFrame, BWU_EVENT_UPGRADE_FAILURE,
    BWU_EVENT_UPGRADE_PATH_AVAILABLE, MEDIUM_WIFI_LAN, OS_TYPE_LINUX,
};
use crate::quickshare::core::proto_payload::PACKET_TYPE_DATA;
use crate::quickshare::core::proto_sharing::{
    IntroductionFrame, PairedKeyEncryptionFrame, PairedKeyResultFrame, SharingFrame,
    WifiCredentials, WifiCredentialsMetadata, PAIRED_RESULT_UNABLE, RESP_ACCEPT,
    SHARING_OS_UNKNOWN,
};
use crate::quickshare::core::types::{
    QsDeviceType, QsOfferSummary, QsTextKind, QsWifiSecurity, MAX_INLINE_TEXT_PREVIEW,
};
use crate::quickshare::core::ukey2::Ukey2Initiator;
use crate::quickshare::os::shared::staging::{collect_send_files, FsInboundStorage};

pub(super) struct AutoDecisionCb {
    pub decision: Option<InboundDecision>,
    pub seen_offer: Option<QsOfferSummary>,
}

impl InboundCallbacks for AutoDecisionCb {
    fn on_offer(&mut self, offer: QsOfferSummary) -> oneshot::Receiver<InboundDecision> {
        self.seen_offer = Some(offer);
        let (tx, rx) = oneshot::channel();
        let _ = tx.send(self.decision.take().unwrap_or(InboundDecision::Reject));
        rx
    }
    fn on_progress(&mut self, _transferred: u64, _total: u64) {}
}

pub(super) struct SenderCb {
    pub pin: Option<String>,
    pub last_progress: u64,
}

impl OutboundCallbacks for SenderCb {
    fn on_pin_ready(&mut self, pin_code: &str) {
        self.pin = Some(pin_code.to_string());
    }
    fn on_progress(&mut self, transferred: u64, _total: u64) {
        self.last_progress = transferred;
    }
}

pub(super) async fn loopback_pair() -> (TcpStream, TcpStream) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (client, server) = tokio::join!(TcpStream::connect(addr), listener.accept());
    (client.unwrap(), server.unwrap().0)
}

pub(super) async fn raw_handshake_initiator<'a>(
    stream: &'a mut TcpStream,
    name: &str,
) -> EncryptedChannel<&'a mut TcpStream> {
    let t = Duration::from_secs(5);
    let ep = EndpointInfo::new_visible(name, QsDeviceType::Phone).unwrap();
    write_raw_frame(
        stream,
        &OfflineFrame::ConnectionRequest(ConnectionRequestFrame {
            endpoint_id: "RAW1".into(),
            endpoint_name: name.into(),
            handshake_data: Vec::new(),
            nonce: 1,
            mediums: vec![MEDIUM_WIFI_LAN],
            endpoint_info: ep.encode_bytes(),
            keep_alive_interval_millis: Some(5000),
            keep_alive_timeout_millis: Some(30000),
        })
        .encode(),
        t,
    )
    .await
    .unwrap();
    let (init, m1) = Ukey2Initiator::start().unwrap();
    write_raw_frame(stream, &m1, t).await.unwrap();
    let m2 = read_raw_frame(stream, t).await.unwrap().unwrap();
    let (m3, out) = init.handle_server_init(&m2).unwrap();
    write_raw_frame(stream, &m3, t).await.unwrap();
    write_raw_frame(
        stream,
        &OfflineFrame::ConnectionResponse(OfflineConnectionResponseFrame::accept(OS_TYPE_LINUX))
            .encode(),
        t,
    )
    .await
    .unwrap();
    let _ = read_raw_frame(stream, t).await.unwrap().unwrap();
    let ctx: D2DConnectionContextV1 = out.context;
    EncryptedChannel::new(stream, ctx, t)
}

pub(super) async fn send_paired_key_and_wait_ack(chan: &mut EncryptedChannel<&mut TcpStream>) {
    chan.send_sharing(&SharingFrame::PairedKeyEncryption(PairedKeyEncryptionFrame {
        signed_data: vec![0x33; 72],
        secret_id_hash: vec![0x44; 6],
        optional_signed_data: None,
    }))
    .await
    .unwrap();
    let mut saw_pkr = false;
    let mut reasm = BytesReassembler::new();
    for _ in 0..8 {
        let f = chan.recv_offline(Duration::from_secs(5)).await.unwrap().unwrap();
        match f {
            OfflineFrame::KeepAlive(KeepAliveFrame { ack: true, .. }) => {}
            OfflineFrame::BandwidthUpgradeNegotiation(BandwidthUpgradeNegotiationFrame {
                event_type: BWU_EVENT_UPGRADE_FAILURE,
                ..
            }) => {}
            OfflineFrame::PayloadTransfer(pt) if pt.packet_type == PACKET_TYPE_DATA => {
                if let Some((_, data)) = reasm
                    .push(
                        pt.payload_header.as_ref().unwrap(),
                        pt.payload_chunk.as_ref().unwrap(),
                    )
                    .unwrap()
                {
                    match SharingFrame::decode(&data).unwrap() {
                        SharingFrame::PairedKeyEncryption(_) => {
                            chan.send_sharing(&SharingFrame::PairedKeyResult(
                                PairedKeyResultFrame {
                                    status: PAIRED_RESULT_UNABLE,
                                    os_type: Some(SHARING_OS_UNKNOWN),
                                },
                            ))
                            .await
                            .unwrap();
                        }
                        SharingFrame::PairedKeyResult(_) => {
                            saw_pkr = true;
                            break;
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    assert!(saw_pkr);
}

pub(super) async fn wait_sharing_response(chan: &mut EncryptedChannel<&mut TcpStream>) -> i32 {
    let mut reasm = BytesReassembler::new();
    for _ in 0..10 {
        let f = chan.recv_offline(Duration::from_secs(5)).await.unwrap().unwrap();
        if let OfflineFrame::PayloadTransfer(pt) = f {
            if pt.packet_type == PACKET_TYPE_DATA {
                if let Some((_, data)) = reasm
                    .push(
                        pt.payload_header.as_ref().unwrap(),
                        pt.payload_chunk.as_ref().unwrap(),
                    )
                    .unwrap()
                {
                    if let SharingFrame::Response(r) = SharingFrame::decode(&data).unwrap() {
                        return r.status;
                    }
                }
            }
        }
    }
    panic!("no SharingFrame::Response received");
}

#[test]
fn quickshare_e2e_multi_file_zero_byte_subfolder_and_collision() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let src_dir = tempfile::tempdir().unwrap();
        let dst_dir = tempfile::tempdir().unwrap();

        std::fs::write(dst_dir.path().join("alpha.txt"), b"EXISTING").unwrap();

        let f1 = src_dir.path().join("alpha.txt");
        let f2 = src_dir.path().join("empty.bin");
        let sub = src_dir.path().join("ordner").join("unter");
        std::fs::create_dir_all(&sub).unwrap();
        let f3 = sub.join("nested.dat");
        std::fs::write(&f1, b"hello quickshare").unwrap();
        std::fs::write(&f2, b"").unwrap();
        std::fs::write(&f3, vec![0x5Au8; 600_000]).unwrap();

        let collected = collect_send_files(&[f1, f2, src_dir.path().join("ordner")]).unwrap();
        assert_eq!(collected.items.len(), 3);

        let (client, server) = loopback_pair().await;
        let (_c_tx, c_rx_in) = watch::channel(false);
        let (_s_tx, c_rx_out) = watch::channel(false);

        let storage = FsInboundStorage::new(dst_dir.path().to_path_buf());
        let mut in_cb = AutoDecisionCb {
            decision: Some(InboundDecision::Accept {
                download_dir_override: None,
            }),
            seen_offer: None,
        };
        let mut out_cb = SenderCb {
            pin: None,
            last_progress: 0,
        };

        let (in_res, out_res) = tokio::join!(
            run_inbound_session(
                server,
                InboundConfig::new("t-multi".into(), OS_TYPE_LINUX, SHARING_OS_UNKNOWN),
                storage,
                &mut in_cb,
                c_rx_in
            ),
            run_outbound_session(
                client,
                OutboundConfig::new("AB12".into(), "Sender-PC".into(), OS_TYPE_LINUX, SHARING_OS_UNKNOWN),
                OutboundPlan::Files(collected.items),
                &mut out_cb,
                c_rx_out
            )
        );

        let InboundOutcome::Completed {
            sender_name,
            pin_code,
            saved_paths,
            ..
        } = in_res.unwrap()
        else {
            panic!("expected Completed");
        };
        let OutboundOutcome::Completed {
            pin_code: out_pin, ..
        } = out_res.unwrap()
        else {
            panic!("expected Outbound Completed");
        };

        assert_eq!(sender_name, "Sender-PC");
        assert_eq!(pin_code, out_pin);
        assert_eq!(out_cb.pin.as_deref(), Some(pin_code.as_str()));
        assert_eq!(saved_paths.len(), 3);
        assert_eq!(std::fs::read(dst_dir.path().join("alpha.txt")).unwrap(), b"EXISTING");
        assert_eq!(
            std::fs::read(dst_dir.path().join("alpha (1).txt")).unwrap(),
            b"hello quickshare"
        );
        assert_eq!(std::fs::read(dst_dir.path().join("empty.bin")).unwrap(), b"");
        assert_eq!(
            std::fs::read(dst_dir.path().join("ordner/unter/nested.dat")).unwrap(),
            vec![0x5Au8; 600_000]
        );
    });
}

#[test]
fn quickshare_e2e_text_large_autosave_url_and_wifi() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let dst_dir = tempfile::tempdir().unwrap();

        let large_text = "Zeile mit Umlauten äöü.\n".repeat(400);
        assert!(large_text.len() > MAX_INLINE_TEXT_PREVIEW);
        let (client, server) = loopback_pair().await;
        let (_tx1, rx1) = watch::channel(false);
        let (_tx2, rx2) = watch::channel(false);
        let mut in_cb = AutoDecisionCb {
            decision: Some(InboundDecision::Accept {
                download_dir_override: None,
            }),
            seen_offer: None,
        };
        let mut out_cb = SenderCb {
            pin: None,
            last_progress: 0,
        };
        let (in_res, out_res) = tokio::join!(
            run_inbound_session(
                server,
                InboundConfig::new("t-text".into(), OS_TYPE_LINUX, SHARING_OS_UNKNOWN),
                FsInboundStorage::new(dst_dir.path().to_path_buf()),
                &mut in_cb,
                rx1
            ),
            run_outbound_session(
                client,
                OutboundConfig::new("CD34".into(), "TextPC".into(), OS_TYPE_LINUX, SHARING_OS_UNKNOWN),
                OutboundPlan::Text {
                    text: large_text.clone(),
                    title: Some("Notiz".into()),
                    kind: QsTextKind::Plain,
                },
                &mut out_cb,
                rx2
            )
        );
        out_res.unwrap();
        let InboundOutcome::Completed { received_texts, .. } = in_res.unwrap() else {
            panic!("expected Completed");
        };
        assert_eq!(received_texts.len(), 1);
        assert!(received_texts[0].truncated);
        assert!(received_texts[0].preview.len() <= MAX_INLINE_TEXT_PREVIEW);
        let saved = PathBuf::from(received_texts[0].saved_path.as_ref().unwrap());
        assert_eq!(std::fs::read_to_string(saved).unwrap(), large_text);

        for (url, expect_safe) in [
            ("https://example.org/doc", true),
            ("file:///etc/passwd", false),
        ] {
            let (client, server) = loopback_pair().await;
            let (_tx1, rx1) = watch::channel(false);
            let (_tx2, rx2) = watch::channel(false);
            let mut in_cb = AutoDecisionCb {
                decision: Some(InboundDecision::Accept {
                    download_dir_override: None,
                }),
                seen_offer: None,
            };
            let mut out_cb = SenderCb {
                pin: None,
                last_progress: 0,
            };
            let (in_res, out_res) = tokio::join!(
                run_inbound_session(
                    server,
                    InboundConfig::new("t-url".into(), OS_TYPE_LINUX, SHARING_OS_UNKNOWN),
                    FsInboundStorage::new(dst_dir.path().to_path_buf()),
                    &mut in_cb,
                    rx1
                ),
                run_outbound_session(
                    client,
                    OutboundConfig::new("EF56".into(), "UrlPC".into(), OS_TYPE_LINUX, SHARING_OS_UNKNOWN),
                    OutboundPlan::Text {
                        text: url.into(),
                        title: None,
                        kind: QsTextKind::Url,
                    },
                    &mut out_cb,
                    rx2
                )
            );
            out_res.unwrap();
            let InboundOutcome::Completed { received_texts, .. } = in_res.unwrap() else {
                panic!("expected Completed");
            };
            assert_eq!(received_texts[0].safe_open_url.is_some(), expect_safe);
        }

        let (mut client, server) = loopback_pair().await;
        let (_tx1, rx1) = watch::channel(false);
        let mut in_cb = AutoDecisionCb {
            decision: Some(InboundDecision::Accept {
                download_dir_override: None,
            }),
            seen_offer: None,
        };
        let inbound_task = tokio::spawn(async move {
            run_inbound_session(
                server,
                InboundConfig::new("t-wifi".into(), OS_TYPE_LINUX, SHARING_OS_UNKNOWN),
                FsInboundStorage::new(dst_dir.path().to_path_buf()),
                &mut in_cb,
                rx1,
            )
            .await
        });
        let mut chan = raw_handshake_initiator(&mut client, "WifiPhone").await;
        chan.send_keep_alive(false, 7).await.unwrap();
        chan.send_offline(&OfflineFrame::BandwidthUpgradeNegotiation(
            BandwidthUpgradeNegotiationFrame {
                event_type: BWU_EVENT_UPGRADE_PATH_AVAILABLE,
                medium: Some(MEDIUM_WIFI_LAN),
            },
        ))
        .await
        .unwrap();
        send_paired_key_and_wait_ack(&mut chan).await;
        let wifi_pid = 777i64;
        chan.send_sharing(&SharingFrame::Introduction(IntroductionFrame {
            wifi_credentials_metadata: vec![WifiCredentialsMetadata {
                ssid: "Studio-5G".into(),
                security_type: 2,
                payload_id: wifi_pid,
                id: 1,
            }],
            ..IntroductionFrame::default()
        }))
        .await
        .unwrap();
        assert_eq!(wait_sharing_response(&mut chan).await, RESP_ACCEPT);
        let creds = WifiCredentials {
            password: "MyWifiSecret99".into(),
            hidden_ssid: true,
        };
        chan.send_bytes_payload(wifi_pid, &creds.encode()).await.unwrap();
        let InboundOutcome::Completed { received_wifi, .. } = inbound_task.await.unwrap().unwrap()
        else {
            panic!("expected Completed wifi");
        };
        assert_eq!(received_wifi.len(), 1);
        assert_eq!(received_wifi[0].ssid, "Studio-5G");
        assert_eq!(received_wifi[0].security, QsWifiSecurity::WpaPsk);
        assert_eq!(received_wifi[0].password, "MyWifiSecret99");
        assert!(received_wifi[0].hidden_ssid);
    });
}
