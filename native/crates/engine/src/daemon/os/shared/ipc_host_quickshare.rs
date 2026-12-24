//! Daemon-side Quick Share host lifecycle (`ShareHost::quickshare`).
//!
//! Runs completely independent of Iroh `ShareIdentity` and `share_server.txt`:
//! stays zero-idle when visibility is `Off` and no client leases exist, starts
//! lazily on active persisted visibility or active IPC requests, ticks even in
//! `--drive-restore` workers when `quickshare.json` is visible, and remains a
//! strict No-Op on Android (`target_os = "android"` or `live::is_embedded()`).

#[cfg(any(windows, target_os = "linux"))]
use std::path::PathBuf;
#[cfg(any(windows, target_os = "linux"))]
use std::time::Duration;

use crate::daemon::ipc_host::ShareHost;
use super::ipc_protocol_quickshare::{QuickShareIpcReply, QuickShareIpcRequest};

#[cfg(any(windows, target_os = "linux"))]
use crate::quickshare::{
    default_download_dir, firewall_note, now_unix_secs, QsBleStatus, QsSnapshot, QsVisibility,
    QuickShareService, QuickShareSettings, DISCOVERY_LEASE_TTL_SECS,
};

#[cfg(any(windows, target_os = "linux"))]
pub(in crate::daemon) struct QuickShareHost {
    settings_path: PathBuf,
    default_device_name: Option<String>,
    runtime: Option<tokio::runtime::Runtime>,
    service: Option<QuickShareService>,
    last_error: Option<String>,
}

#[cfg(target_os = "android")]
pub(in crate::daemon) struct QuickShareHost;

impl QuickShareHost {
    #[cfg(any(windows, target_os = "linux"))]
    pub(in crate::daemon) fn new() -> Self {
        Self {
            settings_path: QuickShareSettings::default_path(),
            default_device_name: None,
            runtime: None,
            service: None,
            last_error: None,
        }
    }

    #[cfg(target_os = "android")]
    pub(in crate::daemon) fn new() -> Self {
        Self
    }

    #[cfg(all(test, any(windows, target_os = "linux")))]
    pub(in crate::daemon) fn with_settings_path(
        settings_path: PathBuf,
        default_device_name: String,
    ) -> Self {
        Self {
            settings_path,
            default_device_name: Some(default_device_name),
            runtime: None,
            service: None,
            last_error: None,
        }
    }

    #[cfg(all(test, any(windows, target_os = "linux")))]
    pub(in crate::daemon) fn is_running(&self) -> bool {
        self.service.is_some()
    }

    #[cfg(any(windows, target_os = "linux"))]
    fn resolved_device_name(&self) -> String {
        self.default_device_name
            .clone()
            .unwrap_or_else(crate::daemon::ipc_host::default_device_name)
    }

    #[cfg(any(windows, target_os = "linux"))]
    pub(in crate::daemon) fn offline_snapshot(&self) -> QsSnapshot {
        let now = now_unix_secs();
        let (settings, load_err) = match QuickShareSettings::load_from(&self.settings_path) {
            Ok(s) => (s, None),
            Err(e) => (QuickShareSettings::default(), Some(e)),
        };
        let device_name = settings
            .device_name
            .clone()
            .unwrap_or_else(|| self.resolved_device_name());
        let download_dir = settings
            .download_dir
            .clone()
            .unwrap_or_else(|| default_download_dir().to_string_lossy().into_owned());
        QsSnapshot {
            running: false,
            visibility: settings.effective_visibility(now),
            device_name,
            download_dir,
            configured_port: settings.listen_port,
            bound_port: None,
            ble_enabled: settings.ble_enabled,
            ble_status: QsBleStatus::Inactive,
            firewall_note: firewall_note(None, settings.listen_port),
            discovering: false,
            active_lease_count: 0,
            peers: Vec::new(),
            pending_offers: Vec::new(),
            transfers: Vec::new(),
            last_error: load_err.or_else(|| self.last_error.clone()),
        }
    }

