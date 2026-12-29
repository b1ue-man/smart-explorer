//! Incident reproduction and regression suite for safe automatic updates
//! across mounted Ghost views, cross-account sync daemons, MCP startups during
//! active update transactions, and non-writable shared installations.
use smart_explorer::mcp_launcher::{
    install_generation, GenerationInput, Installation, UpdateTransaction,
};
use smart_explorer::updater::file_sha256;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const SE_BIN: &str = env!("CARGO_BIN_EXE_se");
const LAUNCHER_BIN: &str = env!("CARGO_BIN_EXE_se-mcp-launcher");
static SEQ: AtomicU64 = AtomicU64::new(0);

#[cfg(windows)]
const CLI_NAME: &str = "se.exe";
#[cfg(not(windows))]
const CLI_NAME: &str = "se";

#[cfg(windows)]
const APP_NAME: &str = "Smart Explorer.exe";
#[cfg(not(windows))]
const APP_NAME: &str = "smart_explorer";

#[cfg(windows)]
const UPDATER_NAME: &str = "Smart Explorer Updater.exe";
#[cfg(not(windows))]
const UPDATER_NAME: &str = "smart_explorer_updater";

fn unique_temp_dir(prefix: &str) -> PathBuf {
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    let ts = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("{prefix}-{}-{ts}-{seq}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
        return fs::canonicalize(&dir).unwrap_or(dir);
    }
    #[cfg(windows)]
    {
        smart_explorer::support_dirs::ensure_private_dir(&dir).unwrap();
        dir
    }
    #[cfg(not(any(unix, windows)))]
    dir
}

struct Sandbox {
    root: PathBuf,
    home: PathBuf,
    data: PathBuf,
    ns: String,
    #[cfg(target_os = "linux")]
    runtime: PathBuf,
}

impl Sandbox {
    fn new(name: &str) -> Self {
        let root = unique_temp_dir(&format!("se-upd-acct-{name}"));
        let ns = format!("ug_{name}_{}_{}", std::process::id(), SEQ.fetch_add(1, Ordering::Relaxed));
        let home = root.join("home");
        let data = root.join("data");
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(&data).unwrap();
        #[cfg(target_os = "linux")]
        let runtime = {
            use std::os::unix::fs::PermissionsExt;
            let rt = root.join("runtime");
            fs::create_dir_all(&rt).unwrap();
            fs::set_permissions(&rt, fs::Permissions::from_mode(0o700)).unwrap();
            rt
        };
        Self { root, home, data, ns, #[cfg(target_os = "linux")] runtime }
    }

    fn app_data(&self, rel: &str) -> PathBuf { self.data.join("smart_explorer").join(rel) }

    fn command_for(&self, bin: &Path) -> Command {
        let mut cmd = Command::new(bin);
        cmd.current_dir(&self.root)
            .env("HOME", &self.home)
            .env("USERPROFILE", &self.home)
            .env("XDG_DATA_HOME", &self.data)
            .env("XDG_CONFIG_HOME", self.data.join("config"))
            .env("APPDATA", &self.data)
            .env("LOCALAPPDATA", &self.data)
            .env("SMART_EXPLORER_E2E_TEST_NAMESPACE", &self.ns)
            .env("SE_CODEC_DOWNLOADS", "off");
        for key in ["DISPLAY", "WAYLAND_DISPLAY", "DBUS_SESSION_BUS_ADDRESS", "GNOME_KEYRING_CONTROL", "SSH_AUTH_SOCK"] {
            cmd.env_remove(key);
        }
        #[cfg(target_os = "linux")]
        cmd.env("XDG_RUNTIME_DIR", &self.runtime);
        #[cfg(not(target_os = "linux"))]
        cmd.env_remove("XDG_RUNTIME_DIR");
        cmd
    }
}

impl Drop for Sandbox { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.root); } }

struct ManagedInstall {
    root: PathBuf,
    cli: PathBuf,
    installation: Installation,
}

