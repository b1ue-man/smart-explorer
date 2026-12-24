//! Shared state container, lease tracking, transfer history ring buffer,
//! and peer resolution for `QuickShareService`.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tokio::sync::{oneshot, watch};

use crate::quickshare::core::inbound::InboundDecision;
use crate::quickshare::core::settings::QuickShareSettings;
use crate::quickshare::core::types::{
    now_unix_secs, QsBleStatus, QsOfferSummary, QsPeer, QsReceivedText, QsReceivedWifi, QsSnapshot,
    QsTransferDirection, QsTransferRecord, QsTransferState, QsVisibility, MAX_HISTORY_ENTRIES,
    MAX_PENDING_OFFERS,
};

use super::super::platform;

pub struct PendingOfferEntry {
    pub summary: QsOfferSummary,
    pub decision_tx: oneshot::Sender<InboundDecision>,
}

pub struct ServiceSharedState {
    pub settings_path: PathBuf,
    pub(super) settings_writes: std::sync::Arc<std::sync::Mutex<()>>,
    pub(super) settings_load_error: Option<String>,
    pub(super) force_off: bool,
    pub settings: QuickShareSettings,
    pub default_device_name: String,
    pub default_download_dir: PathBuf,
    pub bound_port: Option<u16>,
    pub ble_status: QsBleStatus,
    pub last_error: Option<String>,
    pub leases: HashMap<String, Instant>,
    pub peers: Vec<QsPeer>,
    pub pending_offers: HashMap<String, PendingOfferEntry>,
    pub transfers: Vec<QsTransferRecord>,
    pub cancel_handles: HashMap<String, watch::Sender<bool>>,
    pub next_seq: u64,
}

impl ServiceSharedState {
    pub fn new(settings_path: PathBuf, settings: QuickShareSettings, default_device_name: String) -> Self {
        let default_download_dir = platform::default_download_dir();
        Self {
            settings_path,
            settings_writes: Default::default(),
            settings_load_error: None,
            force_off: false,
            settings,
            default_device_name,
            default_download_dir,
            bound_port: None,
            ble_status: QsBleStatus::Inactive,
            last_error: None,
            leases: HashMap::new(),
            peers: Vec::new(),
            pending_offers: HashMap::new(),
            transfers: Vec::new(),
            cancel_handles: HashMap::new(),
            next_seq: 1,
        }
    }

    pub fn alloc_id(&mut self, prefix: &str) -> String {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.wrapping_add(1).max(1);
        let mut rnd = [0u8; 3];
        let _ = getrandom::getrandom(&mut rnd);
        format!("{prefix}-{seq}-{:02x}{:02x}{:02x}", rnd[0], rnd[1], rnd[2])
    }

