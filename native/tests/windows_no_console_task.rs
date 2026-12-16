//! Task-level regression suite ensuring Smart Explorer never spawns visible
//! console/shell windows on Windows:
//! - static source audit over every production Rust file in `native/crates/`
//!   and `native/src/` plus `native/installer.nsi` and `uplink_install.ps1`
//! - behavioral checks for GUI sibling selection, creation flags, elevated
//!   dispatch, and zero-PowerShell Windows LAN-uplink probing.
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

fn native_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries = fs::read_dir(dir).unwrap_or_else(|e| panic!("read {}: {e}", dir.display()));
    for entry in entries {
        let entry = entry.expect("dir entry");
        let path = entry.path();
        if path.is_dir() {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if matches!(name, "target" | "tests" | "linux_os" | "android") {
                continue;
            }
            collect_rs_files(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

fn is_test_or_non_windows_file(rel: &str) -> bool {
    let name = Path::new(rel)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("");
    name.ends_with("_tests.rs")
        || name.ends_with("_test.rs")
        || name == "tests.rs"
        || name.starts_with("linux_")
        || name == "android.rs"
        || name == "unix.rs"
        || name == "unix_process.rs"
        || name == "unix_replace.rs"
        // Explicit test-only fixture/harness files compiled under #[cfg(test)] or test-support.
        || matches!(
            rel,
            "crates/core/src/local_access/os/windows/access_fixtures.rs"
                | "crates/core/src/local_access/os/windows/helper_task.rs"
                | "crates/storage/src/analytics/os/windows/access_task.rs"
                | "crates/transfer/src/bisync/os/windows/link_fixture.rs"
                | "crates/engine/src/mount/os/windows/mounted_volume_checker_process.rs"
                | "crates/engine/src/mount/os/windows/optimization_script_probe.rs"
                | "crates/engine/src/mount/os/windows/vault_volume_metadata.rs"
                | "crates/engine/src/screen/core/batches_rate_reference_transport.rs"
                | "crates/engine/src/screen/os/native_ffi/quality_acceptance_provenance.rs"
                | "crates/gui/src/desktop/os/windows/window_task_env.rs"
                | "crates/cli/src/cli/vault/task_env.rs"
                | "crates/cli/src/cli/shell_session/pty_test_transport.rs"
                | "src/bin/smart_explorer_updater/legacy_recovery.rs"
        )
}

/// Strips inline `#[cfg(test)]` tails and `//` comments so only production
/// code tokens are audited.
fn production_code_without_comments(source: &str) -> String {
    let head = match source.find("\n#[cfg(test)]") {
        Some(pos) => &source[..pos],
        None => source,
    };
    let mut out = String::with_capacity(head.len());
    for line in head.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("//") {
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// Files whose `Command::new` launches exclusively a GUI binary, an explicit
/// non-Windows branch, or an interactive CLI foreground command.
fn allowed_without_hide_console(rel: &str) -> bool {
    matches!(
        rel,
        // GUI-subsystem binaries (`explorer.exe`, `mstsc.exe`, `Smart Explorer.exe`):
        "crates/cli/src/cli/drive_open.rs"
            | "crates/engine/src/rdp/os/windows/clients.rs"
            | "crates/engine/src/share/os/shared/consent_launch.rs"
            // Interactive CLI foreground command (`se project view-run`):
            | "crates/cli/src/cli/project_ghost.rs"
            // Non-Windows-only branches (`if cfg!(windows) { return ... }` or `#[cfg(not(windows))]`):
            | "crates/cli/src/cli/exec_password.rs"
            | "crates/engine/src/project/os/ghost/git.rs"
            | "crates/engine/src/project/os/ghost/epoch.rs"
            | "src/bin/smart_explorer_updater/parent.rs"
            | "src/bin/smart_explorer_updater/process.rs"
    )
}

fn file_hides_child_console(code: &str) -> bool {
    [
        "CREATE_NO_WINDOW",
        "0x0800_0000",
        "0x08000000",
        "hide_console",
        "hide_child_console",
        "hide_probe_console",
        "detached_no_window_flags",
        "configure_child",
        "prepare_helper",
        "worker_lifetime::prepare",
        "spawn_verified",
        "spawn_installation_probe",
        "spawn_relayed",
        "spawn_current_daemon",
        "run_stable_launcher",
        "spawn_generation_child",
    ]
    .iter()
    .any(|marker| code.contains(marker))
}

#[test]
fn windows_no_console_task_every_production_spawn_hides_console() {
    let root = native_root();
    let mut files = Vec::new();
    collect_rs_files(&root.join("crates"), &mut files);
    collect_rs_files(&root.join("src"), &mut files);
    files.sort();

    let mut violations = Vec::new();
    for path in files {
        let rel = path
            .strip_prefix(&root)
            .expect("relative path")
            .to_string_lossy()
            .replace('\\', "/");
        if is_test_or_non_windows_file(&rel) {
            continue;
        }
        let raw = fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        let code = production_code_without_comments(&raw);

        if code.contains("DETACHED_PROCESS") {
            violations.push(format!(
                "{rel}: uses DETACHED_PROCESS (overrides CREATE_NO_WINDOW and leaves children without a hidden console)"
            ));
        }
        if code.contains("CREATE_NEW_CONSOLE") {
            violations.push(format!("{rel}: uses CREATE_NEW_CONSOLE"));
        }
        if code.contains("Start-Process") && code.contains("-Verb RunAs") {
            violations.push(format!(
                "{rel}: wraps UAC elevation in PowerShell Start-Process -Verb RunAs instead of direct ShellExecuteExW"
            ));
        }
        if code.contains("Command::new(")
            && !allowed_without_hide_console(&rel)
            && !file_hides_child_console(&code)
        {
            violations.push(format!(
                "{rel}: spawns Command::new without CREATE_NO_WINDOW / hide_console"
            ));
        }
    }

    // NSIS installer must never invoke console `se.exe` as the executable of `ExecWait`.
    let nsi = fs::read_to_string(root.join("installer.nsi")).expect("read installer.nsi");
    for (idx, line) in nsi.lines().enumerate() {
        let trimmed = line.trim();
        let Some(rest) = trimmed.strip_prefix("ExecWait") else {
            continue;
        };
        let rest = rest.trim_start();
        let target_exe = rest
            .strip_prefix('\'')
            .and_then(|s| s.strip_prefix('"'))
            .and_then(|s| s.split('"').next())
            .or_else(|| rest.strip_prefix('"').and_then(|s| s.split('"').next()))
            .unwrap_or(rest);
        if target_exe.contains("${CLI_EXE_NAME}") || target_exe.contains("se.exe") {
            violations.push(format!(
                "installer.nsi:{}: uses ExecWait on console se.exe (use nsExec::ExecToStack)",
                idx + 1
            ));
        }
    }

    // LAN uplink Scheduled Task must mark the task hidden.
    let uplink_ps1 = fs::read_to_string(
        root.join("crates/engine/src/net/os/windows/uplink_install.ps1"),
    )
    .expect("read uplink_install.ps1");
    if !uplink_ps1.contains("$definition.Settings.Hidden = $true") {
        violations.push("uplink_install.ps1: missing $definition.Settings.Hidden = $true".into());
    }

    assert!(
        violations.is_empty(),
        "Windows console-window guard violations:\n{}",
        violations.join("\n")
    );
}

#[test]
fn windows_no_console_task_hidden_elevated_dispatch_and_gui_sibling() {
    // Ordinary paths and single-word folders must never be hijacked by the
    // GUI binary's hidden elevated dispatcher.
    for normal in [
        vec!["elevated"],
        vec!["rdp"],
        vec!["rdp", "host-setup"],
        vec!["--sync-daemon"],
        vec![r"C:\Users\demo\elevated"],
    ] {
        let args: Vec<OsString> = normal.into_iter().map(OsString::from).collect();
        assert_eq!(
            smart_explorer::cli::run_hidden_elevated_if_requested(&args),
            None,
            "normal args must pass through to GUI"
        );
    }

    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Threading::{
            CREATE_BREAKAWAY_FROM_JOB, CREATE_NEW_CONSOLE, CREATE_NEW_PROCESS_GROUP,
            CREATE_NO_WINDOW, DETACHED_PROCESS,
        };
        let plain = smart_explorer::host::detached_no_window_flags(false);
        assert_eq!(plain, CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);
        assert_eq!(plain & DETACHED_PROCESS, 0);
        assert_eq!(plain & CREATE_NEW_CONSOLE, 0);

        let breakaway = smart_explorer::host::detached_no_window_flags(true);
        assert_eq!(
            breakaway,
            CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP | CREATE_BREAKAWAY_FROM_JOB
        );

        let dir = tempfile::tempdir().expect("tempdir");
        let se = dir.path().join("se.exe");
        fs::write(&se, b"").expect("write se");
        assert_eq!(smart_explorer::host::windows_gui_sibling(&se), None);

        let gui = dir.path().join("Smart Explorer.exe");
        fs::write(&gui, b"").expect("write gui");
        assert_eq!(
            smart_explorer::host::windows_gui_sibling(&se),
            Some(gui.clone())
        );
        assert_eq!(
            smart_explorer::host::windows_gui_sibling(&gui),
            Some(gui)
        );

        let quoted = smart_explorer::host::windows_command_line(&[
            "rdp".into(),
            "host-setup".into(),
            "--system".into(),
            r#"value with "quotes" and \"#.into(),
        ]);
        assert!(quoted.contains("rdp host-setup --system "));
        assert!(quoted.contains(r#"\"quotes\""#));

        // Verify hidden child spawn works cleanly without a console window.
        let mut cmd = std::process::Command::new("cmd.exe");
        cmd.args(["/D", "/C", "echo ok"]);
        smart_explorer::host::hide_console(&mut cmd);
        let out = cmd.output().expect("hidden cmd");
        assert!(out.status.success());
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "ok");

        // Fast zero-PowerShell uplink probe when uplink is not configured.
        let mut adapter = smart_explorer::net::uplink_adapter();
        let facility = adapter.probe(false);
        assert!(
            !facility.is_available(),
            "unconfigured uplink must report unavailable without PowerShell: {facility:?}"
        );
    }
}
