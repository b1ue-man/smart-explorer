//! Public `QuickShareService` control facade running inside the daemon or tests.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{mpsc, oneshot, watch, Semaphore};
use tokio::task::JoinHandle;

use crate::quickshare::core::endpoint_info::generate_endpoint_id;
use crate::quickshare::core::inbound::InboundDecision;
use crate::quickshare::core::outbound::{
    run_with_sources, OutboundConfig, OutboundOutcome, OutboundPlan,
};
use crate::quickshare::core::settings::QuickShareSettings;
use crate::quickshare::core::types::{
    now_unix_secs, QsSendPayload, QsSnapshot, QsTextKind, QsTransferDirection, QsTransferRecord,
    QsTransferState, QsVisibility, MAX_CONCURRENT_INCOMING,
};

use super::super::platform;
use super::framing::connect_first_candidate;
use super::service_actor::{run_actor, ActorMsg, ServiceOutboundCb};
use super::service_state::ServiceSharedState;
use super::staging::collect_with_sources;
use super::super::source_handle::Sources;

pub struct QuickShareService {
    shared: Arc<Mutex<ServiceSharedState>>,
    tx: mpsc::UnboundedSender<ActorMsg>,
    actor_task: Option<JoinHandle<()>>,
    inbound_sem: Arc<Semaphore>,
}

impl QuickShareService {
    pub fn start(default_device_name: String) -> Result<Self, String> {
        Self::start_with_settings_path(QuickShareSettings::default_path(), default_device_name)
    }

    pub fn start_with_settings_path(
        settings_path: PathBuf,
        default_device_name: String,
    ) -> Result<Self, String> {
        let (settings, error) = match QuickShareSettings::load_from(&settings_path) {
            Ok(settings) => (settings, None),
            Err(error) => (QuickShareSettings::default(), Some(error)),
        };
        let mut state = ServiceSharedState::new(settings_path, settings, default_device_name);
        state.settings_load_error = error;
        let shared = Arc::new(Mutex::new(state));
        let inbound_sem = Arc::new(Semaphore::new(MAX_CONCURRENT_INCOMING));
        let (tx, rx) = mpsc::unbounded_channel();
        let actor_shared = Arc::clone(&shared);
        let actor_sem = Arc::clone(&inbound_sem);
        let actor_task = tokio::spawn(run_actor(actor_shared, actor_sem, rx));
        let _ = tx.send(ActorMsg::Reconcile);
        Ok(Self {
            shared,
            tx,
            actor_task: Some(actor_task),
            inbound_sem,
        })
    }

    pub fn snapshot(&self) -> QsSnapshot {
        let mut st = self.shared.lock().unwrap_or_else(|e| e.into_inner());
        let expired_lease = st.sweep_expired_leases();
        let expired_vis = st.sweep_temporary_visibility();
        let snap = st.snapshot();
        drop(st);
        if expired_lease || expired_vis {
            let _ = self.tx.send(ActorMsg::Reconcile);
        }
        snap
    }

    pub fn set_visibility(&self, visibility: QsVisibility) -> Result<QsSnapshot, String> {
        self.edit_settings(Some(visibility), |_| {})
    }

    fn edit_settings(
        &self,
        visibility: Option<QsVisibility>,
        edit: impl FnOnce(&mut QuickShareSettings),
    ) -> Result<QsSnapshot, String> {
        let serial = {
            let st = self.shared.lock().unwrap_or_else(|e| e.into_inner());
            Arc::clone(&st.settings_writes)
        };
        let _write = serial.lock().unwrap_or_else(|e| e.into_inner());
        let (path, mut next, reload, off) = {
            let mut st = self.shared.lock().unwrap_or_else(|e| e.into_inner());
            if visibility == Some(QsVisibility::Off) {
                // Privacy takes effect even when the disk is unavailable.
                // Keep persisted settings intact until the atomic write succeeds.
                st.force_off = true;
                let _ = self.tx.send(ActorMsg::Reconcile);
            }
            (st.settings_path.clone(), st.settings.clone(),
                st.settings_load_error.is_some(), st.force_off)
        };
        if reload {
            next = QuickShareSettings::load_from(&path).map_err(|error| {
                self.shared.lock().unwrap_or_else(|e| e.into_inner())
                    .settings_load_error = Some(error.clone());
                error
            })?;
        }
        edit(&mut next);
        if let Some(value) = visibility {
            next.visibility = value;
        } else if off {
            next.visibility = QsVisibility::Off;
        }
        next.visibility = next.effective_visibility(now_unix_secs());
        next.validate()?;
        if let Err(error) = next.save_to(&path) {
            self.shared.lock().unwrap_or_else(|e| e.into_inner()).last_error = Some(error.clone());
            return Err(error);
        }
        let mut st = self.shared.lock().unwrap_or_else(|e| e.into_inner());
        st.settings = next;
        st.force_off = false;
        st.settings_load_error = None;
        st.last_error = None;
        let snap = st.snapshot();
        drop(st);
        let _ = self.tx.send(ActorMsg::Reconcile);
        Ok(snap)
    }

