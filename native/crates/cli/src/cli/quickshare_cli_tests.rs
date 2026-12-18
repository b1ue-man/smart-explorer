//! CLI parsing, validation, exit-code, output formatting, completion & MCP catalog tests for Quick Share.

use clap::{CommandFactory, Parser};

use super::quickshare_args::{
    build_send_payload_in, parse_port_arg, resolve_cli_local_path_in, validate_visibility_args,
    VisibilityMode,
};
use super::quickshare_output::{
    exit_code_for_transfer_state, format_config_text, format_devices_text, format_offers_text,
    format_status_text, format_transfers_text, EXIT_ERROR, EXIT_OK, EXIT_REJECTED_OR_CANCELLED,
};
use super::Cli;
use crate::daemon::QsSettingPatch;
use crate::quickshare::{
    QsBleMode, QsBleStatus, QsDeviceType, QsOfferFile, QsOfferSummary, QsPeer, QsReceivedText,
    QsReceivedWifi, QsSendPayload, QsSnapshot, QsTextKind, QsTransferDirection, QsTransferRecord,
    QsTransferState, QsVisibility, QsWifiSecurity,
};

#[test]
fn quickshare_cli_parses_all_subcommands_alias_and_validates_inputs() {
    let valid_invocations: &[&[&str]] = &[
        &["se", "quickshare", "status", "--json"],
        &["se", "qs", "status"],
        &["se", "quickshare", "visibility", "off"],
        &["se", "quickshare", "visibility", "everyone", "--json"],
        &[
            "se",
            "quickshare",
            "visibility",
            "temporary",
            "--minutes",
            "15",
        ],
        &["se", "quickshare", "devices", "--timeout", "10", "--json"],
        &["se", "quickshare", "send", "PX8P", "/tmp/a.txt", "/tmp/b.txt"],
        &[
            "se",
            "quickshare",
            "send",
            "Pixel 8 Pro",
            "--text",
            "Hallo",
            "--title",
            "Notiz",
            "--no-wait",
            "--json",
        ],
        &[
            "se",
            "quickshare",
            "send",
            "PX8P",
            "--url",
            "https://example.org",
            "--timeout",
            "45",
        ],
        &["se", "quickshare", "offers", "--json"],
        &[
            "se",
            "quickshare",
            "accept",
            "in-1",
            "--dir",
            "/tmp/dl",
            "--wait",
            "--json",
        ],
        &["se", "quickshare", "reject", "in-2"],
        &["se", "quickshare", "cancel", "out-3", "--json"],
        &["se", "quickshare", "transfers", "--all", "--json"],
        &[
            "se",
            "quickshare",
            "config",
            "--device-name",
            "Studio-PC",
            "--download-dir",
            "/tmp/dl",
            "--port",
            "42424",
            "--ble",
            "off",
            "--json",
        ],
        &["se", "qs", "config", "--port", "auto", "--ble", "on"],
    ];
    for argv in valid_invocations {
        assert!(
            Cli::try_parse_from(*argv).is_ok(),
            "failed to parse valid command: {argv:?}"
        );
    }

    // Mutually exclusive send payload arguments must fail clap parsing.
    assert!(Cli::try_parse_from([
        "se",
        "quickshare",
        "send",
        "PX8P",
        "/tmp/a.txt",
        "--text",
        "hi"
    ])
    .is_err());
    assert!(Cli::try_parse_from([
        "se",
        "quickshare",
        "send",
        "PX8P",
        "--text",
        "hi",
        "--url",
        "https://example.org"
    ])
    .is_err());

    // Port validation (`1024..=65535` or `auto`).
    assert_eq!(parse_port_arg("auto").unwrap(), QsSettingPatch::Clear);
    assert_eq!(parse_port_arg("42424").unwrap(), QsSettingPatch::Set(42424));
    assert!(parse_port_arg("80").is_err());
    assert!(parse_port_arg("notaport").is_err());

    // Visibility minutes validation (`1..=1440`).
    assert_eq!(
        validate_visibility_args(VisibilityMode::Temporary, 10, 1_000).unwrap(),
        QsVisibility::Temporary { until_unix: 1_600 }
    );
    assert!(validate_visibility_args(VisibilityMode::Temporary, 0, 1_000).is_err());
    assert!(validate_visibility_args(VisibilityMode::Temporary, 1_441, 1_000).is_err());

    // Send payload validation (missing payload, unsafe URL, relative path resolution U2).
    let fake_cwd = std::path::Path::new(if cfg!(windows) {
        r"C:\Users\tester\proj"
    } else {
        "/home/tester/proj"
    });
    assert!(build_send_payload_in(Vec::new(), None, None, None, fake_cwd).is_err());
    assert!(build_send_payload_in(
        Vec::new(),
        None,
        Some("file:///etc/passwd".into()),
        None,
        fake_cwd
    )
    .is_err());
    assert!(resolve_cli_local_path_in("   ", fake_cwd).is_err());
    assert!(resolve_cli_local_path_in("bad\0path", fake_cwd).is_err());
    let resolved_rel = resolve_cli_local_path_in("sub/bericht.pdf", fake_cwd).unwrap();
    assert_eq!(
        std::path::PathBuf::from(&resolved_rel),
        fake_cwd.join("sub/bericht.pdf")
    );
    let abs_sample = if cfg!(windows) {
        r"C:\abs\doc.txt"
    } else {
        "/abs/doc.txt"
    };
    assert_eq!(
        resolve_cli_local_path_in(abs_sample, fake_cwd).unwrap(),
        abs_sample
    );
    assert_eq!(
        build_send_payload_in(vec!["sub/bericht.pdf".into()], None, None, None, fake_cwd).unwrap(),
        QsSendPayload::Files {
            paths: vec![resolved_rel],
        }
    );
    assert_eq!(
        build_send_payload_in(
            Vec::new(),
            None,
            Some("https://example.org/doc".into()),
            Some("Doc".into()),
            fake_cwd
        )
        .unwrap(),
        QsSendPayload::Url {
            url: "https://example.org/doc".into(),
            title: Some("Doc".into()),
        }
    );

    // Exact exit code contract: 0 Completed, 1 Failed, 3 Rejected/Cancelled/TimedOut.
    assert_eq!(exit_code_for_transfer_state(QsTransferState::Completed), EXIT_OK);
    assert_eq!(exit_code_for_transfer_state(QsTransferState::Failed), EXIT_ERROR);
    assert_eq!(
        exit_code_for_transfer_state(QsTransferState::Rejected),
        EXIT_REJECTED_OR_CANCELLED
    );
    assert_eq!(
        exit_code_for_transfer_state(QsTransferState::Cancelled),
        EXIT_REJECTED_OR_CANCELLED
    );
    assert_eq!(
        exit_code_for_transfer_state(QsTransferState::TimedOut),
        EXIT_REJECTED_OR_CANCELLED
    );
}

