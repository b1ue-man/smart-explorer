use std::hash::{Hash, Hasher};
use std::time::{Duration, Instant};

use super::{default_home, log, ShareHostState};

/// Backoff of the waiting Exec follow-ups (A11).
#[path = "ipc_host_follow_up_backoff.rs"]
mod follow_up_backoff;

use follow_up_backoff::FollowUpBackoff;

/// Shortest distance between periodic reloads (desktop: every reload).
const RELOAD_INTERVAL: Duration = Duration::from_secs(5);
/// Embedded worker: longest distance between periodic reloads.
const RELOAD_SAFETY_NET: Duration = Duration::from_secs(60);

/// Why the embedded worker may skip a periodic reload. On Android every
/// in-process writer of a Share input reloads explicitly (facade
/// `reconfigure`/`RefreshShare`) or updates the host state itself (event
/// drain, exec grants), so the periodic reload is a safety net: it runs when
/// the inputs changed, while a state waits for another attempt, and at least
/// once a minute. The desktop worker keeps its 5 s reload.
#[derive(Debug, Default)]
pub(super) struct ReloadGate {
    /// Input fingerprint taken right before the last reload read the inputs.
    inputs: Option<u64>,
    /// When unchanged inputs were last confirmed without a reload.
    checked_at: Option<Instant>,
    /// The last reload failed.
    failed: bool,
    /// The last reload ran while a reciprocal repair held the configuration.
    repair_deferred: bool,
    /// The last configuration asked for a running service.
    service_wanted: bool,
    /// Pacing of a waiting Exec follow-up that failed (A11).
    pub(super) follow_up: FollowUpBackoff,
}

impl ReloadGate {
    pub(super) fn reloaded(&mut self, inputs: Option<u64>, failed: bool) {
        self.inputs = inputs;
        self.checked_at = None;
        self.failed = failed;
    }

    pub(super) fn set_repair_deferred(&mut self, deferred: bool) {
        self.repair_deferred = deferred;
    }