    pub fn update_settings(
        &self,
        device_name: Option<Option<String>>,
        download_dir: Option<Option<String>>,
        listen_port: Option<Option<u16>>,
        ble_enabled: Option<bool>,
    ) -> Result<QsSnapshot, String> {
        self.edit_settings(None, |next| {
            if let Some(dn) = device_name {
                next.device_name = dn;
            }
            if let Some(dd) = download_dir {
                next.download_dir = dd;
            }
            if let Some(port) = listen_port {
                next.listen_port = port;
            }
            if let Some(ble) = ble_enabled {
                next.ble_enabled = ble;
            }
        })
    }

    pub fn renew_discovery_lease(&self, client_id: String, ttl_secs: u64) -> QsSnapshot {
        let mut st = self.shared.lock().unwrap_or_else(|e| e.into_inner());
        st.renew_lease(client_id, ttl_secs);
        let snap = st.snapshot();
        drop(st);
        let _ = self.tx.send(ActorMsg::Reconcile);
        snap
    }

    pub fn release_discovery_lease(&self, client_id: &str) -> QsSnapshot {
        let mut st = self.shared.lock().unwrap_or_else(|e| e.into_inner());
        st.release_lease(client_id);
        let snap = st.snapshot();
        drop(st);
        let _ = self.tx.send(ActorMsg::Reconcile);
        snap
    }

    pub fn accept_offer(
        &self,
        offer_id: &str,
        download_dir_override: Option<String>,
    ) -> Result<QsSnapshot, String> {
        let override_dir = match download_dir_override {
            Some(dir) => {
                if dir.trim().is_empty() || dir.contains('\0') {
                    return Err("Ungültiger Zielordner für Quick Share".into());
                }
                Some(PathBuf::from(dir))
            }
            None => None,
        };
        let mut st = self.shared.lock().unwrap_or_else(|e| e.into_inner());
        let entry = st
            .pending_offers
            .remove(offer_id)
            .ok_or_else(|| {
                format!("Quick-Share-Angebot `{offer_id}` nicht gefunden oder abgelaufen")
            })?;
        let _ = entry.decision_tx.send(InboundDecision::Accept {
            download_dir_override: override_dir,
        });
        st.update_transfer(offer_id, |rec| rec.state = QsTransferState::InProgress);
        Ok(st.snapshot())
    }

    pub fn reject_offer(&self, offer_id: &str) -> Result<QsSnapshot, String> {
        let mut st = self.shared.lock().unwrap_or_else(|e| e.into_inner());
        let entry = st
            .pending_offers
            .remove(offer_id)
            .ok_or_else(|| {
                format!("Quick-Share-Angebot `{offer_id}` nicht gefunden oder abgelaufen")
            })?;
        let _ = entry.decision_tx.send(InboundDecision::Reject);
        st.update_transfer(offer_id, |rec| rec.state = QsTransferState::Rejected);
        Ok(st.snapshot())
    }

    pub fn cancel_transfer(&self, transfer_id: &str) -> Result<QsSnapshot, String> {
        let mut st = self.shared.lock().unwrap_or_else(|e| e.into_inner());
        let mut found = false;
        if let Some(offer) = st.pending_offers.remove(transfer_id) {
            let _ = offer.decision_tx.send(InboundDecision::Cancel);
            found = true;
        }
        if let Some(tx) = st.cancel_handles.get(transfer_id) {
            let _ = tx.send(true);
            found = true;
        }
        if !found {
            return Err(format!(
                "Aktive Quick-Share-Übertragung `{transfer_id}` nicht gefunden"
            ));
        }
        Ok(st.snapshot())
    }

