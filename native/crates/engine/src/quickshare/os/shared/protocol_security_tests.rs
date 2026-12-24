//! Loopback TCP end-to-end security, rejection, cancellation, shrunk-file,
//! empty-folder, space-check, and forged-header tests for Quick Share.

use std::path::PathBuf;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::sync::{oneshot, watch};

use crate::quickshare::core::frame_io::{write_raw_frame, EncryptedChannel};
use crate::quickshare::core::inbound::{
    run_inbound_session, InboundCallbacks, InboundConfig, InboundDecision, InboundFileSink,
    InboundOutcome, InboundStorage,
};
use crate::quickshare::core::outbound::{
    run_outbound_session, OutboundConfig, OutboundFileItem, OutboundOutcome, OutboundPlan,
    OutboundSource,
};
use crate::quickshare::core::proto_offline::{OfflineFrame, OS_TYPE_LINUX};
use crate::quickshare::core::proto_payload::{
    PayloadChunk, PayloadHeader, PayloadTransferFrame, CHUNK_FLAG_LAST_CHUNK, PACKET_TYPE_DATA,
    PAYLOAD_TYPE_FILE,
};
use crate::quickshare::core::proto_sharing::{
    FileMetadata, IntroductionFrame, SharingFrame, FILE_TYPE_DOCUMENT, RESP_ACCEPT,
    RESP_NOT_ENOUGH_SPACE, RESP_UNSUPPORTED_ATTACHMENT_TYPE, SHARING_OS_UNKNOWN,
};
use crate::quickshare::core::types::{QsOfferSummary, QsTextKind};
use crate::quickshare::core::ukey2::{Ukey2Initiator, Ukey2Responder};
use crate::quickshare::os::shared::staging::{
    collect_send_files, find_safe_existing_ancestor, FsInboundStorage,
};

use super::protocol_tests::{
    loopback_pair, raw_handshake_initiator, send_paired_key_and_wait_ack, wait_sharing_response,
    AutoDecisionCb, SenderCb,
};

#[test]
fn quickshare_e2e_reject_cancel_cleanup_shrunk_and_empty_folder() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let dir = tempfile::tempdir().unwrap();
        let empty_dir = dir.path().join("leer");
        std::fs::create_dir_all(&empty_dir).unwrap();
        assert!(collect_send_files(&[empty_dir]).is_err());

        let (client, server) = loopback_pair().await;
        let (_tx1, rx1) = watch::channel(false);
        let (_tx2, rx2) = watch::channel(false);
        let mut in_cb = AutoDecisionCb {
            decision: Some(InboundDecision::Reject),
            seen_offer: None,
        };
        let mut out_cb = SenderCb {
            pin: None,
            last_progress: 0,
        };
        let (in_res, out_res) = tokio::join!(
            run_inbound_session(
                server,
                InboundConfig::new("t-rej".into(), OS_TYPE_LINUX, SHARING_OS_UNKNOWN),
                FsInboundStorage::new(dir.path().to_path_buf()),
                &mut in_cb,
                rx1
            ),
            run_outbound_session(
                client,
                OutboundConfig::new("GH78".into(), "RejPC".into(), OS_TYPE_LINUX, SHARING_OS_UNKNOWN),
                OutboundPlan::Text {
                    text: "no thanks".into(),
                    title: None,
                    kind: QsTextKind::Plain,
                },
                &mut out_cb,
                rx2
            )
        );
        assert!(matches!(in_res.unwrap(), InboundOutcome::Rejected { .. }));
        assert!(matches!(out_res.unwrap(), OutboundOutcome::Rejected { .. }));

        // Shrunk source file mid-transfer emits PAYLOAD_CANCELED & cleans up all `.part` files
        let dst = tempfile::tempdir().unwrap();
        let src_file = dir.path().join("shrink.bin");
        std::fs::write(&src_file, b"short").unwrap();
        let fake_item = OutboundFileItem {
            source: OutboundSource::Path(src_file),
            name: "shrink.bin".into(),
            parent_folder: None,
            size: 100,
            file_type: FILE_TYPE_DOCUMENT,
            mime_type: "application/octet-stream".into(),
        };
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
                InboundConfig::new("t-shrink".into(), OS_TYPE_LINUX, SHARING_OS_UNKNOWN),
                FsInboundStorage::new(dst.path().to_path_buf()),
                &mut in_cb,
                rx1
            ),
            run_outbound_session(
                client,
                OutboundConfig::new("IJ90".into(), "ShrinkPC".into(), OS_TYPE_LINUX, SHARING_OS_UNKNOWN),
                OutboundPlan::Files(vec![fake_item]),
                &mut out_cb,
                rx2
            )
        );
        assert!(out_res.is_err());
        assert!(matches!(in_res.unwrap(), InboundOutcome::Cancelled { .. }));
        let leftovers: Vec<_> = std::fs::read_dir(dst.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .collect();
        assert!(leftovers.is_empty());
    });
}

