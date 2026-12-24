//! Daemon IPC wire, promotion, `MAX_IPC_LINE` bound and host lifecycle tests for Quick Share.

use super::ipc_protocol_quickshare::{QsSettingPatch, QuickShareIpcReply, QuickShareIpcRequest};
use crate::daemon::ipc_protocol::{IpcRequest, IpcResponse};
use crate::daemon::line::MAX_IPC_LINE;
use crate::quickshare::{
    QsDeviceType, QsOfferFile, QsOfferSummary, QsPeer, QsReceivedText, QsSendPayload, QsSnapshot,
    QsTextKind, QsTransferDirection, QsTransferRecord, QsTransferState, QsVisibility,
    MAX_HISTORY_ENTRIES, MAX_INLINE_TEXT_PREVIEW, MAX_PENDING_OFFERS,
};

#[test]
fn quickshare_ipc_protocol_roundtrip_promotes_and_max_ipc_line_bound() {
    let cases: Vec<(QuickShareIpcRequest, bool, bool)> = vec![
        (QuickShareIpcRequest::Status, false, true),
        (
            QuickShareIpcRequest::SetVisibility {
                visibility: QsVisibility::Temporary {
                    until_unix: 1_900_000_000,
                },
            },
            true,
            false,
        ),
        (
            QuickShareIpcRequest::RenewDiscoveryLease {
                client_id: "gui-1".into(),
                ttl_secs: Some(25),
            },
            true,
            false,
        ),
        (
            QuickShareIpcRequest::ReleaseDiscoveryLease {
                client_id: "gui-1".into(),
            },
            false,
            true,
        ),
        (
            QuickShareIpcRequest::Send {
                target: "AB12".into(),
                payload: QsSendPayload::Url {
                    url: "https://example.org".into(),
                    title: Some("Example".into()),
                },
                timeout_secs: Some(45),
            },
            true,
            false,
        ),
        (
            QuickShareIpcRequest::AcceptOffer {
                offer_id: "in-1".into(),
                download_dir: Some("/tmp/dl".into()),
            },
            true,
            false,
        ),
        (
            QuickShareIpcRequest::RejectOffer {
                offer_id: "in-2".into(),
            },
            true,
            false,
        ),
        (
            QuickShareIpcRequest::CancelTransfer {
                transfer_id: "out-3".into(),
            },
            true,
            true,
        ),
        (
            QuickShareIpcRequest::UpdateSettings {
                device_name: QsSettingPatch::Set("Studio-PC".into()),
                download_dir: QsSettingPatch::Keep,
                listen_port: QsSettingPatch::Clear,
                ble_enabled: Some(false),
            },
            true,
            false,
        ),
    ];

    for (req, expect_promote, expect_obs) in cases {
        assert_eq!(req.promotes_daemon(), expect_promote, "{req:?}");
        assert_eq!(req.is_observation(), expect_obs, "{req:?}");
        let wire_req = IpcRequest::QuickShare {
            token: "tok-123".into(),
            req: req.clone(),
        };
        assert_eq!(wire_req.daemon_token(), Some("tok-123"));
        assert_eq!(
            crate::daemon::drive_modules::run_start_reason::request_promotes(&wire_req),
            expect_promote
        );
        let json = serde_json::to_string(&wire_req).unwrap();
        let decoded: IpcRequest = serde_json::from_str(&json).unwrap();
        match decoded {
            IpcRequest::QuickShare { token, req: got } => {
                assert_eq!(token, "tok-123");
                assert_eq!(got, req);
            }
            _ => panic!("expected IpcRequest::QuickShare"),
        }
    }

    // Worst-case snapshot: 50 transfers with 4 KiB text preview each + 8 offers + 20 peers.
    let mut snap = QsSnapshot {
        running: true,
        visibility: QsVisibility::Everyone,
        device_name: "Desktop-Host".into(),
        download_dir: "/home/user/Downloads".into(),
        configured_port: Some(42424),
        bound_port: Some(42424),
        ble_enabled: true,
        ..Default::default()
    };
    for i in 0..20 {
        snap.peers.push(QsPeer {
            endpoint_id: format!("P{i:03}"),
            name: format!("Pixel {i}"),
            device_type: QsDeviceType::Phone,
            addresses: vec!["192.168.1.20:40000".parse().unwrap()],
            last_seen_unix: 1000 + i as u64,
        });
    }
    for i in 0..MAX_PENDING_OFFERS {
        snap.pending_offers.push(QsOfferSummary {
            offer_id: format!("in-{i}"),
            sender_name: format!("Sender {i}"),
            sender_device_type: QsDeviceType::Phone,
            pin_code: "1234".into(),
            received_at_unix: 1000,
            expires_at_unix: 1060,
            total_bytes: 1024,
            files: vec![QsOfferFile {
                name: "photo.jpg".into(),
                parent_folder: Some("DCIM".into()),
                size: 1024,
                mime_type: "image/jpeg".into(),
                file_type: 1,
            }],
            text_title: None,
            text_kind: None,
            wifi_ssid: None,
            wifi_security: None,
        });
    }
    let max_preview = "x".repeat(MAX_INLINE_TEXT_PREVIEW);
    for i in 0..MAX_HISTORY_ENTRIES {
        snap.transfers.push(QsTransferRecord {
            transfer_id: format!("in-{i}"),
            direction: QsTransferDirection::Incoming,
            peer_name: "Pixel 8 Pro".into(),
            peer_endpoint_id: "PX01".into(),
            pin_code: Some("0429".into()),
            state: QsTransferState::Completed,
            total_bytes: 65_536,
            transferred_bytes: 65_536,
            file_count: 1,
            started_at_unix: 1000,
            updated_at_unix: 1010,
            saved_paths: vec!["/home/user/Downloads/note.txt".into()],
            received_texts: vec![QsReceivedText {
                title: Some("Note".into()),
                kind: QsTextKind::Plain,
                preview: max_preview.clone(),
                truncated: true,
                saved_path: Some("/home/user/Downloads/note.txt".into()),
                safe_open_url: None,
            }],
            received_wifi: Vec::new(),
            skipped_links: Vec::new(),
            note: None,
            error: None,
        });
    }
    let resp = IpcResponse::QuickShare(QuickShareIpcReply::Snapshot(Box::new(snap.clone())));
    let encoded = serde_json::to_string(&resp).unwrap();
    assert!(
        encoded.len() < MAX_IPC_LINE / 4,
        "worst-case snapshot ({} B) must stay far below MAX_IPC_LINE ({MAX_IPC_LINE} B)",
        encoded.len()
    );
    let roundtrip: IpcResponse = serde_json::from_str(&encoded).unwrap();
    match roundtrip {
        IpcResponse::QuickShare(QuickShareIpcReply::Snapshot(got)) => assert_eq!(*got, snap),
        other => panic!("unexpected roundtrip reply: {other:?}"),
    }
}