impl ManagedInstall {
    fn new(name: &str) -> Self {
        let root = unique_temp_dir(&format!("se-upd-inst-{name}"));
        let cli = root.join(CLI_NAME);
        fs::copy(SE_BIN, &cli).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&cli, fs::Permissions::from_mode(0o755)).unwrap();
        }
    let cli_sha = file_sha256(&cli).unwrap();
    let launcher_sha = file_sha256(Path::new(LAUNCHER_BIN)).unwrap();
    install_generation(&root, &GenerationInput {
        installation_id: "11223344556677889900aabbccddeeff".into(),
        product_version: env!("CARGO_PKG_VERSION").into(),
        runtime_path: cli.clone(),
        runtime_sha256: cli_sha,
        launcher_path: PathBuf::from(LAUNCHER_BIN),
        launcher_sha256: launcher_sha,
    }).unwrap();
    let installation = Installation::load(&root).unwrap();
    Self { root, cli, installation }
    }

    fn prepare_tx(&self) -> UpdateTransaction {
        let hash = &self.installation.manifest.runtime_sha256;
        UpdateTransaction::prepare_retirement(
            &self.root,
            "9.9.9",
            vec![
                smart_explorer::mcp_launcher::core::lifecycle::InstallationTarget {
                    file: CLI_NAME.into(),
                    previous_sha256: Some(hash.clone()),
                    target_sha256: hash.clone(),
                },
            ],
        )
        .unwrap()
    }
}

impl Drop for ManagedInstall {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.root); }
}

#[cfg(unix)]
fn lock_shared_readonly(path: &Path) -> File {
    use std::os::fd::AsRawFd;
    let file = OpenOptions::new().read(true).open(path).unwrap();
    assert_eq!(unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_SH | libc::LOCK_NB) }, 0, "flock {}", path.display());
    file
}

#[cfg(windows)]
fn lock_shared_readonly(path: &Path) -> File {
    use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
    use windows_sys::Win32::Storage::FileSystem::{LockFileEx, LOCKFILE_FAIL_IMMEDIATELY};
    let file = OpenOptions::new().read(true).share_mode(7).open(path).unwrap();
    let mut ov = unsafe { std::mem::zeroed() };
    let ok = unsafe { LockFileEx(file.as_raw_handle() as _, LOCKFILE_FAIL_IMMEDIATELY, 0, 1, 0, &mut ov) };
    assert_ne!(ok, 0, "shared LockFileEx on {} failed", path.display());
    file
}

fn wait_for(timeout: Duration, mut pred: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if pred() { return true; }
        thread::sleep(Duration::from_millis(100));
    }
    pred()
}

fn read_heartbeat(sandbox: &Sandbox) -> Option<i64> {
    fs::read_to_string(sandbox.app_data("sync/daemon.heartbeat")).ok()?.trim().parse().ok()
}

struct DaemonGuard {
    sandbox_stop: PathBuf,
    child: Option<Child>,
}

