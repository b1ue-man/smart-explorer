use std::io::{self, Read, Write};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::handoff::{request_handoff, stop_requested_for};
use super::ipc_protocol::{
    read_response, set_stream_timeout, write_request, IpcRequest, IpcResponse, ShareWorkerSnapshot,
};
use super::ipc_storage::{read_ipc_addr, read_ipc_generation, read_token};

#[path = "ipc_exec_grant_client.rs"]
mod exec_grant_client;
pub use exec_grant_client::mutate_exec_grant;
#[path = "ipc_peek_client.rs"]
mod peek_client;
pub(in crate::daemon) use peek_client::request_if_running;
pub use peek_client::vault_status_peek;
pub use peek_client::{drive_devices_peek, drive_devices_watch_peek, share_worker_peek};
#[path = "ipc_worker_probe.rs"]
mod worker_probe;
use worker_probe::{answers, to_worker_probe, ProbeOutcome};
#[path = "ipc_share_client.rs"]
mod share_client;
pub use share_client::{hand_off_running_worker, share_command, WorkerHandoff};
#[path = "ipc_open_client.rs"]
mod open_client;
pub use open_client::{open_share_backend, open_share_backend_for};

static WORKER_RESTART_LOCK: Mutex<()> = Mutex::new(());
const WORKER_READY_TIMEOUT: Duration = Duration::from_secs(25);

pub fn exec_share(
    target: crate::share::PeerOpenTarget,
    req: crate::share::ExecRequest,
) -> Result<crate::share::ExecResult, String> {
    ensure_worker_ready()?;
    let token = read_token().map_err(|error| format!("Background-Worker Token: {error}"))?;
    let addr = read_ipc_addr().ok_or_else(|| "Background-Worker IPC nicht bereit".to_string())?;
    let mut stream = super::ipc_proof::connect(&addr, Duration::from_secs(2))
        .map_err(|error| format!("Background-Worker IPC: {error}"))?;
    let socket_timeout = Duration::from_millis(req.timeout_ms.saturating_add(60_000).max(60_000));
    set_stream_timeout(&stream, Some(socket_timeout));
    write_request(&mut stream, &IpcRequest::ExecShare { token, target, req })
        .map_err(|error| error.to_string())?;
    match read_response(&mut stream).map_err(|error| error.to_string())? {
        IpcResponse::ExecResult { result } => Ok(result),
        IpcResponse::Err { msg, .. } => Err(msg),
        _ => Err("Unerwartete Worker-Antwort".into()),
    }
}

pub fn refresh_share_worker_checked() -> Result<bool, String> {
    ensure_worker_ready()?;
    let token = read_token().map_err(|error| format!("Background-Worker Token: {error}"))?;
    let addr = read_ipc_addr().ok_or_else(|| "Background-Worker IPC nicht bereit".to_string())?;
    let mut stream = super::ipc_proof::connect(&addr, Duration::from_secs(2))
        .map_err(|error| format!("Background-Worker IPC: {error}"))?;
    set_stream_timeout(&stream, Some(Duration::from_secs(8)));
    write_request(&mut stream, &IpcRequest::RefreshShare { token })
        .map_err(|error| error.to_string())?;
    match read_response(&mut stream).map_err(|error| error.to_string())? {
        IpcResponse::RefreshOk { running } => Ok(running),
        IpcResponse::Ok => Ok(true),
        IpcResponse::Err { msg, .. } => Err(msg),
        _ => Err("Unerwartete Worker-Antwort".into()),
    }
}

pub fn send_share_command(cmd: crate::share::ShareCmd) -> Result<(), String> {
    share_command(cmd).map(|_| ())
}

/// Status snapshot that hands the UI events to this caller (the GUI poll).
pub fn drain_share_worker_events() -> Result<ShareWorkerSnapshot, String> {
    share_snapshot_with_retries(true)
}

/// Status snapshot that leaves the UI events for the GUI (terminal readers).
pub fn share_worker_snapshot() -> Result<ShareWorkerSnapshot, String> {
    share_snapshot_with_retries(false)
}

fn share_snapshot_with_retries(drain: bool) -> Result<ShareWorkerSnapshot, String> {
    let mut last_error = "Background-Worker nicht erreichbar".to_string();
    for attempt in 0..3 {
        match share_snapshot_once(drain) {
            Ok(snapshot) => return Ok(snapshot),
            Err(error) => last_error = error,
        }
        if attempt < 2 {
            std::thread::sleep(Duration::from_millis(250));
        }
    }
    Err(last_error)
}

