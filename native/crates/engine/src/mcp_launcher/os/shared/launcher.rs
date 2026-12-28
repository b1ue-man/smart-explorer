//! A launcher supervises exactly one immutable runtime without interpreting MCP.
use crate::mcp_launcher::core::update_gate::{
    mcp_start, worker_start, StartGate, WorkerStart, UPDATE_RECOVERY, UPDATE_RUNNING,
};
use crate::mcp_launcher::{os, GenerationChild, Installation, RuntimeIdentity};
use std::io::Read;
use std::path::Path;
use std::process::Command;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::{Duration, Instant};

/// Bounded wait for an interactive `se mcp` start while an update transaction
/// is actively running.
pub const MCP_START_UPDATE_WAIT: Duration = Duration::from_secs(45);
const MCP_START_POLL: Duration = Duration::from_millis(250);
const DAEMON_RESTART_UPDATE_WAIT: Duration = Duration::from_secs(300);

pub fn run_launcher() -> Result<i32, String> {
    let args = std::env::args_os().skip(1).collect::<Vec<_>>();
    if args.as_slice() == [std::ffi::OsString::from("--launcher-contract")] {
        println!(
            "{}",
            serde_json::to_string(&crate::mcp_launcher::core::capability::LauncherProbe::current())
                .map_err(|e| e.to_string())?
        );
        return Ok(0);
    }
    if args.first().is_some_and(|a| a == "--provision") {
        return crate::mcp_launcher::installer_cli::provision(&args[1..]);
    }
    if args.as_slice() == [std::ffi::OsString::from("--version")] {
        println!(
            "se-mcp-launcher {} protocol {}",
            env!("CARGO_PKG_VERSION"),
            crate::mcp_launcher::core::manifest::LAUNCHER_PROTOCOL
        );
        return Ok(0);
    }
    let restart_daemon = args.as_slice() == [std::ffi::OsString::from("--restart-daemon")];
    if !restart_daemon && (args.len() > 1 || args.first().is_some_and(|a| a != "mcp")) {
        return Err("launcher accepts only mcp, --restart-daemon or --version".into());
    }
    let image = std::fs::canonicalize(std::env::current_exe().map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let installation = Installation::for_image(&image)?.ok_or("launcher_installation_missing")?;
    let hash = image
        .parent()
        .and_then(Path::file_name)
        .and_then(|s| s.to_str())
        .ok_or("launcher_hash_path_missing")?;
    let expected = installation
        .root
        .join("mcp/launchers")
        .join(hash)
        .join(os::LAUNCHER_NAME);
    if image != expected {
        return Err("launcher_revoked_or_migration_required".into());
    }
    let allowed = installation
        .manifest
        .allowed_launcher_hashes
        .iter()
        .any(|allowed| allowed == hash);
    let _own_image = os::open_verified(&installation.root, &image, hash)?;
    if restart_daemon {
        drop(_own_image);
        return restart_daemon_after_update(&installation.root);
    }
    // The relay's child and the one-time migration entry start their runtime
    // themselves; only an admitted launcher may do that.
    if crate::mcp_launcher::relay::relayed() || std::env::var_os("SE_MCP_MIGRATION_ENTRY").is_some()
    {
        if !allowed {
            return Err("launcher_revoked_or_migration_required".into());
        }
        return launch(&installation);
    }
    // The launcher an agent host started holds that connection. It never
    // starts a runtime itself, so an earlier registered launcher whose hash
    // a later generation no longer admits still reaches the confirmed one.
    drop(_own_image);
    crate::mcp_launcher::relay::run(&installation.root)
}

pub fn launch(installation: &Installation) -> Result<i32, String> {
    let installation = if !crate::mcp_launcher::relay::relayed() {
        await_mcp_start_gate(&installation.root, MCP_START_UPDATE_WAIT)?;
        Installation::load(&installation.root)?
    } else {
        installation.clone()
    };
    let control = installation.lock("control.lock", false)?;
    crate::mcp_launcher::admission::check_state(&installation)?;
    let runtime = RuntimeIdentity {
        installation: installation.clone(),
        contract: crate::mcp_launcher::RuntimeContract {
            runtime_sha256: installation.manifest.runtime_sha256.clone(),
            ipc_contract_id: installation.manifest.ipc_contract_id.clone(),
            shared_state_contract_id: installation.manifest.shared_state_contract_id.clone(),
        },
        executable: installation.runtime_path(),
    };
    let lifetime = runtime.lifetime()?;
    let image = os::open_verified(
        &installation.root,
        &runtime.executable,
        &runtime.contract.runtime_sha256,
    )?;
    let starter = std::env::current_exe().map_err(|e| e.to_string())?;
    let starter_hash = starter
        .parent()
        .and_then(Path::file_name)
        .and_then(|s| s.to_str())
        .ok_or("launcher_bootstrap_hash_missing")?;
    if !installation
        .manifest
        .allowed_launcher_hashes
        .iter()
        .any(|hash| hash == starter_hash)
    {
        return Err("launcher_bootstrap_not_allowed".into());
    }
    let mut command = Command::new(&runtime.executable);
    command
        .arg("mcp")
        .env("SE_MCP_STARTER_SHA256", starter_hash);
    // Forward only the capabilities of the outer relay, not this launcher's.
    crate::mcp_launcher::relay::mark_runtime(&mut command);
    // Keep parent lifetime admission until the child acquired its own locks.
    let mut child = os::spawn_verified(command, image, true, false, false)?;
    drop(control);
    drop(lifetime);
    let status = child
        .wait()
        .map_err(|e| format!("runtime_wait_failed: {e}"))?;
    Ok(status.code().unwrap_or(1))
}

pub fn spawn_generation_child(
    mut command: Command,
    input: bool,
) -> Result<GenerationChild, String> {
    let Some(runtime) = crate::mcp_launcher::current_runtime() else {
        return os::spawn_legacy(command, input);
    };
    if command.get_program() != runtime.executable.as_os_str() {
        return Err("generation_child_image_mismatch".into());
    }
    command
        .env_remove("SE_MCP_ADMISSION_CHANNEL")
        .env_remove("SE_MCP_LIFECYCLE")
        .env_remove("SE_MCP_LIFECYCLE_HANDLE")
        .env_remove("SE_MCP_STARTER_SHA256")
        .env_remove("SE_MCP_MIGRATION_ENTRY");
    let _parent_operation = crate::mcp_launcher::admission::continuation_operation()?;
    let _parent_lifetime = runtime.lifetime()?;
    let arguments = command
        .get_args()
        .map(|a| a.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    if is_maintenance(&arguments) {
        let installation = Installation::load(&runtime.installation.root)?;
        let path = installation.installed_cli();
        let image = os::open_verified(
            &installation.root,
            &path,
            &installation.manifest.runtime_sha256,
        )?;
        let mut current = Command::new(&path);
        current.args(command.get_args());
        for (key, value) in command.get_envs() {
            if let Some(value) = value {
                current.env(key, value);
            } else {
                current.env_remove(key);
            }
        }
        current.env("SE_MCP_MAINTENANCE", "1");
        os::spawn_verified(current, image, false, true, input)
    } else {
        let image = os::open_verified(
            &runtime.installation.root,
            &runtime.executable,
            &runtime.contract.runtime_sha256,
        )?;
        os::spawn_verified(command, image, false, true, input)
    }
}

pub struct LifecycleWatch {
    dead: Arc<AtomicBool>,
}
impl LifecycleWatch {
    pub fn arm() -> Result<Self, String> {
        let dead = Arc::new(AtomicBool::new(false));
        if let Some(mut reader) = crate::mcp_launcher::admission::LIFECYCLE
            .lock()
            .map_err(|_| "runtime_lifecycle_poisoned")?
            .take()
        {
            let ended = dead.clone();
            std::thread::Builder::new()
                .name("se-mcp-lifecycle".into())
                .spawn(move || {
                    let mut byte = [0u8];
                    loop {
                        match reader.read(&mut byte) {
                            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                            _ => break,
                        }
                    }
                    ended.store(true, Ordering::Release);
                })
                .map_err(|e| e.to_string())?;
        }
        Ok(Self { dead })
    }
    pub fn parent_ended(&self) -> bool {
        self.dead.load(Ordering::Acquire)
    }
}

/// The public legacy entry remains usable for its one-time profile migration.
pub fn launch_from_installed() -> Result<Option<i32>, String> {
    if crate::mcp_launcher::current_runtime().is_some() {
        return Ok(None);
    }
    let installation = match Installation::current() {
        Ok(Some(installation)) => installation,
        Ok(None) => return Ok(None),
        Err(error)
            if error.contains("runtime_installation_lock_filesystem_unsupported")
                || error.contains("runtime_network_installation_unsupported") =>
        {
            eprintln!("se mcp: managed runtime unavailable on this installation filesystem; using the legacy stop contract");
            return Ok(None);
        }
        Err(error) => return Err(error),
    };
    await_mcp_start_gate(&installation.root, MCP_START_UPDATE_WAIT)?;
    let installation = Installation::load(&installation.root)?;
    let path = installation.launcher_path();
    let image = os::open_verified(
        &installation.root,
        &path,
        &installation.manifest.launcher_sha256,
    )?;
    eprintln!(
        "se mcp: Smart Explorer MCP server on standard input and output, started through {}. \
         Started by hand it waits for an agent's messages and prints nothing else (Ctrl+C ends it). \
         Agents start that launcher directly (`se plugin install` registers it); an update ends this \
         session and the agent reconnects.",
        path.display()
    );
    let mut command = Command::new(&path);
    command.env("SE_MCP_MIGRATION_ENTRY", "1");
    os::run_stable_launcher(command, image).map(Some)
}

pub fn is_maintenance(arguments: &[String]) -> bool {
    arguments.first().is_some_and(|a| a == "update")
        || (arguments.first().is_some_and(|a| a == "plugin")
            && matches!(
                arguments.get(1).map(String::as_str),
                Some("install" | "uninstall" | "refresh")
            ))
}

pub fn refresh_current_profile() -> Result<(), String> {
    let Some(runtime) = crate::mcp_launcher::current_runtime() else {
        return Ok(());
    };
    let _admitted = crate::mcp_launcher::operation()?;
    let mut command = Command::new(&runtime.executable);
    command.args(["plugin", "refresh"]);
    let mut child = spawn_generation_child(command, false)?;
    std::thread::Builder::new()
        .name("se-profile-refresh".into())
        .spawn(move || {
            let output = child.stdout.take();
            let errors = child.stderr.take();
            let err_reader = errors.map(|mut pipe| {
                std::thread::spawn(move || {
                    let mut text = String::new();
                    let _ = pipe.by_ref().take(65536).read_to_string(&mut text);
                    text
                })
            });
            if let Some(mut output) = output {
                let _ = std::io::copy(&mut output, &mut std::io::sink());
            }
            let _ = child.wait();
            if let Some(reader) = err_reader {
                if let Ok(text) = reader.join() {
                    if !text.is_empty() {
                        eprint!("{text}");
                    }
                }
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// How long a worker start waits for a running update transaction to end.
const UPDATE_WAIT: std::time::Duration = std::time::Duration::from_secs(45);

/// Starts the installed worker for a managed runtime. Never while an update
/// holds the installation: that worker would come from the image being
/// replaced and discard the update's stop request (field failure 2026-11-18).
/// The start waits up to `UPDATE_WAIT` for the transaction, then the MCP
/// client gets `core::update_gate::UPDATE_RUNNING`.
pub fn start_current_daemon(runtime: &RuntimeIdentity) -> Result<(), String> {
    await_update_end(&runtime.installation.root, UPDATE_WAIT)?;
    let installation = Installation::load(&runtime.installation.root)?;
    let _operation = crate::mcp_launcher::operation().map_err(|error| {
        if error.starts_with("update_in_progress") {
            UPDATE_RUNNING.to_string()
        } else if error.starts_with("update_recovery_required") {
            UPDATE_RECOVERY.to_string()
        } else {
            error
        }
    })?;
    let path = installation.installed_cli();
    let image = os::open_verified(
        &installation.root,
        &path,
        &installation.manifest.runtime_sha256,
    )?;
    let mut command = Command::new(&path);
    command.arg("--sync-daemon");
    os::spawn_current_daemon(command, image)
}

/// Spawns the verified `se-mcp-launcher --restart-daemon` detached in this
/// account's environment so this account's sync daemon restarts automatically
/// once an installation-wide update transaction completes.
pub fn schedule_daemon_restart_after_update() -> Result<(), String> {
    let Some(installation) = Installation::current()? else {
        return Ok(());
    };
    let path = installation.launcher_path();
    let image = os::open_verified(
        &installation.root,
        &path,
        &installation.manifest.launcher_sha256,
    )?;
    let mut command = Command::new(&path);
    command.arg("--restart-daemon");
    os::spawn_detached_verified(command, image)
}

fn restart_daemon_after_update(root: &Path) -> Result<i32, String> {
    let deadline = Instant::now() + DAEMON_RESTART_UPDATE_WAIT;
    loop {
        if root.join("mcp/uninstall.v1.json").exists() {
            crate::daemon::log_worker("daemon auto-restart skipped: installation is being removed");
            return Ok(0);
        }
        if !root.join("mcp/current.v1.json").exists() && root.join("mcp/legacy.v1.json").exists() {
            crate::daemon::log_worker("daemon auto-restart skipped: managed installation retired");
            return Ok(0);
        }
        let gate = match Installation::load(root) {
            Ok(installation) => match installation.lock("control.lock", false) {
                Ok(_control) => crate::mcp_launcher::admission::start_gate(&installation)?,
                Err(error) if error.starts_with("lock_busy:") => StartGate::UpdateRunning,
                Err(error) => return Err(error),
            },
            Err(_) if Instant::now() < deadline => StartGate::UpdateRunning,
            Err(error) => return Err(error),
        };
        match gate {
            StartGate::Open => break,
            StartGate::RecoveryRequired => {
                crate::daemon::log_worker("daemon auto-restart skipped: update recovery required");
                return Ok(0);
            }
            StartGate::UpdateRunning if Instant::now() >= deadline => {
                crate::daemon::log_worker("daemon auto-restart timed out waiting for update");
                return Ok(0);
            }
            StartGate::UpdateRunning => std::thread::sleep(MCP_START_POLL),
        }
    }
    let installation = Installation::load(root)?;
    let cli = installation.installed_cli();
    let image = os::open_verified(
        &installation.root,
        &cli,
        &installation.manifest.runtime_sha256,
    )?;
    let mut command = Command::new(&cli);
    command.arg("--sync-daemon");
    os::spawn_detached_verified(command, image)?;
    crate::daemon::log_worker("daemon restarted automatically after Smart Explorer update");
    Ok(0)
}

pub(in crate::mcp_launcher) fn await_mcp_start_gate(
    root: &Path,
    limit: Duration,
) -> Result<(), String> {
    let deadline = Instant::now() + limit;
    let mut announced = false;
    loop {
        if root.join("mcp/uninstall.v1.json").exists() {
            return Err("installation_uninstall_in_progress".into());
        }
        let installation = Installation::load(root)?;
        let gate = match installation.lock("control.lock", false) {
            Ok(_control) => crate::mcp_launcher::admission::start_gate(&installation)?,
            Err(error) if error.starts_with("lock_busy:") => StartGate::UpdateRunning,
            Err(error) => return Err(error),
        };
        match mcp_start(gate, Instant::now() >= deadline) {
            WorkerStart::Start => return Ok(()),
            WorkerStart::Refuse(message) => return Err(message.into()),
            WorkerStart::WaitAgain => {
                if !announced {
                    eprintln!(
                        "se mcp: Smart Explorer update in progress; waiting up to {}s for the transaction to finish",
                        limit.as_secs()
                    );
                    announced = true;
                }
                let remaining = deadline.saturating_duration_since(Instant::now());
                std::thread::sleep(remaining.min(MCP_START_POLL));
            }
        }
    }
}

fn await_update_end(root: &Path, limit: Duration) -> Result<(), String> {
    let deadline = Instant::now() + limit;
    loop {
        let installation = Installation::load(root)?;
        let gate = match installation.lock("control.lock", false) {
            Ok(_control) => crate::mcp_launcher::admission::start_gate(&installation)?,
            // The update owner holds control exclusively for a few steps.
            Err(error) if error.starts_with("lock_busy:") => StartGate::UpdateRunning,
            Err(error) => return Err(error),
        };
        match worker_start(gate, Instant::now() >= deadline) {
            WorkerStart::Start => return Ok(()),
            WorkerStart::Refuse(message) => return Err(message.into()),
            WorkerStart::WaitAgain => std::thread::sleep(Duration::from_millis(500)),
        }
    }
}
