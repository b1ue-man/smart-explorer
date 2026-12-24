//! Service-level tests for `QuickShareService`: Zero-Idle, real TCP listener
//! binding, lease expiry, `Temporary` visibility expiry without aborting
//! in-flight offers/transfers, and end-to-end send/accept through the service.

use std::time::Duration;

use crate::quickshare::core::types::{
    now_unix_secs, QsSendPayload, QsTransferState, QsVisibility,
};
use crate::quickshare::os::shared::service::QuickShareService;

#[test]
fn quickshare_service_zero_idle_listener_temporary_and_e2e_transfer() {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let dir = tempfile::tempdir().unwrap();
        let recv_dir = dir.path().join("downloads");
        std::fs::create_dir_all(&recv_dir).unwrap();
        let src_file = dir.path().join("greeting.txt");
        std::fs::write(&src_file, b"QuickShare Service E2E").unwrap();

        let settings_path = dir.path().join("quickshare.json");
        let svc = QuickShareService::start_with_settings_path(
            settings_path.clone(),
            "Test-Host".into(),
        )
        .unwrap();

        // Disable BLE in unit test so CI runners without BlueZ/WinRT stay fast & deterministic.
        svc.update_settings(
            None,
            Some(Some(recv_dir.to_string_lossy().into_owned())),
            None,
            Some(false),
        )
        .unwrap();

        // Zero-Idle when Off and no leases
        tokio::time::sleep(Duration::from_millis(150)).await;
        let idle = svc.snapshot();
        assert!(!idle.running);
        assert_eq!(idle.bound_port, None);
        assert!(!idle.discovering);

        // Enable Temporary visibility -> real TCP port bound
        let until = now_unix_secs() + 4;
        svc.set_visibility(QsVisibility::Temporary { until_unix: until })
            .unwrap();
        let mut bound_port = None;
        for _ in 0..30 {
            let s = svc.snapshot();
            if let Some(p) = s.bound_port {
                bound_port = Some(p);
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        let port = bound_port.expect("TCP listener should bind non-zero port");
        assert!(port > 0);

        // Send a file directly to our own bound TCP listener via loopback
        let out_tid = svc
            .send(
                format!("127.0.0.1:{port}"),
                QsSendPayload::Files {
                    paths: vec![src_file.to_string_lossy().into_owned()],
                },
                Some(30),
            )
            .unwrap();

        // Wait for pending offer to appear
        let mut offer_id = None;
        let mut offer_pin = None;
        for _ in 0..40 {
            let s = svc.snapshot();
            if let Some(o) = s.pending_offers.first() {
                offer_id = Some(o.offer_id.clone());
                offer_pin = Some(o.pin_code.clone());
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        let oid = offer_id.expect("incoming offer should be registered");

        // Let Temporary visibility expire WHILE offer is open: offer MUST survive (`B9`)!
        let mut expired = false;
        for _ in 0..60 {
            let s = svc.snapshot();
            if s.visibility == QsVisibility::Off && s.bound_port.is_none() {
                assert_eq!(s.pending_offers.len(), 1);
                expired = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        assert!(expired, "Temporary visibility should expire cleanly");

        // Accept the surviving offer and verify both sides complete
        svc.accept_offer(&oid, None).unwrap();
        let mut done = false;
        for _ in 0..50 {
            let s = svc.snapshot();
            let in_ok = s
                .transfers
                .iter()
                .find(|t| t.transfer_id == oid)
                .is_some_and(|t| t.state == QsTransferState::Completed);
            let out_ok = s
                .transfers
                .iter()
                .find(|t| t.transfer_id == out_tid)
                .is_some_and(|t| t.state == QsTransferState::Completed && t.pin_code == offer_pin);
            if in_ok && out_ok {
                done = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        assert!(done, "Both inbound and outbound transfers should complete");
        assert_eq!(
            std::fs::read(recv_dir.join("greeting.txt")).unwrap(),
            b"QuickShare Service E2E"
        );

        // Discovery lease starts & releases cleanly
        let s1 = svc.renew_discovery_lease("cli-1".into(), 10);
        assert!(s1.discovering);
        let s2 = svc.release_discovery_lease("cli-1");
        assert!(!s2.discovering);

        svc.shutdown().await;
    });
}

#[test]
fn quickshare_settings_preserve_corrupt_file_and_reject_unsaved_visibility() {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    rt.block_on(async {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("quickshare.json");
        std::fs::write(&path, b"{").unwrap();
        let service = QuickShareService::start_with_settings_path(path.clone(), "host".into()).unwrap();
        assert!(service.snapshot().last_error.is_some());
        assert!(service.set_visibility(QsVisibility::Everyone).is_err());
        assert!(service.update_settings(None, None, None, Some(false)).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"{");
        assert_eq!(service.snapshot().visibility, QsVisibility::Off);
        let repaired = crate::quickshare::QuickShareSettings {
            device_name: Some("saved".into()),
            ble_enabled: false,
            ..Default::default()
        };
        repaired.save_to(&path).unwrap();
        service.set_visibility(QsVisibility::Off).unwrap();
        assert_eq!(service.snapshot().device_name, "saved");
        // A directory cannot be replaced by an atomic settings file save.
        std::fs::remove_file(&path).unwrap();
        std::fs::create_dir(&path).unwrap();
        assert!(service.set_visibility(QsVisibility::Everyone).is_err());
        let snap = service.snapshot();
        assert_eq!(snap.visibility, QsVisibility::Off);
        assert!(snap.bound_port.is_none());
        assert!(snap.last_error.is_some());
        service.shutdown().await;
    });
}