    pub fn effective_device_name(&self) -> String {
        self.settings
            .device_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&self.default_device_name)
            .to_string()
    }

    pub fn effective_download_dir(&self) -> PathBuf {
        self.settings
            .download_dir
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| self.default_download_dir.clone())
    }

    pub fn renew_lease(&mut self, client_id: String, ttl_secs: u64) {
        let clamped = ttl_secs.clamp(5, 60);
        self.leases
            .insert(client_id, Instant::now() + Duration::from_secs(clamped));
    }

    pub fn release_lease(&mut self, client_id: &str) -> bool {
        self.leases.remove(client_id).is_some()
    }

    pub fn sweep_expired_leases(&mut self) -> bool {
        let now = Instant::now();
        let before = self.leases.len();
        self.leases.retain(|_, exp| *exp > now);
        self.leases.len() != before
    }

    pub fn has_active_leases(&self) -> bool {
        let now = Instant::now();
        self.leases.values().any(|exp| *exp > now)
    }

    pub(super) fn visibility(&self, now: u64) -> QsVisibility {
        if self.force_off {
            QsVisibility::Off
        } else {
            self.settings.effective_visibility(now)
        }
    }

    /// Expires `Visibility::Temporary` if its absolute deadline has passed.
    /// Does NOT touch in-flight transfers or already-open pending offers (`B9`).
    pub fn sweep_temporary_visibility(&mut self) -> bool {
        let now = now_unix_secs();
        if let QsVisibility::Temporary { until_unix } = self.settings.visibility {
            if until_unix <= now {
                self.settings.visibility = QsVisibility::Off;
                // Never wait on an editor while holding the state mutex.
                // The editor normalizes expired settings before writing.
                if let Ok(_guard) = self.settings_writes.try_lock() {
                    if let Err(error) = self.settings.save_to(&self.settings_path) {
                        self.last_error = Some(error);
                    }
                }
                return true;
            }
        }
        false
    }

    pub fn register_offer(
        &mut self,
        offer: QsOfferSummary,
        decision_tx: oneshot::Sender<InboundDecision>,
    ) -> Result<(), String> {
        if self.pending_offers.len() >= MAX_PENDING_OFFERS {
            return Err(format!(
                "Zu viele offene Quick-Share-Angebote gleichzeitig (Limit {MAX_PENDING_OFFERS})"
            ));
        }
        let tid = offer.offer_id.clone();
        let now = now_unix_secs();
        let rec = QsTransferRecord {
            transfer_id: tid.clone(),
            direction: QsTransferDirection::Incoming,
            peer_name: offer.sender_name.clone(),
            peer_endpoint_id: String::new(),
            pin_code: Some(offer.pin_code.clone()),
            state: QsTransferState::WaitingForAccept,
            total_bytes: offer.total_bytes,
            transferred_bytes: 0,
            file_count: offer.files.len(),
            started_at_unix: now,
            updated_at_unix: now,
            saved_paths: Vec::new(),
            received_texts: Vec::new(),
            received_wifi: Vec::new(),
            skipped_links: Vec::new(),
            note: None,
            error: None,
        };
        self.upsert_transfer(rec);
        self.pending_offers.insert(
            tid,
            PendingOfferEntry {
                summary: offer,
                decision_tx,
            },
        );
        Ok(())
    }

    pub fn resolve_peer_target(&self, target: &str) -> Result<(String, String, Vec<SocketAddr>), String> {
        let trimmed = target.trim();
        if trimmed.is_empty() {
            return Err("Zielgerät darf nicht leer sein".into());
        }
        // Direct SocketAddr support (used for tests or explicit LAN ip:port)
        if let Ok(addr) = trimmed.parse::<SocketAddr>() {
            return Ok((String::new(), trimmed.to_string(), vec![addr]));
        }
        if let Some(peer) = self.peers.iter().find(|p| p.endpoint_id == trimmed) {
            return Ok((
                peer.endpoint_id.clone(),
                peer.name.clone(),
                peer.addresses.clone(),
            ));
        }
        let id_ci: Vec<&QsPeer> = self
            .peers
            .iter()
            .filter(|p| p.endpoint_id.eq_ignore_ascii_case(trimmed))
            .collect();
        if id_ci.len() == 1 {
            let p = id_ci[0];
            return Ok((p.endpoint_id.clone(), p.name.clone(), p.addresses.clone()));
        }
        let name_matches: Vec<&QsPeer> = self
            .peers
            .iter()
            .filter(|p| p.name.eq_ignore_ascii_case(trimmed))
            .collect();
        match name_matches.len() {
            1 => {
                let p = name_matches[0];
                Ok((p.endpoint_id.clone(), p.name.clone(), p.addresses.clone()))
            }
            0 => Err(format!(
                "Quick-Share-Ziel `{trimmed}` nicht gefunden; erst Geräte suchen (`se quickshare devices`)"
            )),
            n => Err(format!(
                "Gerätename `{trimmed}` ist mehrdeutig ({n} Treffer); bitte eindeutige endpoint_id verwenden"
            )),
        }
    }

    pub fn upsert_transfer(&mut self, record: QsTransferRecord) {
        if let Some(existing) = self
            .transfers
            .iter_mut()
            .find(|t| t.transfer_id == record.transfer_id)
        {
            *existing = record;
        } else {
            self.transfers.push(record);
        }
        self.trim_history();
    }

    pub fn update_transfer(&mut self, transfer_id: &str, f: impl FnOnce(&mut QsTransferRecord)) {
        if let Some(rec) = self
            .transfers
            .iter_mut()
            .find(|t| t.transfer_id == transfer_id)
        {
            f(rec);
            rec.updated_at_unix = now_unix_secs();
        }
        self.trim_history();
    }

    pub fn finish_inbound(
        &mut self,
        transfer_id: &str,
        state: QsTransferState,
        saved_paths: Vec<PathBuf>,
        received_texts: Vec<QsReceivedText>,
        received_wifi: Vec<QsReceivedWifi>,
        error: Option<String>,
    ) {
        self.pending_offers.remove(transfer_id);
        self.cancel_handles.remove(transfer_id);
        self.update_transfer(transfer_id, |rec| {
            rec.state = state;
            if state == QsTransferState::Completed {
                rec.transferred_bytes = rec.total_bytes;
            }
            // Preserve item callbacks when the session returns no final list.
            if !saved_paths.is_empty() {
                rec.saved_paths = saved_paths.into_iter()
                    .map(|p| p.to_string_lossy().into_owned())
                    .collect();
            }
            if !received_texts.is_empty() {
                rec.received_texts = received_texts;
            }
            if !received_wifi.is_empty() {
                rec.received_wifi = received_wifi;
            }
            rec.error = error;
        });
    }

    pub fn finish_outbound(
        &mut self,
        transfer_id: &str,
        state: QsTransferState,
        pin_code: Option<String>,
        error: Option<String>,
    ) {
        self.cancel_handles.remove(transfer_id);
        self.update_transfer(transfer_id, |rec| {
            rec.state = state;
            if let Some(pin) = pin_code {
                rec.pin_code = Some(pin);
            }
            if state == QsTransferState::Completed {
                rec.transferred_bytes = rec.total_bytes;
            }
            rec.error = error;
        });
    }

    fn trim_history(&mut self) {
        if self.transfers.len() <= MAX_HISTORY_ENTRIES {
            return;
        }
        let mut excess = self.transfers.len() - MAX_HISTORY_ENTRIES;
        self.transfers.retain(|t| {
            if excess > 0 && t.state.is_terminal() {
                excess -= 1;
                false
            } else {
                true
            }
        });
    }

    pub fn snapshot(&self) -> QsSnapshot {
        let now = now_unix_secs();
        let vis = self.visibility(now);
        let discovering = self.has_active_leases();
        let running = self.bound_port.is_some() || discovering;
        let mut pending: Vec<QsOfferSummary> = self
            .pending_offers
            .values()
            .map(|e| e.summary.clone())
            .collect();
        pending.sort_by_key(|o| o.received_at_unix);
        QsSnapshot {
            running,
            visibility: vis,
            device_name: self.effective_device_name(),
            download_dir: self.effective_download_dir().to_string_lossy().into_owned(),
            configured_port: self.settings.listen_port,
            bound_port: self.bound_port,
            ble_enabled: self.settings.ble_enabled,
            ble_status: self.ble_status.clone(),
            firewall_note: platform::firewall_note(self.bound_port, self.settings.listen_port),
            discovering,
            active_lease_count: self.leases.len(),
            peers: self.peers.clone(),
            pending_offers: pending,
            transfers: self.transfers.clone(),
            last_error: self.settings_load_error.clone().or_else(|| self.last_error.clone()),
        }
    }
}
