//! Argument parsing of the update helper.
use super::*;

fn base_args() -> Vec<String> {
    vec![
        "smart_explorer_updater".into(),
        "--apply".into(),
        "--target".into(),
        "target.exe".into(),
        "--target-sha256".into(),
        "a".repeat(64),
        "--staged".into(),
        "staged.exe".into(),
        "--staged-sha256".into(),
        "b".repeat(64),
        "--helper-target".into(),
        "helper-target.exe".into(),
        "--helper-sha256".into(),
        "c".repeat(64),
        "--cli-staged".into(),
        "cli-staged.exe".into(),
        "--cli-target".into(),
        "cli-target.exe".into(),
        "--cli-sha256".into(),
        "d".repeat(64),
        "--archive".into(),
        "archive.exe".into(),
        "--parent-pid".into(),
        "42".into(),
        "--version".into(),
        "1.2.3".into(),
        "--last-applied".into(),
        "last.txt".into(),
        "--error-file".into(),
        "error.txt".into(),
        "--manifest".into(),
        "manifest.json".into(),
        "--pin-file".into(),
        "pin.txt".into(),
    ]
}

#[test]
fn parse_requires_and_normalizes_all_sha256_args() {
    let args = ApplyArgs::parse(&base_args()).unwrap();
    assert_eq!(args.target_sha256, "a".repeat(64));
    assert_eq!(args.staged_sha256, "b".repeat(64));
    assert_eq!(args.helper_sha256, "c".repeat(64));
    assert_eq!(args.cli_sha256, "d".repeat(64));
}

#[test]
fn parse_rejects_invalid_sha256_args() {
    // Rows: a malformed staged hash and a missing mandatory hash of the
    // current protocol, and a missing staged hash of the legacy protocol.
    let mut malformed = base_args();
    let index = malformed
        .iter()
        .position(|arg| arg == "--staged-sha256")
        .unwrap()
        + 1;
    malformed[index] = "nope".into();
    let mut missing = base_args();
    let index = missing
        .iter()
        .position(|arg| arg == "--helper-sha256")
        .unwrap();
    missing.drain(index..=index + 1);
    let mut legacy = legacy_args();
    let index = legacy
        .iter()
        .position(|arg| arg == "--staged-sha256")
        .unwrap();
    legacy.drain(index..=index + 1);
    type Row = (&'static str, Vec<String>, fn(&[String]) -> bool);
    let cases: [Row; 3] = [
        ("malformed staged hash", malformed, |raw: &[String]| {
            ApplyArgs::parse(raw).is_err()
        }),
        ("missing mandatory hash", missing, |raw: &[String]| {
            ApplyArgs::parse(raw).is_err()
        }),
        (
            "missing staged hash of the legacy protocol",
            legacy,
            |raw: &[String]| ApplyRequest::parse(raw).is_err(),
        ),
    ];
    for (case, raw, refused) in cases {
        assert!(refused(&raw), "{case}");
    }
}

#[test]
fn current_protocol_rejects_unknown_or_duplicate_arguments() {
    // Rows: an unknown and a duplicated argument, each in the current and
    // in the legacy protocol. The request parser refuses every row.
    let mut current_unknown = base_args();
    current_unknown.extend(["--surprise".into(), "value".into()]);
    let mut current_duplicate = base_args();
    current_duplicate.extend(["--version".into(), "9.9.9".into()]);
    let mut legacy_unknown = legacy_args();
    legacy_unknown.extend(["--surprise".into(), "value".into()]);
    let mut legacy_duplicate = legacy_args();
    legacy_duplicate.extend(["--version".into(), "0.5.122".into()]);
    let cases = [
        ("current unknown argument", current_unknown),
        ("current duplicate argument", current_duplicate),
        ("legacy unknown argument", legacy_unknown),
        ("legacy duplicate argument", legacy_duplicate),
    ];
    for (case, raw) in cases {
        assert!(ApplyRequest::parse(&raw).is_err(), "{case}");
    }
}

#[test]
fn current_protocol_rejects_elevated_gui_handoff() {
    // Rows: an elevated handoff in the current protocol, and in the legacy
    // protocol with its helper hash, is refused.
    let mut current = base_args();
    current.push("--elevated".into());
    let mut legacy = legacy_args();
    legacy.extend([
        "--helper-sha256".into(),
        "c".repeat(64),
        "--elevated".into(),
    ]);
    type Row = (&'static str, Vec<String>, fn(&[String]) -> bool);
    let cases: [Row; 2] = [
        ("current protocol", current, |raw: &[String]| {
            ApplyArgs::parse(raw).is_err()
        }),
        ("legacy protocol", legacy, |raw: &[String]| {
            ApplyRequest::parse(raw).is_err()
        }),
    ];
    for (case, raw, refused) in cases {
        assert!(refused(&raw), "{case}");
    }
}

fn legacy_args() -> Vec<String> {
    vec![
        "smart_explorer_updater".into(),
        "--apply".into(),
        "--target".into(),
        "target.exe".into(),
        "--staged".into(),
        "staged.exe".into(),
        "--parent-pid".into(),
        "42".into(),
        "--version".into(),
        "0.5.121".into(),
        "--last-applied".into(),
        "last.txt".into(),
        "--error-file".into(),
        "error.txt".into(),
        "--staged-sha256".into(),
        "b".repeat(64),
    ]
}

#[test]
fn request_accepts_exact_legacy_0_5_119_protocol() {
    let request = ApplyRequest::parse(&legacy_args()).unwrap();
    let ApplyRequest::Legacy(args) = request else {
        panic!("legacy request was misclassified")
    };
    assert_eq!(args.staged_sha256, "b".repeat(64));
    assert!(args.helper_sha256.is_none());
}

#[test]
fn partial_current_protocol_never_downgrades_to_legacy() {
    let mut raw = legacy_args();
    raw.extend(["--helper-target".into(), "helper.exe".into()]);
    assert!(ApplyRequest::parse(&raw).is_err());
}

#[test]
fn protocol_detection_ignores_flag_like_values() {
    let mut raw = legacy_args();
    let version = raw.iter().position(|arg| arg == "--version").unwrap() + 1;
    raw[version] = "--manifest".into();

    let request = ApplyRequest::parse(&raw).unwrap();
    let ApplyRequest::Legacy(args) = request else {
        panic!("flag-like value changed protocol classification")
    };
    assert_eq!(args.version, "--manifest");
}

/// Plan 2026-12-03, M2: the automatic update starts the new app without a
/// window and restores the previous one the same way.
#[test]
fn auto_update_task_background_mode_starts_and_restores_without_a_window() {
    let mut raw = base_args();
    raw.extend(["--install-mode".to_string(), "background".to_string()]);
    let args = ApplyArgs::parse(&raw).unwrap();
    assert_eq!(args.install_mode, InstallMode::Background);
    assert!(args.install_mode.starts_app());
    assert_eq!(
        args.install_mode.app_args(),
        ["--updated", "--resume-background"]
    );
    assert_eq!(
        args.install_mode.rollback_args(),
        ["--update-rollback", "--resume-background"]
    );
    let window = ApplyArgs::parse(&base_args()).unwrap().install_mode;
    assert_eq!(window, InstallMode::GuiAck);
    assert_eq!(window.app_args(), ["--updated"]);
    assert_eq!(window.rollback_args(), ["--update-rollback"]);
    for verified in [InstallMode::Verified, InstallMode::CliOnly] {
        assert!(!verified.starts_app());
    }
}
