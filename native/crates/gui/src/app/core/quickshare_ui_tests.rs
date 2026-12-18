//! GUI layout-harness and unit tests for Quick Share (zero daemon startup when `background = false`).

use eframe::egui;

use super::quickshare_state::QuickShareUiState;
use crate::app::gui_design_task_capture::Capture;
use crate::app::settings_ui::SettingsPage;
use crate::app::App;
use crate::quickshare::{
    QsBleMode, QsBleStatus, QsDeviceType, QsOfferFile, QsOfferSummary, QsPeer, QsReceivedText,
    QsReceivedWifi, QsSnapshot, QsTextKind, QsTransferDirection, QsTransferRecord, QsTransferState,
    QsVisibility, QsWifiSecurity,
};

#[test]
fn quickshare_ui_state_disables_background_ipc_when_background_false() {
    let mut state = QuickShareUiState::new(false);
    assert!(!state.background_enabled());
    assert!(!state.is_active());
    state.section_expanded = true;
    state.send_dialog.open = true;
    state.drain(true);
    assert!(!state.is_active());
}

#[test]
#[ignore = "egui-Layout-Harness; Suite quickshare-task"]
fn quickshare_gui_settings_banner_send_dialog_and_wifi_masking() {
    assert_eq!(std::env::var("SMART_EXPLORER_GUI_TASK").as_deref(), Ok("1"));
    let mut app = App::new_for_gui_task();
    assert!(!app.quickshare.background_enabled());
    app.show_disclaimer = false;
    app.show_filters = false;
    app.show_summary = false;
    app.show_update_dialog = false;

    app.quickshare.snapshot = QsSnapshot {
        running: true,
        visibility: QsVisibility::Everyone,
        device_name: "Studio-Desktop".into(),
        download_dir: "/tmp/qs-downloads".into(),
        configured_port: Some(42_424),
        bound_port: Some(42_424),
        ble_enabled: true,
        ble_status: QsBleStatus::Active {
            mode: QsBleMode::Notify,
        },
        firewall_note: crate::quickshare::firewall_note(Some(42_424), Some(42_424)),
        discovering: true,
        active_lease_count: 1,
        peers: vec![QsPeer {
            endpoint_id: "PX8P".into(),
            name: "Pixel 8 Pro".into(),
            device_type: QsDeviceType::Phone,
            addresses: vec!["192.168.1.42:40001".parse().unwrap()],
            last_seen_unix: 1_700_000_000,
        }],
        pending_offers: vec![QsOfferSummary {
            offer_id: "in-1".into(),
            sender_name: "Pixel 8 Pro".into(),
            sender_device_type: QsDeviceType::Phone,
            pin_code: "4821".into(),
            received_at_unix: 1_700_000_000,
            expires_at_unix: 1_700_000_060,
            total_bytes: 2_048,
            files: vec![QsOfferFile {
                name: "Urlaub.jpg".into(),
                parent_folder: None,
                size: 2_048,
                mime_type: "image/jpeg".into(),
                file_type: 1,
            }],
            text_title: None,
            text_kind: None,
            wifi_ssid: None,
            wifi_security: None,
        }],
        transfers: vec![
            QsTransferRecord {
                transfer_id: "in-done".into(),
                direction: QsTransferDirection::Incoming,
                peer_name: "Pixel 8 Pro".into(),
                peer_endpoint_id: "PX8P".into(),
                pin_code: Some("1122".into()),
                state: QsTransferState::Completed,
                total_bytes: 64,
                transferred_bytes: 64,
                file_count: 0,
                started_at_unix: 1_700_000_000,
                updated_at_unix: 1_700_000_005,
                saved_paths: Vec::new(),
                received_texts: vec![QsReceivedText {
                    title: Some("Doku".into()),
                    kind: QsTextKind::Url,
                    preview: "https://example.org/qs".into(),
                    truncated: false,
                    saved_path: None,
                    safe_open_url: Some("https://example.org/qs".into()),
                }],
                received_wifi: vec![QsReceivedWifi {
                    ssid: "Studio-Gast".into(),
                    security: QsWifiSecurity::WpaPsk,
                    password: "TopSecretWifiPass99".into(),
                    hidden_ssid: false,
                }],
                skipped_links: Vec::new(),
                note: None,
                error: None,
            },
            QsTransferRecord {
                transfer_id: "out-1".into(),
                direction: QsTransferDirection::Outgoing,
                peer_name: "Pixel 8 Pro".into(),
                peer_endpoint_id: "PX8P".into(),
                pin_code: Some("7319".into()),
                state: QsTransferState::WaitingForAccept,
                total_bytes: 4096,
                transferred_bytes: 0,
                file_count: 1,
                started_at_unix: 1_700_000_010,
                updated_at_unix: 1_700_000_011,
                saved_paths: Vec::new(),
                received_texts: Vec::new(),
                received_wifi: Vec::new(),
                skipped_links: Vec::new(),
                note: None,
                error: None,
            },
        ],
        last_error: None,
    };

    let ctx = egui::Context::default();
    let mut capture = Capture::default();
    let mut run_frames = |app: &mut App| -> String {
        for step in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 800.0),
                )),
                time: Some(step as f64 * 0.2),
                focused: true,
                ..Default::default()
            };
            let out = ctx.run(input, |c| app.update_layout(c));
            capture.record(&out);
        }
        capture
            .labels
            .iter()
            .map(|(t, _, _)| t.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    };

    // 1. Settings closed: global incoming-offer banner still renders PIN 4821 and Urlaub.jpg.
    app.settings.open = false;
    let all_text = run_frames(&mut app);
    assert!(all_text.contains("4821"), "global offer banner must show PIN 4821");
    assert!(all_text.contains("Urlaub.jpg"), "global offer banner must show file name");
    assert!(!all_text.contains("TopSecretWifiPass99"));

    // 2. Settings → Connections → Network + expanded Quick Share: render full panel without
    //    default 400 px window scroll-clipping, with pending_offers cleared so peer & Wi-Fi
    //    labels are proven to come from `ui_share_settings_content` → `ui_quickshare_devices`.
    app.quickshare.snapshot.pending_offers.clear();
    app.open_settings(SettingsPage::Connections);
    app.quickshare.section_expanded = true;
    let _ = run_frames(&mut app);

    let panel_ctx = egui::Context::default();
    let mut panel_capture = Capture::default();
    for step in 0..3 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 2400.0),
            )),
            time: Some(step as f64 * 0.2),
            focused: true,
            ..Default::default()
        };
        let out = panel_ctx.run(input, |c| {
            egui::CentralPanel::default().show(c, |ui| app.ui_share_settings_content(ui));
        });
        panel_capture.record(&out);
    }
    let settings_text = panel_capture
        .labels
        .iter()
        .map(|(t, _, _)| t.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        settings_text.contains("Quick Share (LAN)"),
        "Quick Share section header missing"
    );
    assert!(settings_text.contains("Pixel 8 Pro"), "discovered peer missing");
    assert!(settings_text.contains("42424"), "bound port missing");
    assert!(settings_text.contains("Studio-Gast"), "received Wi-Fi SSID missing");
    assert!(settings_text.contains("••••••••"), "masked Wi-Fi placeholder missing");
    assert!(
        !settings_text.contains("TopSecretWifiPass99"),
        "Wi-Fi password must be masked by default"
    );

    // 3. Send dialog with WaitingForAccept outgoing transfer shows 4-digit Sender-PIN 7319.
    app.settings.open = false;
    app.quickshare.send_dialog.open = true;
    app.quickshare.send_dialog.selected_target = Some("PX8P".into());
    app.quickshare.send_dialog.active_transfer_id = Some("out-1".into());
    let dialog_text = run_frames(&mut app);
    assert!(
        dialog_text.contains("Über Quick Share senden"),
        "send dialog window title missing"
    );
    assert!(dialog_text.contains("7319"), "send dialog must display Sender-PIN 7319");
}