fn share_snapshot_once(drain: bool) -> Result<ShareWorkerSnapshot, String> {
    ensure_worker_ready()?;
    let token = read_token().map_err(|error| format!("Background-Worker Token: {error}"))?;
    let addr = read_ipc_addr().ok_or_else(|| "Background-Worker IPC nicht bereit".to_string())?;
    let mut stream = super::ipc_proof::connect(&addr, Duration::from_secs(1))
        .map_err(|error| format!("Background-Worker IPC: {error}"))?;
    // A periodic refresh may briefly serialize credential/profile loading.
    // Polling runs off the UI thread, so allow the same bounded response window
    // as other control-plane commands instead of surfacing a transient EAGAIN.
    set_stream_timeout(&stream, Some(Duration::from_secs(8)));
    let request = if drain {
        IpcRequest::DrainShareEvents { token }
    } else {
        IpcRequest::ShareSnapshot { token }
    };
    write_request(&mut stream, &request).map_err(|error| error.to_string())?;
    match read_response(&mut stream).map_err(|error| error.to_string())? {
        IpcResponse::ShareEvents { snapshot } => Ok(*snapshot),
        IpcResponse::Err { msg, .. } => Err(msg),
        _ => Err("Unerwartete Worker-Antwort".into()),
    }
}

pub fn ensure_worker_ready() -> Result<(), String> {
    if let Some(runtime) = crate::mcp_launcher::current_runtime() {
        return super::runtime_hello::client(&runtime).map(|_| ());
    }
    if crate::autostart::DAEMON_IN_PROCESS {
        return super::embedded::ensure_for_client(WORKER_READY_TIMEOUT);
    }
    match probe_worker(Duration::from_millis(700)) {
        WorkerProbe::Ready { .. } => Ok(()),
        WorkerProbe::Starting { .. } => {
            if wait_for_initializing_worker()? {
                Ok(())
            } else {
                restart_worker_for_client()
            }
        }
        WorkerProbe::Retiring => {
            if wait_for_replacement_worker()? {
                Ok(())
            } else {
                restart_worker_for_client()
            }
        }
        WorkerProbe::Stale | WorkerProbe::Missing => restart_worker_for_client(),
    }
}

/// Request a version-bound daemon handoff without waiting for Share readiness.
/// GUI update paths use this after the updated application is already live.
pub fn request_daemon_replacement() -> Result<(), String> {
    if crate::autostart::DAEMON_IN_PROCESS {
        // The in-process worker always runs this build; only make sure it runs.
        return super::embedded::ensure_embedded_daemon(Duration::ZERO).map(|_| ());
    }
    launch_replacement().map(|_| ())
}

