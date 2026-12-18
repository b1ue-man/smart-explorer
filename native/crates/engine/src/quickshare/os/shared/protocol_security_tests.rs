//! Loopback TCP end-to-end security, rejection, cancellation, shrunk-file,
//! empty-folder, space-check, and forged-header tests for Quick Share.

use std::path::PathBuf;
use tokio::sync::watch;

use crate::quickshare::core::inbound::{
    run_inbound_session, InboundConfig, InboundDecision, InboundFileSink, InboundOutcome,
    InboundStorage,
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
use crate::quickshare::core::types::QsTextKind;
use crate::quickshare::os::shared::staging::{collect_send_files, FsInboundStorage};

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

        // 2. NOT_ENOUGH_SPACE
        struct TinyStorage;
        impl InboundStorage for TinyStorage {
            fn set_download_dir(&mut self, _dir: PathBuf) {}
            fn available_space(&self) -> Option<u64> {
                Some(10)
            }
            fn open_file_sink(
                &self,
                _: &str,
                _: i64,
                _: &[String],
                _: &str,
                _: u64,
            ) -> Result<Box<dyn InboundFileSink>, String> {
                Err("unreachable".into())
            }
            fn save_text_file(
                &self,
                _: &str,
                _: i64,
                _: Option<&str>,
                _: &str,
            ) -> Result<PathBuf, String> {
                Err("unreachable".into())
            }
        }
        let (mut client, server) = loopback_pair().await;
        let (_tx1, rx1) = watch::channel(false);
        let mut in_cb = AutoDecisionCb {
            decision: Some(InboundDecision::Reject),
            seen_offer: None,
        };
        let in_task = tokio::spawn(async move {
            run_inbound_session(
                server,
                InboundConfig::new("t-space".into(), OS_TYPE_LINUX, SHARING_OS_UNKNOWN),
                TinyStorage,
                &mut in_cb,
                rx1,
            )
            .await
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
        }))
        .await
        .unwrap();
        assert_eq!(wait_sharing_response(&mut chan).await, RESP_NOT_ENOUGH_SPACE);
        assert!(in_task.await.unwrap().is_err());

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
    });
}