    #[cfg(any(windows, target_os = "linux"))]
    fn ensure_started(&mut self) -> Result<&QuickShareService, String> {
        if crate::daemon::live::is_embedded() {
            return Err("Quick Share ist im eingebetteten Android-Hintergrunddienst deaktiviert".into());
        }
        if self.service.is_none() {
            if let Err(error) = QuickShareSettings::load_from(&self.settings_path) {
                self.last_error = Some(error.clone());
                return Err(error);
            }
            let rt = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .thread_name("quickshare-rt")
                .build()
                .map_err(|error| format!("Quick-Share-Laufzeit starten: {error}"))?;
            let dev_name = self.resolved_device_name();
            let started = {
                let _guard = rt.enter();
                QuickShareService::start_with_settings_path(self.settings_path.clone(), dev_name)
            };
            match started {
                Ok(svc) => {
                    self.runtime = Some(rt);
                    self.service = Some(svc);
                    self.last_error = None;
                }
                Err(error) => {
                    rt.shutdown_background();
                    self.last_error = Some(error.clone());
                    return Err(error);
                }
            }
        }
        self.service
            .as_ref()
            .ok_or_else(|| "Quick-Share-Dienst nicht verfügbar".to_string())
    }

    #[cfg(any(windows, target_os = "linux"))]
    pub(in crate::daemon) fn tick(&mut self) {
        if crate::daemon::live::is_embedded() {
            return;
        }
        if let Some(svc) = &self.service {
            let _ = svc.snapshot();
            return;
        }
        if QuickShareSettings::has_active_visibility_at(&self.settings_path, now_unix_secs()) {
            if let Err(error) = self.ensure_started() {
                crate::daemon::state::log(&format!("quickshare start failed: {error}"));
            }
        }
    }

    #[cfg(target_os = "android")]
    pub(in crate::daemon) fn tick(&mut self) {}

    #[cfg(any(windows, target_os = "linux"))]
    pub(in crate::daemon) fn handle(
        &mut self,
        req: QuickShareIpcRequest,
    ) -> Result<QuickShareIpcReply, String> {
        if crate::daemon::live::is_embedded() {
            return match req {
                QuickShareIpcRequest::Status
                | QuickShareIpcRequest::ReleaseDiscoveryLease { .. } => {
                    Ok(QuickShareIpcReply::Snapshot(Box::new(self.offline_snapshot())))
                }
                _ => Err("Quick Share ist im eingebetteten Hintergrunddienst nicht aktiv".into()),
            };
        }
        match req {
            QuickShareIpcRequest::Status => {
                let snap = self
                    .service
                    .as_ref()
                    .map(QuickShareService::snapshot)
                    .unwrap_or_else(|| self.offline_snapshot());
                Ok(QuickShareIpcReply::Snapshot(Box::new(snap)))
            }
            QuickShareIpcRequest::ReleaseDiscoveryLease { client_id } => {
                let snap = self
                    .service
                    .as_ref()
                    .map(|svc| svc.release_discovery_lease(&client_id))
                    .unwrap_or_else(|| self.offline_snapshot());
                Ok(QuickShareIpcReply::Snapshot(Box::new(snap)))
            }
            QuickShareIpcRequest::SetVisibility { visibility } => {
                if matches!(visibility, QsVisibility::Off) && self.service.is_none() {
                    let mut settings =
                        QuickShareSettings::load_from(&self.settings_path).inspect_err(|error| {
                            self.last_error = Some(error.clone());
                        })?;
                    settings.visibility = QsVisibility::Off;
                    settings.save_to(&self.settings_path)?;
                    self.last_error = None;
                    return Ok(QuickShareIpcReply::Snapshot(Box::new(self.offline_snapshot())));
                }
                let svc = self.ensure_started()?;
                Ok(QuickShareIpcReply::Snapshot(Box::new(
                    svc.set_visibility(visibility)?,
                )))
            }
            QuickShareIpcRequest::RenewDiscoveryLease {
                client_id,
                ttl_secs,
            } => {
                let ttl = ttl_secs.unwrap_or(DISCOVERY_LEASE_TTL_SECS).clamp(5, 120);
                let svc = self.ensure_started()?;
                Ok(QuickShareIpcReply::Snapshot(Box::new(
                    svc.renew_discovery_lease(client_id, ttl),
                )))
            }
            QuickShareIpcRequest::Send {
                target,
                payload,
                timeout_secs,
            } => {
                let svc = self.ensure_started()?;
                let transfer_id = svc.send(target, payload, timeout_secs)?;
                let snapshot = Box::new(svc.snapshot());
                Ok(QuickShareIpcReply::SendStarted {
                    transfer_id,
                    snapshot,
                })
            }
            QuickShareIpcRequest::AcceptOffer {
                offer_id,
                download_dir,
            } => {
                let Some(svc) = &self.service else {
                    return Err("Quick-Share-Dienst läuft nicht; kein offenes Angebot".into());
                };
                Ok(QuickShareIpcReply::Snapshot(Box::new(
                    svc.accept_offer(&offer_id, download_dir)?,
                )))
            }
            QuickShareIpcRequest::RejectOffer { offer_id } => {
                let Some(svc) = &self.service else {
                    return Err("Quick-Share-Dienst läuft nicht; kein offenes Angebot".into());
                };
                Ok(QuickShareIpcReply::Snapshot(Box::new(
                    svc.reject_offer(&offer_id)?,
                )))
            }
            QuickShareIpcRequest::CancelTransfer { transfer_id } => {
                let Some(svc) = &self.service else {
                    return Err("Quick-Share-Dienst läuft nicht; keine aktive Übertragung".into());
                };
                Ok(QuickShareIpcReply::Snapshot(Box::new(
                    svc.cancel_transfer(&transfer_id)?,
                )))
            }
            QuickShareIpcRequest::UpdateSettings {
                device_name,
                download_dir,
                listen_port,
                ble_enabled,
            } => {
                let dn = device_name.into_option_patch();
                let dd = download_dir.into_option_patch();
                let lp = listen_port.into_option_patch();
                if let Some(svc) = &self.service {
                    return Ok(QuickShareIpcReply::Snapshot(Box::new(
                        svc.update_settings(dn, dd, lp, ble_enabled)?,
                    )));
                }
                let mut settings =
                    QuickShareSettings::load_from(&self.settings_path).inspect_err(|error| {
                        self.last_error = Some(error.clone());
                    })?;
                if let Some(v) = dn {
                    settings.device_name = v;
                }
                if let Some(v) = dd {
                    settings.download_dir = v;
                }
                if let Some(v) = lp {
                    settings.listen_port = v;
                }
                if let Some(v) = ble_enabled {
                    settings.ble_enabled = v;
                }
                settings.validate()?;
                settings.save_to(&self.settings_path)?;
                self.last_error = None;
                Ok(QuickShareIpcReply::Snapshot(Box::new(self.offline_snapshot())))
            }
        }
    }