#[test]
fn quickshare_e2e_protocol_security_and_status_responses() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let dst = tempfile::tempdir().unwrap();

        // 1. App-only IntroductionFrame -> RESP_UNSUPPORTED_ATTACHMENT_TYPE
        let (mut client, server) = loopback_pair().await;
        let (_tx1, rx1) = watch::channel(false);
        let mut in_cb = AutoDecisionCb {
            decision: Some(InboundDecision::Reject),
            seen_offer: None,
        };
        let dst_p = dst.path().to_path_buf();
        let in_task = tokio::spawn(async move {
            run_inbound_session(
                server,
                InboundConfig::new("t-unsup".into(), OS_TYPE_LINUX, SHARING_OS_UNKNOWN),
                FsInboundStorage::new(dst_p),
                &mut in_cb,
                rx1,
            )
            .await
        });
        let mut chan = raw_handshake_initiator(&mut client, "AppPhone").await;
        send_paired_key_and_wait_ack(&mut chan).await;
        chan.send_sharing(&SharingFrame::Introduction(IntroductionFrame {
            unsupported_app_count: 1,
            ..IntroductionFrame::default()
        }))
        .await
        .unwrap();
        assert_eq!(
            wait_sharing_response(&mut chan).await,
            RESP_UNSUPPORTED_ATTACHMENT_TYPE
        );
        assert!(in_task.await.unwrap().is_err());

        // 2. Only the volume selected at Accept can reject for lack of space.
        struct TinyStorage(Option<FsInboundStorage>);
        impl InboundStorage for TinyStorage {
            fn set_download_dir(&mut self, dir: PathBuf) {
                self.0 = Some(FsInboundStorage::new(dir));
            }
            fn available_space(&self) -> Option<u64> {
                Some(if self.0.is_some() { 1024 } else { 10 })
            }
            fn open_file_sink(
                &self, tid: &str, pid: i64, parts: &[String], name: &str, size: u64,
            ) -> Result<Box<dyn InboundFileSink>, String> {
                self.0.as_ref().unwrap().open_file_sink(tid, pid, parts, name, size)
            }
            fn save_text_file(
                &self, _: &str, _: i64, _: Option<&str>, _: &str,
            ) -> Result<PathBuf, String> {
                Err("unreachable".into())
            }
        }
        let target = dst.path().join("chosen");
        for use_override in [false, true] {
            let (mut client, server) = loopback_pair().await;
            let (_tx1, rx1) = watch::channel(false);
            let mut in_cb = AutoDecisionCb {
                decision: Some(InboundDecision::Accept {
                    download_dir_override: use_override.then(|| target.clone()),
                }),
                seen_offer: None,
            };
            let in_task = tokio::spawn(async move {
                let result = run_inbound_session(
                    server,
                    InboundConfig::new("t-space".into(), OS_TYPE_LINUX, SHARING_OS_UNKNOWN),
                    TinyStorage(None),
                    &mut in_cb,
                    rx1,
                ).await;
                assert!(in_cb.seen_offer.is_some(), "offer must precede disk rejection");
                result
            });
            let mut chan = raw_handshake_initiator(&mut client, "BigPhone").await;
            send_paired_key_and_wait_ack(&mut chan).await;
            chan.send_sharing(&SharingFrame::Introduction(IntroductionFrame {
                file_metadata: vec![FileMetadata {
                    name: "big.bin".into(),
                    file_type: FILE_TYPE_DOCUMENT,
                    payload_id: 55,
                    size: 1024,
                    mime_type: "application/octet-stream".into(),
                    id: 1,
                    parent_folder: None,
                }],
                ..IntroductionFrame::default()
            })).await.unwrap();
            let response = wait_sharing_response(&mut chan).await;
            if !use_override {
                assert_eq!(response, RESP_NOT_ENOUGH_SPACE);
                assert!(in_task.await.unwrap().is_err());
                assert!(!target.exists());
                continue;
            }
            assert_eq!(response, RESP_ACCEPT);
            chan.send_offline(&OfflineFrame::PayloadTransfer(PayloadTransferFrame {
                packet_type: PACKET_TYPE_DATA,
                payload_header: Some(PayloadHeader {
                    id: 55, payload_type: PAYLOAD_TYPE_FILE, total_size: 1024,
                    is_sensitive: false, file_name: None, parent_folder: None,
                }),
                payload_chunk: Some(PayloadChunk {
                    flags: CHUNK_FLAG_LAST_CHUNK, offset: 0, body: vec![7; 1024],
                }),
                control_message: None,
            })).await.unwrap();
            assert!(matches!(in_task.await.unwrap().unwrap(), InboundOutcome::Completed { .. }));
            assert_eq!(std::fs::read(target.join("big.bin")).unwrap(), vec![7; 1024]);
        }

        // 3. Forged PayloadHeader.file_name/parent_folder ignored & unknown payload_id rejected
        let (mut client, server) = loopback_pair().await;
        let (_tx1, rx1) = watch::channel(false);
        let mut in_cb = AutoDecisionCb {
            decision: Some(InboundDecision::Accept {
                download_dir_override: None,
            }),
            seen_offer: None,
        };
        let dst_p = dst.path().to_path_buf();
        let in_task = tokio::spawn(async move {
            run_inbound_session(
                server,
                InboundConfig::new("t-forge".into(), OS_TYPE_LINUX, SHARING_OS_UNKNOWN),
                FsInboundStorage::new(dst_p),
                &mut in_cb,
                rx1,
            )
            .await
        });
        let mut chan = raw_handshake_initiator(&mut client, "EvilPhone").await;
        send_paired_key_and_wait_ack(&mut chan).await;
        chan.send_sharing(&SharingFrame::Introduction(IntroductionFrame {
            file_metadata: vec![FileMetadata {
                name: "safe.txt".into(),
                file_type: FILE_TYPE_DOCUMENT,
                payload_id: 88,
                size: 4,
                mime_type: "text/plain".into(),
                id: 1,
                parent_folder: None,
            }],
            ..IntroductionFrame::default()
        }))
        .await
        .unwrap();
        assert_eq!(wait_sharing_response(&mut chan).await, RESP_ACCEPT);
        chan.send_offline(&OfflineFrame::PayloadTransfer(PayloadTransferFrame {
            packet_type: PACKET_TYPE_DATA,
            payload_header: Some(PayloadHeader {
                id: 999,
                payload_type: PAYLOAD_TYPE_FILE,
                total_size: 4,
                is_sensitive: false,
                file_name: Some("../../pwned.txt".into()),
                parent_folder: Some("../../".into()),
            }),
            payload_chunk: Some(PayloadChunk {
                flags: CHUNK_FLAG_LAST_CHUNK,
                offset: 0,
                body: b"evil".to_vec(),
            }),
            control_message: None,
        }))
        .await
        .unwrap();
        assert!(in_task.await.unwrap().is_err());

        // 4. U1: Tampered HMAC/ciphertext frame during open offer-consent phase aborts immediately
        struct PendingDecisionCb {
            held_tx: Option<oneshot::Sender<InboundDecision>>,
            ready_tx: Option<oneshot::Sender<()>>,
        }
        impl InboundCallbacks for PendingDecisionCb {
            fn on_offer(&mut self, _offer: QsOfferSummary) -> oneshot::Receiver<InboundDecision> {
                let (tx, rx) = oneshot::channel();
                self.held_tx = Some(tx);
                if let Some(ready) = self.ready_tx.take() {
                    let _ = ready.send(());
                }
                rx
            }
            fn on_progress(&mut self, _transferred: u64, _total: u64) {}
        }
        let (mut client, server) = loopback_pair().await;
        let (_tx1, rx1) = watch::channel(false);
        let (ready_tx, ready_rx) = oneshot::channel();
        let mut pending_cb = PendingDecisionCb {
            held_tx: None,
            ready_tx: Some(ready_tx),
        };
        let dst_p = dst.path().to_path_buf();
        let in_task = tokio::spawn(async move {
            run_inbound_session(
                server,
                InboundConfig::new("t-tamper-wait".into(), OS_TYPE_LINUX, SHARING_OS_UNKNOWN),
                FsInboundStorage::new(dst_p),
                &mut pending_cb,
                rx1,
            )
            .await
        });
        {
            let mut chan = raw_handshake_initiator(&mut client, "TamperPhone").await;
            send_paired_key_and_wait_ack(&mut chan).await;
            chan.send_sharing(&SharingFrame::Introduction(IntroductionFrame {
                file_metadata: vec![FileMetadata {
                    name: "wait.txt".into(),
                    file_type: FILE_TYPE_DOCUMENT,
                    payload_id: 42,
                    size: 4,
                    mime_type: "text/plain".into(),
                    id: 1,
                    parent_folder: None,
                }],
                ..IntroductionFrame::default()
            }))
            .await
            .unwrap();
        }
        ready_rx.await.unwrap();
        // Inject raw corrupted SecureMessage bytes while receiver waits on consent.
        write_raw_frame(&mut client, &[0xDE, 0xAD, 0xBE, 0xEF, 0x01, 0x02], Duration::from_secs(2))
            .await
            .unwrap();
        let res = tokio::time::timeout(Duration::from_secs(3), in_task)
            .await
            .expect("tampered frame must terminate wait immediately, never spin 60s")
            .unwrap();
        assert!(res.is_err(), "tampered frame during open offer must fail session");

        // 5. U1: Hard ConnectionReset socket error in recv_offline_poll fails immediately (no spin)
        struct ResetStream;
        impl AsyncRead for ResetStream {
            fn poll_read(
                self: Pin<&mut Self>,
                _cx: &mut Context<'_>,
                _buf: &mut ReadBuf<'_>,
            ) -> Poll<std::io::Result<()>> {
                Poll::Ready(Err(std::io::Error::new(
                    std::io::ErrorKind::ConnectionReset,
                    "simulated connection reset",
                )))
            }
        }
        impl AsyncWrite for ResetStream {
            fn poll_write(
                self: Pin<&mut Self>,
                _cx: &mut Context<'_>,
                buf: &[u8],
            ) -> Poll<std::io::Result<usize>> {
                Poll::Ready(Ok(buf.len()))
            }
            fn poll_flush(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
                Poll::Ready(Ok(()))
            }
            fn poll_shutdown(
                self: Pin<&mut Self>,
                _cx: &mut Context<'_>,
            ) -> Poll<std::io::Result<()>> {
                Poll::Ready(Ok(()))
            }
        }
        let (init, m1) = Ukey2Initiator::start().unwrap();
        let (_resp, m2) = Ukey2Responder::handle_client_init(&m1).unwrap();
        let (_m3, ukey) = init.handle_server_init(&m2).unwrap();
        let mut reset_chan = EncryptedChannel::new(ResetStream, ukey.context, Duration::from_secs(5));
        let poll_err = reset_chan
            .recv_offline_poll(Duration::from_secs(10))
            .await
            .expect_err("ConnectionReset must return Err, never IdleTimeout");
        assert!(poll_err.contains("simulated connection reset"));

        // 6. U3: FsInboundStorage::available_space never creates missing directories before Accept
        let uncreated_root = dst.path().join("not-created-before-consent");
        let uncreated_leaf = uncreated_root.join("nested");
        assert_eq!(
            find_safe_existing_ancestor(&uncreated_leaf).as_deref(),
            Some(dst.path())
        );
        let storage_ro = FsInboundStorage::new(uncreated_leaf.clone());
        assert!(storage_ro.available_space().is_some_and(|b| b > 0));
        assert!(!uncreated_root.exists(), "available_space must not create download_dir");

        let (client, server) = loopback_pair().await;
        let (_tx1, rx1) = watch::channel(false);
        let (_tx2, rx2) = watch::channel(false);
        let mut in_cb = AutoDecisionCb {
            decision: Some(InboundDecision::Reject),
            seen_offer: None,
        };
        let mut out_cb = SenderCb {
            pin: None,
            last_progress: 0,
        };
        let (in_res, _out_res) = tokio::join!(
            run_inbound_session(
                server,
                InboundConfig::new("t-ro-dir".into(), OS_TYPE_LINUX, SHARING_OS_UNKNOWN),
                FsInboundStorage::new(uncreated_leaf.clone()),
                &mut in_cb,
                rx1
            ),
            run_outbound_session(
                client,
                OutboundConfig::new("RO01".into(), "RoPC".into(), OS_TYPE_LINUX, SHARING_OS_UNKNOWN),
                OutboundPlan::Text {
                    text: "reject me".into(),
                    title: None,
                    kind: QsTextKind::Plain,
                },
                &mut out_cb,
                rx2
            )
        );
        assert!(matches!(in_res.unwrap(), InboundOutcome::Rejected { .. }));
        assert!(
            !uncreated_root.exists(),
            "rejected offer must leave missing download_dir untouched on disk"
        );
    });
}