#[test]
fn quickshare_cli_output_formatting_completions_and_mcp_catalog_guard() {
    let snap = QsSnapshot {
        running: true,
        visibility: QsVisibility::Everyone,
        device_name: "Studio-PC".into(),
        download_dir: "/tmp/qs".into(),
        configured_port: Some(42_424),
        bound_port: Some(42_424),
        ble_enabled: true,
        ble_status: QsBleStatus::Active {
            mode: QsBleMode::Notify,
        },
        firewall_note: "Hinweis-Firewall".into(),
        discovering: false,
        active_lease_count: 0,
        peers: vec![QsPeer {
            endpoint_id: "PX8P".into(),
            name: "Pixel 8 Pro".into(),
            device_type: QsDeviceType::Phone,
            addresses: vec!["192.168.1.42:40001".parse().unwrap()],
            last_seen_unix: 1000,
        }],
        pending_offers: vec![QsOfferSummary {
            offer_id: "in-1".into(),
            sender_name: "Pixel 8 Pro".into(),
            sender_device_type: QsDeviceType::Phone,
            pin_code: "4821".into(),
            received_at_unix: 1000,
            expires_at_unix: 1060,
            total_bytes: 1024,
            files: vec![QsOfferFile {
                name: "foto.jpg".into(),
                parent_folder: None,
                size: 1024,
                mime_type: "image/jpeg".into(),
                file_type: 1,
            }],
            text_title: None,
            text_kind: None,
            wifi_ssid: None,
            wifi_security: None,
        }],
        transfers: vec![QsTransferRecord {
            transfer_id: "in-2".into(),
            direction: QsTransferDirection::Incoming,
            peer_name: "Pixel 8 Pro".into(),
            peer_endpoint_id: "PX8P".into(),
            pin_code: Some("9102".into()),
            state: QsTransferState::Completed,
            total_bytes: 32,
            transferred_bytes: 32,
            file_count: 0,
            started_at_unix: 1000,
            updated_at_unix: 1002,
            saved_paths: Vec::new(),
            received_texts: vec![QsReceivedText {
                title: None,
                kind: QsTextKind::Plain,
                preview: "Hallo Welt".into(),
                truncated: false,
                saved_path: None,
                safe_open_url: None,
            }],
            received_wifi: vec![QsReceivedWifi {
                ssid: "Studio-WiFi".into(),
                security: QsWifiSecurity::WpaPsk,
                password: "NeverPrintRawWifiSecret".into(),
                hidden_ssid: false,
            }],
            skipped_links: Vec::new(),
            note: None,
            error: None,
        }],
        last_error: None,
    };

    let status_txt = format_status_text(&snap, 1000);
    assert!(status_txt.contains("42424"));
    assert!(status_txt.contains("Hinweis-Firewall"));
    assert!(format_devices_text(&snap.peers).contains("PX8P\tPixel 8 Pro"));
    assert!(format_offers_text(&snap.pending_offers).contains("PIN 4821"));
    assert!(format_config_text(&snap).contains("42424"));

    // Plain-text transfer output must NEVER leak raw Wi-Fi passwords.
    let transfers_txt = format_transfers_text(&snap.transfers, true);
    assert!(transfers_txt.contains("Studio-WiFi"));
    assert!(!transfers_txt.contains("NeverPrintRawWifiSecret"));

    // Dynamic completions discover `quickshare` and its subcommands.
    let top = clap_complete::engine::complete(
        &mut Cli::command(),
        ["se", "quick"].map(std::ffi::OsString::from).to_vec(),
        1,
        None,
    )
    .unwrap();
    assert!(top.iter().any(|c| c.get_value() == "quickshare"));

    let sub = clap_complete::engine::complete(
        &mut Cli::command(),
        ["se", "quickshare", "vi"]
            .map(std::ffi::OsString::from)
            .to_vec(),
        2,
        None,
    )
    .unwrap();
    assert!(sub.iter().any(|c| c.get_value() == "visibility"));

    // MCP catalog consent guard + host length budget.
    assert!(super::mcp::catalog::INSTRUCTIONS.contains("quickshare"));
    assert!(super::mcp::catalog::INSTRUCTIONS.len() < 2_048);
}
