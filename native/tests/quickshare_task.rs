//! Program-level CLI integration test for `se quickshare` (alias `se qs`).
//!
//! Runs the compiled `se` executable inside an isolated temporary home/config
//! directory so production user settings and running daemons are never touched.

use std::process::Command;

fn se_cmd_in(dir: &std::path::Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_se"));
    cmd.env("HOME", dir)
        .env("USERPROFILE", dir)
        .env("APPDATA", dir)
        .env("LOCALAPPDATA", dir)
        .env("XDG_CONFIG_HOME", dir)
        .env("XDG_DATA_HOME", dir)
        .env("XDG_RUNTIME_DIR", dir);
    cmd
}

#[test]
fn quickshare_task_se_cli_offline_status_config_and_validation_exit_codes() {
    let tmp = tempfile::tempdir().expect("tempdir");

    // 1. `se quickshare status --json` works offline without starting a daemon.
    let out = se_cmd_in(tmp.path())
        .args(["quickshare", "status", "--json"])
        .output()
        .expect("run se quickshare status");
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let status: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("valid JSON status");
    assert_eq!(status["running"], false);
    assert_eq!(status["visibility"]["mode"], "off");
    assert!(status["firewall_note"].as_str().is_some_and(|s| !s.is_empty()));

    // 2. Alias `se qs config` updates quickshare.json offline (port set -> clear via auto).
    let out = se_cmd_in(tmp.path())
        .args([
            "qs",
            "config",
            "--device-name",
            "CI-Desktop",
            "--port",
            "43210",
            "--ble",
            "off",
            "--json",
        ])
        .output()
        .expect("run se qs config set");
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let cfg: serde_json::Value = serde_json::from_slice(&out.stdout).expect("valid JSON config");
    assert_eq!(cfg["device_name"], "CI-Desktop");
    assert_eq!(cfg["listen_port"], 43210);
    assert_eq!(cfg["ble_enabled"], false);

    let out = se_cmd_in(tmp.path())
        .args(["quickshare", "config", "--port", "auto", "--json"])
        .output()
        .expect("run se quickshare config auto");
    assert_eq!(out.status.code(), Some(0));
    let cfg_auto: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("valid JSON config auto");
    assert!(cfg_auto["listen_port"].is_null());

    // 2b. U2: Relative --download-dir resolves against the CLI caller's working directory.
    let work_dir = tmp.path().join("caller-cwd");
    let target_sub = work_dir.join("eingang");
    std::fs::create_dir_all(&target_sub).expect("create caller cwd and target subdir");
    let out = se_cmd_in(tmp.path())
        .current_dir(&work_dir)
        .args(["quickshare", "config", "--download-dir", "./eingang", "--json"])
        .output()
        .expect("run se quickshare config relative download-dir");
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let cfg_dir: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("valid JSON config download-dir");
    let got_dir = std::path::Path::new(cfg_dir["download_dir"].as_str().expect("download_dir str"));
    assert!(got_dir.is_absolute(), "resolved download_dir must be absolute: {got_dir:?}");
    assert_eq!(
        std::fs::canonicalize(got_dir).expect("canonicalize resolved download_dir"),
        std::fs::canonicalize(&target_sub).expect("canonicalize expected target subdir")
    );

    // 3. Usage/validation errors return exit code 2 without spawning a daemon.
    for invalid_args in [
        &["quickshare", "visibility", "temporary", "--minutes", "0"][..],
        &["quickshare", "config", "--port", "80"][..],
        &["quickshare", "send", "PX8P", "--url", "file:///etc/passwd"][..],
        &["quickshare", "send", "PX8P"][..],
    ] {
        let res = se_cmd_in(tmp.path())
            .args(invalid_args)
            .output()
            .expect("run invalid se quickshare");
        assert_eq!(
            res.status.code(),
            Some(2),
            "args {invalid_args:?} expected exit 2, got {:?}, stderr: {}",
            res.status.code(),
            String::from_utf8_lossy(&res.stderr)
        );
    }
}