    #[cfg(target_os = "android")]
    pub(in crate::daemon) fn handle(
        &mut self,
        req: QuickShareIpcRequest,
    ) -> Result<QuickShareIpcReply, String> {
        match req {
            QuickShareIpcRequest::Status | QuickShareIpcRequest::ReleaseDiscoveryLease { .. } => {
                Ok(QuickShareIpcReply::Snapshot(Box::new(
                    crate::quickshare::unsupported_snapshot(),
                )))
            }
            _ => Err(
                "Quick Share wird auf Android über die Systemfunktion des Betriebssystems genutzt"
                    .into(),
            ),
        }
    }

    #[cfg(any(windows, target_os = "linux"))]
    pub(in crate::daemon) fn shutdown(&mut self) {
        match (self.service.take(), self.runtime.take()) {
            (Some(svc), Some(rt)) => {
                rt.block_on(svc.shutdown());
                rt.shutdown_timeout(Duration::from_secs(3));
            }
            (None, Some(rt)) => rt.shutdown_timeout(Duration::from_secs(2)),
            _ => {}
        }
    }

    #[cfg(target_os = "android")]
    pub(in crate::daemon) fn shutdown(&mut self) {}
}

impl ShareHost {
    /// Advances Quick Share independently of Iroh `ShareIdentity` and `share_server.txt`.
    pub(in crate::daemon) fn quickshare_tick(&self) {
        if let Ok(mut qs) = self.quickshare.lock() {
            qs.tick();
        }
    }

    /// Cleanly stops Quick Share sockets, mDNS, BLE and background runtime on daemon exit.
    pub(in crate::daemon) fn shutdown_quickshare(&self) {
        if let Ok(mut qs) = self.quickshare.lock() {
            qs.shutdown();
        }
    }

    pub(in crate::daemon) fn handle_quickshare(
        &self,
        req: QuickShareIpcRequest,
    ) -> Result<QuickShareIpcReply, String> {
        let mut qs = self
            .quickshare
            .lock()
            .map_err(|_| "Quick-Share-Host ist gesperrt".to_string())?;
        qs.handle(req)
    }
}