    /// Records a fingerprint check; true when the inputs changed.
    pub(super) fn inputs_changed(&mut self, current: u64, now: Instant) -> bool {
        self.checked_at = Some(now);
        self.inputs != Some(current)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ReloadDecision {
    Wait,
    Reload,
    /// Reload only if `input_fingerprint` differs from the last reload's.
    IfInputsChanged,
}

pub(super) fn periodic_reload_decision(
    state: &ShareHostState,
    embedded: bool,
    now: Instant,
) -> ReloadDecision {
    decide_reload(
        now.saturating_duration_since(state.last_reload),
        state
            .reload_gate
            .checked_at
            .map(|at| now.saturating_duration_since(at)),
        embedded,
        embedded && needs_attempt(state),
    )
}

fn decide_reload(
    since_reload: Duration,
    since_check: Option<Duration>,
    embedded: bool,
    needs_attempt: bool,
) -> ReloadDecision {
    if since_reload < RELOAD_INTERVAL {
        return ReloadDecision::Wait;
    }
    if !embedded || needs_attempt || since_reload >= RELOAD_SAFETY_NET {
        return ReloadDecision::Reload;
    }
    if since_check.is_some_and(|since| since < RELOAD_INTERVAL) {
        return ReloadDecision::Wait;
    }
    ReloadDecision::IfInputsChanged
}

/// A failed, waiting or retrying state that only another reload resolves.
fn needs_attempt(state: &ShareHostState) -> bool {
    let gate = &state.reload_gate;
    gate.failed
        || gate.repair_deferred
        || (gate.service_wanted && state.service.is_none())
        || state.pending_profiles_base.is_some()
        || state.identity_error.is_some()
        || state.profiles_error.is_some()
        || state.exec_retry.is_some()
        // Legacy requests expire over time; the reload refreshes them.
        || !state.profiles.legacy_direct_requests.is_empty()
}

/// Entries of the app data directory that are no Share input: the route
/// history (`share/os/shared/route_history.rs`, `DIRECTORY`) and Quick Share
/// configuration (`quickshare.json`) are independent of Iroh Share and must
/// never trigger a Share-worker reload (A10).
const NOT_INPUTS: &[&str] = &["share-routes", "quickshare.json"];

/// Fingerprint of the Share inputs: the app data directory's direct entries
/// (name, kind, size, modification time) except `NOT_INPUTS`. The
/// directory's own time is no input: it changes whenever an entry is added,
/// so creating `NOT_INPUTS` would reload the worker once while data flows;
/// added, removed and replaced entries show in the names and their times.
/// `share_server.txt` is one of them and the exec-grant journal lives in its
/// `sync` folder, whose time changes with every atomic replacement there.
pub(super) fn input_fingerprint() -> u64 {
    directory_fingerprint(&crate::support_dirs::app_data_dir())
}

fn directory_fingerprint(directory: &std::path::Path) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    match std::fs::read_dir(directory) {
        Ok(entries) => {
            let mut names: Vec<std::ffi::OsString> = entries
                .filter_map(|entry| entry.ok().map(|entry| entry.file_name()))
                .filter(|name| !NOT_INPUTS.iter().any(|skipped| name == *skipped))
                .collect();
            names.sort();
            for name in names {
                name.hash(&mut hasher);
                hash_entry(&mut hasher, &directory.join(&name));
            }
        }
        Err(error) => error.kind().hash(&mut hasher),
    }
    hasher.finish()
}

fn hash_entry(hasher: &mut impl Hasher, path: &std::path::Path) {
    match std::fs::symlink_metadata(path) {
        Ok(metadata) => {
            metadata.is_dir().hash(hasher);
            metadata.len().hash(hasher);
            metadata.modified().ok().hash(hasher);
        }
        Err(error) => error.kind().hash(hasher),
    }
}

pub(super) fn configure_or_restart_locked(state: &mut ShareHostState) -> Result<(), String> {
    if let Some(error) = &state.identity_error {
        return Err(format!("Share-Identitaet nicht verfuegbar: {error}"));
    }
    if let Some(error) = &state.profiles_error {
        return Err(format!("Share-Profile nicht verfuegbar: {error}"));
    }
    let identity = state
        .identity
        .clone()
        .ok_or_else(|| "Share-Identitaet nicht verfuegbar".to_string())?;
    let lan_presence = crate::share::LanSettings::load()
        .map(|settings| settings.presence_enabled)
        .unwrap_or(false);
    let has_direct_peers = state
        .profiles
        .direct_contacts
        .iter()
        .any(|contact| contact.access_state == crate::share::DirectAccessState::Accepted);
    let wanted = share_service_requested(
        state.suspended,
        &state.server,
        state.profiles.auto_connect,
        lan_presence && has_direct_peers,
    );
    state.reload_gate.service_wanted = wanted;
    if !wanted {
        if let Some(service) = state.service.take() {
            super::end_tracked_offers(state);
            service.cmd(crate::share::ShareCmd::Stop)?;
        }
        state.running_server.clear();
        state.signal_connected = false;
        state.signal_error = None;
        return Ok(());
    }
    let needs_restart = state
        .service
        .as_ref()
        .map(|service| {
            service.identity.node_id != identity.node_id
                || service.identity.device_id != identity.device_id
                || service.identity.device_name != identity.device_name
                || service.identity.direct_lookup_id != identity.direct_lookup_id
                || service.identity.direct_secret() != identity.direct_secret()
                || state.running_server != state.server
        })
        .unwrap_or(true);
    if needs_restart {
        if let Some(service) = state.service.take() {
            super::end_tracked_offers(state);
            service.cmd(crate::share::ShareCmd::Stop)?;
        }
        state.running_server.clear();
        state.signal_connected = false;
        state.signal_error = None;
        match crate::share::ShareService::start_with_profile_home(
            state.server.clone(),
            identity,
            worker_profiles(&state.profiles),
            Some(default_home()),
        ) {
            Ok(service) => {
                log("share worker started");
                if !configure_service(&service, &state.profiles)? {
                    state.configure_deferred = true;
                }
                state.running_server = state.server.clone();
                state.service = Some(service);
            }
            Err(error) => return Err(format!("Share-Worker Start: {error}")),
        }
    } else if let Some(service) = &state.service {
        match configure_service(service, &state.profiles) {
            Ok(true) => {}
            Ok(false) => state.configure_deferred = true,
            // The running service holds an Exec authorization the stored
            // profiles cannot follow: it would refuse every later
            // configuration. A fresh service starts from the stored state,
            // as reconnecting the Share server by hand did (user report
            // 2026-11-01).
            Err(error) if error.contains("StaleAuthorization") => {
                log(&format!(
                    "Share-Worker: veraltete Exec-Berechtigung im Dienst ({error}); Dienst startet neu"
                ));
                stop_service_locked(state)?;
                return configure_or_restart_locked(state);
            }
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

/// The service runs for a configured server, or without one when local
/// presence can still reach accepted Direct peers.
fn share_service_requested(
    suspended: bool,
    server: &str,
    auto_connect: bool,
    lan_only_possible: bool,
) -> bool {
    !suspended && auto_connect && (!server.trim().is_empty() || lan_only_possible)
}

pub(in crate::daemon) fn stop_service_locked(state: &mut ShareHostState) -> Result<(), String> {
    if let Some(service) = state.service.take() {
        // Device feeds and their mappings hold this service's endpoint.
        crate::share::peer_feed::stop_all();
        super::end_tracked_offers(state);
        service.cmd(crate::share::ShareCmd::Stop)?;
    }
    state.running_server.clear();
    state.signal_connected = false;
    Ok(())
}

/// Hands a new configuration to the worker even during peer-controlled
/// repair I/O. The node serializes only the short durable store step (S66).
pub(in crate::daemon) fn configure_service(
    service: &crate::share::ShareService,
    profiles: &crate::share::ShareProfiles,
) -> Result<bool, String> {
    if let Err(error) = crate::daemon::apps_host::configure(service) {
        // A private app-ledger failure must not take existing file sharing down.
        log(&error);
    }
    service
        .cmd(crate::share::ShareCmd::ConfigureProfiles {
            profiles: Box::new(worker_profiles(profiles)),
        })
        .map(|_| true)
}

/// The profiles a worker is started or configured with: the stored ones,
/// with every grant masked off whose waiting change (`exec_follow_up.rs`)
/// takes commands, terminal or screen away, so a revocation is in force at
/// the worker from its first configuration until the Exec-grant journal has
/// stored it (G3, review 3). The host state keeps the stored profiles: the
/// journal derives its entries from them.
fn worker_profiles(profiles: &crate::share::ShareProfiles) -> crate::share::ShareProfiles {
    profiles
        .masked_by_narrowing_follow_ups(crate::share::core_now_secs())
        .unwrap_or_else(|| profiles.clone())
}

/// FA3: presence, routes, status and newly seen room members reach the worker
/// without a configuration transition, so they never close a connection.
pub(in crate::daemon) fn update_runtime(
    service: &crate::share::ShareService,
    profiles: &crate::share::ShareProfiles,
) -> Result<(), String> {
    service
        .cmd(crate::share::ShareCmd::UpdateRuntime {
            runtime: Box::new(crate::share::RelationRuntime::from_profiles(profiles)),
        })
        .map(|_| ())
}

pub(in crate::daemon) fn reload_committed_profiles(
    state: &mut ShareHostState,
    previous: &crate::share::ShareProfiles,
    preserve_worker_updates: bool,
) -> Result<(), String> {
    let mut canonical = crate::share::ShareProfiles::load_checked(Some(default_home()))?;
    if preserve_worker_updates {
        super::profile_merge::merge_worker_updates(&mut canonical, previous, &state.profiles);
    }
    state.profiles = canonical;
    state.profiles_error = None;
    Ok(())
}

#[cfg(test)]
#[path = "ipc_host_service_tests.rs"]
mod tests;