impl Drop for DaemonGuard {
    fn drop(&mut self) {
        if let Some(parent) = self.sandbox_stop.parent() { let _ = fs::create_dir_all(parent); }
        let _ = fs::write(&self.sandbox_stop, "stop");
        if let Some(mut child) = self.child.take() {
            let deadline = Instant::now() + Duration::from_secs(5);
            while Instant::now() < deadline {
                if matches!(child.try_wait(), Ok(Some(_))) { return; }
                thread::sleep(Duration::from_millis(50));
            }
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[test]
fn update_ghost_safety_task_mounted_ghost_view_defers_update_until_released() {
    let install = ManagedInstall::new("ghost-defer");
    let ghost_lock = install.root.join("mcp/ghost-views.lock");
    assert!(
        ghost_lock.is_file(),
        "managed installation must provision mcp/ghost-views.lock"
    );
    // Simulate another account (read-only descriptor) holding a mounted Ghost view.
    let held_view = lock_shared_readonly(&ghost_lock);

    let account_a = Sandbox::new("ghost-a");
    let feed = account_a.root.join("feed");
    fs::create_dir_all(&feed).unwrap();
    fs::write(feed.join("version.txt"), "9.9.9\n").unwrap();
    fs::write(
        install.root.join("update_source.txt"),
        feed.to_string_lossy().as_bytes(),
    )
    .unwrap();

    // 1) UpdateTransaction::drain_and_stop must refuse WITHOUT writing mcp/update.stop.
    let marker = account_a.app_data("sync/daemon.stop");
    {
        let mut tx = install.prepare_tx();
        let err = tx
            .drain_and_stop(Duration::from_millis(500), &marker)
            .expect_err("active Ghost view must block update drain_and_stop");
        assert!(
            err.starts_with("update_deferred_ghost_view"),
            "expected update_deferred_ghost_view, got: {err}"
        );
    }
    assert!(
        !install.root.join("mcp/update.stop").exists(),
        "mcp/update.stop must never be published while a Ghost view is mounted"
    );

    // 2) `se update --background --apply` must defer visibly (log + deferred_update.json).
    let status = account_a
        .command_for(&install.cli)
        .args(["update", "--background", "--apply"])
        .status()
        .unwrap();
    assert!(status.success(), "background deferral should exit 0");
    let log = fs::read_to_string(account_a.app_data("updater.log")).unwrap_or_default();
    assert!(
        log.contains("Ghost view"),
        "updater.log should explain Ghost view deferral, got: {log}"
    );
    let deferred = fs::read_to_string(account_a.app_data("deferred_update.json"))
        .expect("deferred_update.json must record the deferred update");
    assert!(
        deferred.contains("ghost_view_mounted") && deferred.contains("9.9.9"),
        "deferred_update.json missing code/version: {deferred}"
    );

    // 3) Once the Ghost view closes, drain_and_stop succeeds cleanly.
    drop(held_view);
    let mut tx2 = install.prepare_tx();
    tx2.drain_and_stop(Duration::from_secs(2), &marker).expect("after Ghost view closes, drain_and_stop must succeed");
    assert!(install.root.join("mcp/update.stop").is_file());
    tx2.rollback().unwrap();
}

#[test]
fn update_ghost_safety_task_cross_account_sync_daemon_stops_and_restarts() {
    let install = ManagedInstall::new("cross-daemon");
    let account_a = Sandbox::new("daemon-a");
    let account_b = Sandbox::new("daemon-b");

    // Start Account B's sync daemon (guardian + worker) from the shared installation.
    let child = account_b
        .command_for(&install.cli)
        .arg("--sync-daemon")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut guard = DaemonGuard {
        sandbox_stop: account_b.app_data("sync/daemon.stop"),
        child: Some(child),
    };
    assert!(
        wait_for(Duration::from_secs(15), || read_heartbeat(&account_b).is_some()),
        "Account B sync daemon did not start"
    );

    // Account A begins an update transaction, publishing installation-wide mcp/update.stop
    // and only Account A's sync/daemon.stop (Account B's daemon.stop is untouched).
    let mut tx = install.prepare_tx();
    tx.drain_and_stop(
        Duration::from_secs(5),
        &account_a.app_data("sync/daemon.stop"),
    )
    .unwrap();
    assert!(
        !account_b.app_data("sync/daemon.stop").exists(),
        "Account B daemon.stop must remain untouched"
    );

    // Account B's guardian + worker must exit cleanly without blocking the updater.
    let stopped = wait_for(Duration::from_secs(15), || {
        matches!(
            guard.child.as_mut().and_then(|c| c.try_wait().ok()).flatten(),
            Some(_)
        ) && !account_b.app_data("sync/daemon.heartbeat").exists()
    });
    assert!(
        stopped,
        "Account B sync daemon did not stop on installation-wide mcp/update.stop"
    );
    guard.child.take();

    // Finish the transaction (rollback keeps valid previous CLI hash for verification).
    tx.rollback().unwrap();
    drop(tx);

    // Account B's sync daemon must restart automatically once the transaction ends.
    assert!(
        wait_for(Duration::from_secs(15), || read_heartbeat(&account_b).is_some()),
        "Account B sync daemon did not restart automatically after update finished"
    );

    // Manual stop in Account B must stop it cleanly without auto-restarting.
    fs::write(account_b.app_data("sync/daemon.stop"), "stop").unwrap();
    assert!(
        wait_for(Duration::from_secs(12), || {
            !account_b.app_data("sync/daemon.heartbeat").exists()
        }),
        "Account B sync daemon did not obey manual stop"
    );
    thread::sleep(Duration::from_secs(2));
    assert!(
        !account_b.app_data("sync/daemon.heartbeat").exists(),
        "manually stopped sync daemon must not auto-restart"
    );
}

#[test]
fn update_ghost_safety_task_mcp_start_waits_boundedly_during_update_transaction() {
    let install = ManagedInstall::new("mcp-wait");
    let client = Sandbox::new("mcp-client");

    // 1) Active transaction: `se mcp` must wait instead of failing immediately.
    let mut tx = install.prepare_tx();
    let mut child = client
        .command_for(&install.cli)
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();
    let (err_tx, err_rx) = std::sync::mpsc::channel();
    let stderr_reader = thread::spawn(move || {
        let mut all = String::new();
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            if line.contains("Smart Explorer update in progress; waiting") {
                let _ = err_tx.send(true);
            }
            all.push_str(&line);
            all.push('\n');
        }
        let _ = err_tx.send(false);
        all
    });
    let init = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"test","version":"1.0"}}}"#;
    writeln!(stdin, "{init}").unwrap();
    stdin.flush().unwrap();

    let waited = err_rx
        .recv_timeout(Duration::from_secs(30))
        .unwrap_or(false);
    if !waited {
        let _ = child.kill();
        let _ = child.wait();
        let captured = stderr_reader.join().unwrap_or_default();
        panic!("se mcp did not wait during active update transaction; stderr: {captured}");
    }
    assert!(
        child.try_wait().unwrap().is_none(),
        "se mcp exited prematurely during active update transaction"
    );
    tx.rollback().unwrap();
    drop(tx);

    let mut line = String::new();
    BufReader::new(stdout).read_line(&mut line).unwrap();
    assert!(line.contains("\"result\"") && line.contains("smart-explorer"), "expected initialize response, got: {line:?}");
    drop(stdin);
    assert!(child.wait().unwrap().success());
    let _ = stderr_reader.join();

    // 2) Abandoned transaction (dead owner): must fail fast with update_recovery_required.
    let tx_abandoned = install.prepare_tx();
    drop(tx_abandoned);
    let started = Instant::now();
    let out = client.command_for(&install.cli).arg("mcp").stdin(Stdio::null()).output().unwrap();
    assert!(!out.status.success(), "abandoned transaction must refuse se mcp");
    assert!(started.elapsed() < Duration::from_secs(10), "abandoned transaction took {:?}", started.elapsed());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("update_recovery_required"), "expected update_recovery_required, got: {stderr}");
}