#[cfg(any(windows, target_os = "linux"))]
#[test]
fn quickshare_host_zero_idle_independent_tick_and_shutdown() {
    use super::ipc_host_quickshare::QuickShareHost;
    use crate::quickshare::{QuickShareSettings, SETTINGS_FILE_NAME};

    let dir = tempfile::tempdir().unwrap();
    let cfg_path = dir.path().join(SETTINGS_FILE_NAME);
    let mut host = QuickShareHost::with_settings_path(cfg_path.clone(), "Host-Test".into());

    // Default Off: tick stays completely zero-idle (no Tokio runtime or socket).
    host.tick();
    assert!(!host.is_running());

    let reply = host.handle(QuickShareIpcRequest::Status).unwrap();
    let QuickShareIpcReply::Snapshot(snap) = reply else {
        panic!("expected Snapshot");
    };
    assert!(!snap.running);
    assert_eq!(snap.visibility, QsVisibility::Off);
    assert_eq!(snap.device_name, "Host-Test");
    assert!(!host.is_running());

    // Offline settings update persists listen_port and Clear resets it without booting runtime.
    let reply = host
        .handle(QuickShareIpcRequest::UpdateSettings {
            device_name: QsSettingPatch::Set("Renamed-PC".into()),
            download_dir: QsSettingPatch::Keep,
            listen_port: QsSettingPatch::Set(42_424),
            ble_enabled: Some(false),
        })
        .unwrap();
    let QuickShareIpcReply::Snapshot(snap) = reply else {
        panic!("expected Snapshot");
    };
    assert_eq!(snap.device_name, "Renamed-PC");
    assert_eq!(snap.configured_port, Some(42_424));
    assert!(!snap.ble_enabled);
    assert!(!host.is_running());

    let reply = host
        .handle(QuickShareIpcRequest::UpdateSettings {
            device_name: QsSettingPatch::Keep,
            download_dir: QsSettingPatch::Keep,
            listen_port: QsSettingPatch::Clear,
            ble_enabled: None,
        })
        .unwrap();
    let QuickShareIpcReply::Snapshot(snap) = reply else {
        panic!("expected Snapshot");
    };
    assert_eq!(snap.configured_port, None);
    assert!(!host.is_running());

    // Persisted active visibility starts Quick Share on tick() independently of Iroh Share.
    let mut s = QuickShareSettings::load_from(&cfg_path).unwrap();
    s.visibility = QsVisibility::Everyone;
    s.save_to(&cfg_path).unwrap();
    host.tick();
    assert!(host.is_running());

    // Wait briefly for actor reconcile to bind TCP port.
    let mut bound = None;
    for _ in 0..40 {
        if let QuickShareIpcReply::Snapshot(snap) = host.handle(QuickShareIpcRequest::Status).unwrap()
        {
            if snap.bound_port.is_some() {
                bound = snap.bound_port;
                break;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(bound.is_some(), "listener must bind after active-visibility tick");

    let _ = host
        .handle(QuickShareIpcRequest::RenewDiscoveryLease {
            client_id: "test-cli".into(),
            ttl_secs: Some(20),
        })
        .unwrap();
    let _ = host
        .handle(QuickShareIpcRequest::ReleaseDiscoveryLease {
            client_id: "test-cli".into(),
        })
        .unwrap();

    host.shutdown();
    assert!(!host.is_running());
}

#[cfg(any(windows, target_os = "linux"))]
#[test]
fn quickshare_host_preserves_corrupt_settings_file_on_cold_writes() {
    use super::ipc_host_quickshare::QuickShareHost;
    use crate::quickshare::SETTINGS_FILE_NAME;

    let dir = tempfile::tempdir().unwrap();
    let cfg_path = dir.path().join(SETTINGS_FILE_NAME);
    let corrupt = b"{ \"device_name\": \"Important-Custom-Config\", broken_json ";
    std::fs::write(&cfg_path, corrupt).unwrap();

    let mut host = QuickShareHost::with_settings_path(cfg_path.clone(), "Fallback-PC".into());

    for req in [
        QuickShareIpcRequest::SetVisibility {
            visibility: QsVisibility::Everyone,
        },
        QuickShareIpcRequest::SetVisibility {
            visibility: QsVisibility::Off,
        },
        QuickShareIpcRequest::RenewDiscoveryLease {
            client_id: "gui-1".into(),
            ttl_secs: Some(15),
        },
        QuickShareIpcRequest::UpdateSettings {
            device_name: QsSettingPatch::Set("Overwrite-Attempt".into()),
            download_dir: QsSettingPatch::Keep,
            listen_port: QsSettingPatch::Keep,
            ble_enabled: None,
        },
    ] {
        assert!(
            host.handle(req.clone()).is_err(),
            "corrupt settings file must fail closed on {req:?}"
        );
        assert!(!host.is_running());
        assert_eq!(
            std::fs::read(&cfg_path).unwrap(),
            corrupt,
            "corrupt settings file must not be overwritten with defaults on {req:?}"
        );
    }

    let QuickShareIpcReply::Snapshot(snap) = host.handle(QuickShareIpcRequest::Status).unwrap()
    else {
        panic!("expected Snapshot");
    };
    assert!(!snap.running);
    assert!(
        snap.last_error.is_some(),
        "offline snapshot must surface settings parse error"
    );
}