fn restart_worker_for_client() -> Result<(), String> {
    if let Some(runtime) = crate::mcp_launcher::current_runtime() {
        // Only the admitted installed worker, never this runtime's own image.
        return super::runtime_hello::client(&runtime).map(|_| ());
    }
    if crate::autostart::DAEMON_IN_PROCESS {
        // A worker thread cannot be replaced by a handoff; start or await it.
        return super::embedded::ensure_for_client(WORKER_READY_TIMEOUT);
    }
    let _guard = WORKER_RESTART_LOCK
        .lock()
        .map_err(|_| "Background-Worker Neustart ist gesperrt".to_string())?;
    match probe_worker(Duration::from_millis(500)) {
        WorkerProbe::Ready { .. } => return Ok(()),
        WorkerProbe::Starting { .. } if wait_for_initializing_worker()? => return Ok(()),
        WorkerProbe::Starting { .. } => {}
        WorkerProbe::Retiring if wait_for_replacement_worker()? => return Ok(()),
        WorkerProbe::Retiring => {}
        WorkerProbe::Stale | WorkerProbe::Missing => {}
    }

    let replacement = launch_replacement()?;

    let deadline = Instant::now() + WORKER_READY_TIMEOUT;
    while Instant::now() < deadline {
        if matches!(
            probe_worker(Duration::from_millis(700)),
            WorkerProbe::Ready { generation } if replacement.accepts(&generation)
        ) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    Err("Background-Worker wurde nach dem Neustart nicht bereit".into())
}

fn wait_for_initializing_worker() -> Result<bool, String> {
    let deadline = Instant::now() + WORKER_READY_TIMEOUT;
    while Instant::now() < deadline {
        match probe_worker(Duration::from_millis(700)) {
            WorkerProbe::Ready { .. } => return Ok(true),
            WorkerProbe::Starting { .. } => {
                std::thread::sleep(Duration::from_millis(250));
            }
            WorkerProbe::Retiring | WorkerProbe::Stale | WorkerProbe::Missing => {
                return Ok(false);
            }
        }
    }
    Err("Background-Worker Initialisierung hat das Zeitlimit ueberschritten".into())
}

fn wait_for_replacement_worker() -> Result<bool, String> {
    let deadline = Instant::now() + WORKER_READY_TIMEOUT;
    while Instant::now() < deadline {
        if matches!(
            probe_worker(Duration::from_millis(700)),
            WorkerProbe::Ready { .. }
        ) {
            return Ok(true);
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    Ok(false)
}

fn launch_replacement() -> Result<ReplacementLaunch, String> {
    let retiring_generation = read_ipc_generation();
    let generation = new_generation()?;
    // Launch first. The handoff child waits for its generation-specific
    // activation marker, so a failed CreateProcess/spawn cannot stop or strand
    // the currently healthy worker.
    crate::autostart::spawn_daemon_handoff_checked(&generation, retiring_generation.as_deref())
        .map_err(|error| format!("Background-Worker starten: {error}"))?;
    request_handoff(&generation)
        .map_err(|error| format!("Background-Worker Handoff aktivieren: {error}"))?;
    Ok(ReplacementLaunch {
        expected_generation: generation,
        retiring_generation,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ReplacementLaunch {
    expected_generation: String,
    retiring_generation: Option<String>,
}

impl ReplacementLaunch {
    fn accepts(&self, generation: &str) -> bool {
        generation == self.expected_generation
            || self
                .retiring_generation
                .as_deref()
                .is_none_or(|retiring| generation != retiring)
    }
}

fn new_generation() -> Result<String, String> {
    let mut bytes = [0u8; 16];
    getrandom::getrandom(&mut bytes)
        .map_err(|error| format!("Background-Worker Generation: {error}"))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum WorkerProbe {
    Ready { generation: String },
    Starting { generation: String },
    Retiring,
    Stale,
    Missing,
}

fn probe_worker(timeout: Duration) -> WorkerProbe {
    to_worker_probe(probe_outcome(timeout))
}

/// The handshake of one probe: the proof first, then `Ping` and its `Pong`.
fn probe_outcome(timeout: Duration) -> ProbeOutcome {
    let Ok(token) = read_token() else {
        return ProbeOutcome::Missing;
    };
    let Some(addr) = read_ipc_addr() else {
        return ProbeOutcome::Missing;
    };
    // r-lokal-1: the token goes only to a process that proved it holds it.
    // A process that answers without the proof (also a worker from before
    // the check) is replaced through the file handoff, never sent the token.
    let mut stream = match super::ipc_proof::connect_with_token(&addr, timeout, &token) {
        Ok(stream) => stream,
        Err(super::ipc_proof::ProofFailure::Unproven) => return ProbeOutcome::Unproven,
        Err(super::ipc_proof::ProofFailure::Unreachable(_)) => return ProbeOutcome::Unreachable,
    };
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));
    if write_request(&mut stream, &IpcRequest::Ping { token }).is_err() {
        return ProbeOutcome::Missing;
    }
    match read_response(&mut stream) {
        Ok(IpcResponse::Pong {
            version,
            generation,
            initialized,
        }) if worker_version_is_current(&version) && valid_generation(&generation) => {
            if initialized && stop_requested_for(&generation) {
                ProbeOutcome::Retiring
            } else if initialized {
                ProbeOutcome::Ready { generation }
            } else {
                ProbeOutcome::Starting { generation }
            }
        }
        Ok(IpcResponse::Pong { .. }) => ProbeOutcome::OtherPong,
        Ok(_) | Err(_) => ProbeOutcome::Missing,
    }
}

/// Whether a worker of any version answers after the proof (E55). `se update`
/// reads it before it stops the worker, and starts nothing.
pub fn worker_answers() -> bool {
    // A busy worker that is alive must not look absent: it would not be
    // started again after an update (E24).
    const ANSWER_TIMEOUT: Duration = Duration::from_secs(2);
    answers(&probe_outcome(ANSWER_TIMEOUT))
}

fn valid_generation(value: &str) -> bool {
    value.len() == 32 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn worker_version_is_current(version: &str) -> bool {
    version == env!("CARGO_PKG_VERSION")
}

pub(super) fn share_backend_identity(
    label: String,
    target: crate::share::PeerOpenTarget,
    origin: crate::share::OperationOrigin,
) -> crate::vfs::BackendHandle {
    Arc::new(UnavailableBackend {
        label,
        target,
        origin,
    })
}

/// How a Share device is opened (`open_share_backend_for`). `'a` is the
/// lifetime of what the opener borrows: an alias without it names
/// `dyn Fn(..) + 'static`, which a closure that borrows a local is not.
type OpenShare<'a> = dyn Fn(
        crate::share::PeerOpenTarget,
        crate::share::OperationOrigin,
    ) -> Result<(String, crate::vfs::BackendHandle, crate::share::ShareStatus), String>
    + 'a;

pub(super) struct UnavailableBackend {
    label: String,
    target: crate::share::PeerOpenTarget,
    /// The origin of the handle this one stands for; a reopened handle keeps
    /// it (metadata presence, E4).
    origin: crate::share::OperationOrigin,
}

impl UnavailableBackend {
    pub(super) fn live_backend(&self) -> io::Result<crate::vfs::BackendHandle> {
        self.reopen_with(&open_share_backend_for)
    }

    /// Opens the device again with the origin of the handle this one stands for.
    fn reopen_with(&self, open: &OpenShare<'_>) -> io::Result<crate::vfs::BackendHandle> {
        open(self.target.clone(), self.origin)
            .map(|(_, backend, _)| backend)
            .map_err(io::Error::other)
    }
}

impl crate::vfs::Backend for UnavailableBackend {
    fn scan_storage(
        &self,
        root: &str,
        progress: &crate::analytics::Progress,
    ) -> io::Result<Option<crate::analytics::ScanOutcome>> {
        super::ipc_analysis::scan(self.target.clone(), root, progress).map(Some)
    }

    fn scheme(&self) -> crate::vfs::Scheme {
        crate::vfs::Scheme::Peer
    }

    fn root_display(&self) -> String {
        self.label.clone()
    }

    fn extensions(&self) -> Option<&dyn crate::vfs::BackendExtensions> {
        Some(self)
    }

    fn list_dir(&self, _path: &str) -> crate::vfs::VfsResult<Vec<crate::vfs::VfsMeta>> {
        unavailable()
    }

    fn stat(&self, _path: &str) -> crate::vfs::VfsResult<crate::vfs::VfsMeta> {
        unavailable()
    }

    fn open_read(&self, _path: &str) -> crate::vfs::VfsResult<Box<dyn Read + Send>> {
        unavailable()
    }

    fn open_write(&self, _path: &str) -> crate::vfs::VfsResult<Box<dyn Write + Send>> {
        unavailable()
    }

    fn rename(&self, _src: &str, _dst: &str) -> crate::vfs::VfsResult<()> {
        unavailable()
    }

    fn remove_file(&self, _path: &str) -> crate::vfs::VfsResult<()> {
        unavailable()
    }

    fn remove_dir(&self, _path: &str) -> crate::vfs::VfsResult<()> {
        unavailable()
    }

    fn mkdir_all(&self, _path: &str) -> crate::vfs::VfsResult<()> {
        unavailable()
    }
}

fn unavailable<T>() -> io::Result<T> {
    Err(io::Error::new(
        io::ErrorKind::NotConnected,
        "Background-Worker-Verbindung geschlossen",
    ))
}

#[cfg(test)]
mod tests {
    use super::{worker_version_is_current, ReplacementLaunch};

    #[test]
    fn worker_ping_requires_current_version() {
        assert!(worker_version_is_current(env!("CARGO_PKG_VERSION")));
        assert!(!worker_version_is_current(""));
        assert!(!worker_version_is_current("0.0.0"));
    }

    #[test]
    fn replacement_rejects_the_retiring_generation_but_accepts_another_successor() {
        let cases: [(&str, fn()); 3] = [
            (
                "replacement_rejects_the_retiring_generation_but_accepts_another_successor",
                replacement_rejects_the_retiring_generation_but_accepts_another_successor_case,
            ),
            (
                "fresh_concurrent_launch_accepts_the_winning_generation",
                fresh_concurrent_launch_accepts_the_winning_generation,
            ),
            (
                "replacement_accepts_its_requested_generation",
                replacement_accepts_its_requested_generation,
            ),
        ];
        for (case, check) in cases {
            std::panic::catch_unwind(check).unwrap_or_else(|_| panic!("{case}"));
        }
    }

    fn replacement_rejects_the_retiring_generation_but_accepts_another_successor_case() {
        let replacement = ReplacementLaunch {
            expected_generation: "11111111111111111111111111111111".into(),
            retiring_generation: Some("00000000000000000000000000000000".into()),
        };

        assert!(!replacement.accepts("00000000000000000000000000000000"));
        assert!(replacement.accepts("22222222222222222222222222222222"));
    }

    fn fresh_concurrent_launch_accepts_the_winning_generation() {
        let replacement = ReplacementLaunch {
            expected_generation: "11111111111111111111111111111111".into(),
            retiring_generation: None,
        };

        assert!(replacement.accepts("22222222222222222222222222222222"));
    }

    fn replacement_accepts_its_requested_generation() {
        let replacement = ReplacementLaunch {
            expected_generation: "11111111111111111111111111111111".into(),
            retiring_generation: Some("00000000000000000000000000000000".into()),
        };

        assert!(replacement.accepts("11111111111111111111111111111111"));
    }
}

#[cfg(test)]
#[path = "ipc_client_origin_tests.rs"]
mod origin_tests;