#[test]
fn update_ghost_safety_task_unwritable_installation_skips_auto_update() {
    let install = ManagedInstall::new("unwritable");
    let account = Sandbox::new("unwritable-acct");
    let feed = account.root.join("feed");
    fs::create_dir_all(&feed).unwrap();
    fs::write(feed.join("version.txt"), "9.9.9\n").unwrap();
    fs::write(
        install.root.join("update_source.txt"),
        feed.to_string_lossy().as_bytes(),
    )
    .unwrap();
    fs::write(install.root.join(APP_NAME), b"app-stub").unwrap();
    fs::write(install.root.join(UPDATER_NAME), b"updater-stub").unwrap();

    assert!(smart_explorer::updater::can_update_installation(&install.root));
    struct RestorePerm(PathBuf);
    #[cfg(unix)]
    let _restore = {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&install.root, fs::Permissions::from_mode(0o555)).unwrap();
        impl Drop for RestorePerm {
            fn drop(&mut self) {
                let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
            }
        }
        RestorePerm(install.root.clone())
    };
    #[cfg(windows)]
    let _restore = {
        let out = Command::new("icacls").arg(&install.root).args(["/deny", "*S-1-1-0:(WD,AD)"]).output().unwrap();
        assert!(out.status.success(), "icacls deny failed: {out:?}");
        impl Drop for RestorePerm {
            fn drop(&mut self) { let _ = Command::new("icacls").arg(&self.0).args(["/remove:d", "*S-1-1-0"]).output(); }
        }
        RestorePerm(install.root.clone())
    };
    assert!(
        !smart_explorer::updater::can_update_installation(&install.root),
        "unwritable installation root must be rejected by can_update_installation"
    );

    let out = account
        .command_for(&install.cli)
        .args(["update", "--background", "--apply"])
        .output()
        .unwrap();
    let log = fs::read_to_string(account.app_data("updater.log")).unwrap_or_default();
    assert!(
        out.status.success(),
        "unwritable account must skip cleanly with exit 0, got {} (stderr={:?}, log={log:?})",
        out.status,
        String::from_utf8_lossy(&out.stderr),
    );
    assert!(
        log.contains("not writable"),
        "updater.log must report skipped unwritable installation, got: {log}"
    );
    assert!(
        !account.app_data("staged_update.json").exists(),
        "unwritable account must not download/stage update payloads"
    );
    assert!(
        !account.app_data("last_updater_error.txt").exists(),
        "unwritable account must not write updater failure errors"
    );
}