    pub fn send(
        &self,
        target: String,
        payload: QsSendPayload,
        timeout_secs: Option<u64>,
    ) -> Result<String, String> {
        let mut sources = Sources::default();
        let (plan, file_count, total_bytes, skipped_links) = match payload {
            QsSendPayload::Files { paths } => {
                let pb: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
                let collected = collect_with_sources(&pb, &mut sources)?;
                let count = collected.items.len();
                (
                    OutboundPlan::Files(collected.items),
                    count,
                    collected.total_bytes,
                    collected.skipped_links,
                )
            }
            QsSendPayload::Text { text, title } => {
                let len = text.len() as u64;
                (
                    OutboundPlan::Text {
                        text,
                        title,
                        kind: QsTextKind::Plain,
                    },
                    0,
                    len,
                    Vec::new(),
                )
            }
            QsSendPayload::Url { url, title } => {
                let len = url.len() as u64;
                (
                    OutboundPlan::Text {
                        text: url,
                        title,
                        kind: QsTextKind::Url,
                    },
                    0,
                    len,
                    Vec::new(),
                )
            }
        };

        let (transfer_id, device_name, peer_name, addrs, cancel_rx) = {
            let mut st = self.shared.lock().unwrap_or_else(|e| e.into_inner());
            let (peer_ep, peer_name, addrs) = st.resolve_peer_target(&target)?;
            let tid = st.alloc_id("out");
            let now = now_unix_secs();
            let (cancel_tx, cancel_rx) = watch::channel(false);
            st.cancel_handles.insert(tid.clone(), cancel_tx);
            let note = (!skipped_links.is_empty()).then(|| {
                format!("{} verlinkte Einträge übersprungen", skipped_links.len())
            });
            st.upsert_transfer(QsTransferRecord {
                transfer_id: tid.clone(),
                direction: QsTransferDirection::Outgoing,
                peer_name: peer_name.clone(),
                peer_endpoint_id: peer_ep,
                pin_code: None,
                state: QsTransferState::Connecting,
                total_bytes,
                transferred_bytes: 0,
                file_count,
                started_at_unix: now,
                updated_at_unix: now,
                saved_paths: Vec::new(),
                received_texts: Vec::new(),
                received_wifi: Vec::new(),
                skipped_links,
                note,
                error: None,
            });
            (tid, st.effective_device_name(), peer_name, addrs, cancel_rx)
        };

        let shared = Arc::clone(&self.shared);
        let tid_task = transfer_id.clone();
        let timeout = Duration::from_secs(timeout_secs.unwrap_or(60).clamp(5, 300));
        tokio::spawn(async move {
            let local_ep = match generate_endpoint_id() {
                Ok(id) => id,
                Err(e) => {
                    shared
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .finish_outbound(&tid_task, QsTransferState::Failed, None, Some(e));
                    return;
                }
            };
            let stream = match connect_first_candidate(&addrs).await {
                Ok(s) => s,
                Err(e) => {
                    shared
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .finish_outbound(&tid_task, QsTransferState::Failed, None, Some(e));
                    return;
                }
            };
            let mut cfg = OutboundConfig::new(
                local_ep,
                device_name,
                platform::local_os_type_offline(),
                platform::local_os_type_sharing(),
            );
            cfg.accept_timeout = timeout;
            let mut cb = ServiceOutboundCb {
                shared: Arc::clone(&shared),
                transfer_id: tid_task.clone(),
            };
            match run_with_sources(stream, cfg, plan, &mut cb, cancel_rx, sources).await {
                Ok(OutboundOutcome::Completed { pin_code, .. }) => {
                    shared.lock().unwrap_or_else(|e| e.into_inner()).finish_outbound(
                        &tid_task,
                        QsTransferState::Completed,
                        Some(pin_code),
                        None,
                    );
                }
                Ok(OutboundOutcome::Rejected { pin_code }) => {
                    shared.lock().unwrap_or_else(|e| e.into_inner()).finish_outbound(
                        &tid_task,
                        QsTransferState::Rejected,
                        Some(pin_code),
                        Some(format!("{peer_name} hat die Übertragung abgelehnt")),
                    );
                }
                Ok(OutboundOutcome::TimedOut { pin_code }) => {
                    shared.lock().unwrap_or_else(|e| e.into_inner()).finish_outbound(
                        &tid_task,
                        QsTransferState::TimedOut,
                        Some(pin_code),
                        Some("Zeitüberschreitung beim Warten auf Annahme".into()),
                    );
                }
                Ok(OutboundOutcome::Cancelled { pin_code, reason }) => {
                    shared.lock().unwrap_or_else(|e| e.into_inner()).finish_outbound(
                        &tid_task,
                        QsTransferState::Cancelled,
                        Some(pin_code),
                        Some(reason),
                    );
                }
                Err(e) => {
                    shared.lock().unwrap_or_else(|e| e.into_inner()).finish_outbound(
                        &tid_task,
                        QsTransferState::Failed,
                        None,
                        Some(e),
                    );
                }
            }
        });
        Ok(transfer_id)
    }

    pub async fn shutdown(mut self) {
        {
            let mut st = self.shared.lock().unwrap_or_else(|e| e.into_inner());
            for (_, tx) in st.cancel_handles.drain() {
                let _ = tx.send(true);
            }
            for (_, offer) in st.pending_offers.drain() {
                let _ = offer.decision_tx.send(InboundDecision::Cancel);
            }
        }
        let (ack_tx, ack_rx) = oneshot::channel();
        let _ = self.tx.send(ActorMsg::Shutdown(ack_tx));
        let _ = tokio::time::timeout(Duration::from_secs(5), ack_rx).await;
        if let Some(handle) = self.actor_task.take() {
            let _ = tokio::time::timeout(Duration::from_secs(2), handle).await;
        }
    }

    pub fn has_inbound_capacity(&self) -> bool {
        self.inbound_sem.available_permits() > 0
    }
}
