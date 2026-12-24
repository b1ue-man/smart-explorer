//! Off-thread daemon-IPC state and send-dialog state for Desktop GUI Quick Share.
//!
//! Strictly respects `background: bool` (matching `DriveState::new(background)`):
//! neither `App::new_for_gui_task()` nor `App::new_for_copy_task()` spawns
//! threads, dials the daemon, or activates mDNS/BLE.

use std::collections::HashSet;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

use crate::daemon::{
    quickshare_accept_offer, quickshare_cancel_transfer, quickshare_offline_snapshot,
    quickshare_reject_offer, quickshare_release_discovery_lease, quickshare_renew_discovery_lease,
    quickshare_send, quickshare_set_visibility, quickshare_status_peek, quickshare_update_settings,
    QsSettingPatch,
};
use crate::quickshare::{
    now_unix_secs, QsSendPayload, QsSnapshot, QsVisibility, DISCOVERY_LEASE_TTL_SECS,
};

const ACTIVE_POLL_INTERVAL: Duration = Duration::from_millis(750);
const IDLE_POLL_INTERVAL: Duration = Duration::from_secs(3);
const LEASE_RENEW_INTERVAL: Duration = Duration::from_secs(15);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) enum QsSendMode {
    #[default]
    Files,
    Text,
    Url,
}

#[derive(Default)]
pub(in crate::app) struct QsSendDialogState {
    pub(in crate::app) open: bool,
    pub(in crate::app) mode: QsSendMode,
    pub(in crate::app) paths: Vec<String>,
    pub(in crate::app) text: String,
    pub(in crate::app) url: String,
    pub(in crate::app) title: String,
    pub(in crate::app) selected_target: Option<String>,
    pub(in crate::app) active_transfer_id: Option<String>,
    pub(in crate::app) validation_error: Option<String>,
}

pub(in crate::app) enum QuickShareCmdResult {
    Snapshot(Result<QsSnapshot, String>),
    SendStarted(Result<(String, QsSnapshot), String>),
}

pub(in crate::app) struct QuickShareUiState {
    background: bool,
    client_id: String,
    pub(in crate::app) snapshot: QsSnapshot,
    pub(in crate::app) last_error: Option<String>,
    pub(in crate::app) section_expanded: bool,
    poll_rx: Option<Receiver<Result<Option<QsSnapshot>, String>>>,
    cmd_rx: Option<Receiver<QuickShareCmdResult>>,
    next_poll_at: Instant,
    discovery_lease_held: bool,
    next_lease_renew_at: Instant,
    pub(in crate::app) draft_device_name: String,
    pub(in crate::app) draft_download_dir: String,
    pub(in crate::app) draft_port: String,
    pub(in crate::app) draft_ble_enabled: bool,
    drafts_initialized: bool,
    pub(in crate::app) draft_dirty: bool,
    pub(in crate::app) revealed_wifi: HashSet<String>,
    pub(in crate::app) send_dialog: QsSendDialogState,
}

impl QuickShareUiState {
    pub(in crate::app) fn new(background: bool) -> Self {
        let gui_task = std::env::var("SMART_EXPLORER_GUI_TASK").as_deref() == Ok("1");
        let enabled = background && !gui_task;
        let snapshot = if enabled {
            quickshare_offline_snapshot()
        } else {
            QsSnapshot {
                firewall_note: crate::quickshare::firewall_note(None, None),
                ..Default::default()
            }
        };
        let mut state = Self {
            background: enabled,
            client_id: format!("gui-{}", std::process::id()),
            snapshot,
            last_error: None,
            section_expanded: false,
            poll_rx: None,
            cmd_rx: None,
            next_poll_at: Instant::now(),
            discovery_lease_held: false,
            next_lease_renew_at: Instant::now(),
            draft_device_name: String::new(),
            draft_download_dir: String::new(),
            draft_port: String::new(),
            draft_ble_enabled: true,
            drafts_initialized: false,
            draft_dirty: false,
            revealed_wifi: HashSet::new(),
            send_dialog: QsSendDialogState::default(),
        };
        state.sync_drafts_from_snapshot();
        state
    }

    #[cfg(test)]
    pub(in crate::app) fn background_enabled(&self) -> bool {
        self.background
    }

    pub(in crate::app) fn is_active(&self) -> bool {
        if !self.background {
            return false;
        }
        let now = now_unix_secs();
        self.snapshot.visibility.is_active_at(now)
            || self.snapshot.discovering
            || !self.snapshot.pending_offers.is_empty()
            || self
                .snapshot
                .transfers
                .iter()
                .any(|t| !t.state.is_terminal())
            || self.send_dialog.open
            || self.cmd_rx.is_some()
            || self.poll_rx.is_some()
    }

    pub(in crate::app) fn sync_drafts_from_snapshot(&mut self) {
        if self.drafts_initialized && self.draft_dirty {
            return;
        }
        self.draft_device_name = self.snapshot.device_name.clone();
        self.draft_download_dir = self.snapshot.download_dir.clone();
        self.draft_port = self
            .snapshot
            .configured_port
            .map(|p| p.to_string())
            .unwrap_or_default();
        self.draft_ble_enabled = self.snapshot.ble_enabled;
        self.drafts_initialized = true;
    }

    pub(in crate::app) fn drain(&mut self, settings_network_visible: bool) {
        if !self.background {
            return;
        }
        if let Some(rx) = &self.cmd_rx {
            match rx.try_recv() {
                Ok(result) => {
                    self.cmd_rx = None;
                    match result {
                        QuickShareCmdResult::Snapshot(Ok(snap)) => {
                            self.last_error = snap.last_error.clone();
                            self.snapshot = snap;
                            self.sync_drafts_from_snapshot();
                        }
                        QuickShareCmdResult::Snapshot(Err(err)) => {
                            self.last_error = Some(err);
                        }
                        QuickShareCmdResult::SendStarted(Ok((tid, snap))) => {
                            self.last_error = snap.last_error.clone();
                            self.snapshot = snap;
                            self.send_dialog.active_transfer_id = Some(tid);
                            self.send_dialog.validation_error = None;
                        }
                        QuickShareCmdResult::SendStarted(Err(err)) => {
                            self.send_dialog.validation_error = Some(err.clone());
                            self.last_error = Some(err);
                        }
                    }
                    self.next_poll_at = Instant::now() + ACTIVE_POLL_INTERVAL;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    self.cmd_rx = None;
                    let err = "Quick-Share-Aktion wurde unerwartet beendet.".to_string();
                    if self.send_dialog.open {
                        self.send_dialog.validation_error = Some(err.clone());
                    }
                    self.last_error = Some(err);
                    self.next_poll_at = Instant::now() + IDLE_POLL_INTERVAL;
                }
            }
        }
        if let Some(rx) = &self.poll_rx {
            match rx.try_recv() {
                Ok(result) => {
                    self.poll_rx = None;
                    match result {
                        Ok(Some(snap)) => {
                            self.last_error = snap.last_error.clone();
                            self.snapshot = snap;
                            self.sync_drafts_from_snapshot();
                        }
                        Ok(None) => {
                            let offline = quickshare_offline_snapshot();
                            self.snapshot = offline;
                            self.sync_drafts_from_snapshot();
                        }
                        Err(err) => {
                            self.last_error = Some(err);
                        }
                    }
                    let cadence = if self.is_active() {
                        ACTIVE_POLL_INTERVAL
                    } else {
                        IDLE_POLL_INTERVAL
                    };
                    self.next_poll_at = Instant::now() + cadence;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    self.poll_rx = None;
                    self.last_error =
                        Some("Quick-Share-Statusabfrage wurde unerwartet beendet.".to_string());
                    self.next_poll_at = Instant::now() + IDLE_POLL_INTERVAL;
                }
            }
        }

        let wants_discovery =
            (settings_network_visible && self.section_expanded) || self.send_dialog.open;
        let now = Instant::now();
        if wants_discovery && self.cmd_rx.is_none() {
            if !self.discovery_lease_held || now >= self.next_lease_renew_at {
                self.discovery_lease_held = true;
                self.next_lease_renew_at = now + LEASE_RENEW_INTERVAL;
                let client_id = self.client_id.clone();
                self.spawn_cmd(move || {
                    QuickShareCmdResult::Snapshot(quickshare_renew_discovery_lease(
                        client_id,
                        Some(DISCOVERY_LEASE_TTL_SECS),
                    ))
                });
            }
        } else if !wants_discovery && self.discovery_lease_held {
            self.discovery_lease_held = false;
            let client_id = self.client_id.clone();
            let _ = std::thread::Builder::new()
                .name("qs-lease-release".into())
                .spawn(move || {
                    let _ = quickshare_release_discovery_lease(client_id);
                });
        }

        if self.poll_rx.is_none() && self.cmd_rx.is_none() && now >= self.next_poll_at {
            let (tx, rx) = mpsc::channel();
            match std::thread::Builder::new()
                .name("qs-poll".into())
                .spawn(move || {
                    let _ = tx.send(quickshare_status_peek());
                }) {
                Ok(_) => self.poll_rx = Some(rx),
                Err(error) => {
                    self.last_error = Some(format!(
                        "Quick-Share-Statusabfrage konnte nicht starten: {error}"
                    ));
                    self.next_poll_at = Instant::now() + IDLE_POLL_INTERVAL;
                }
            }
        }
    }

    pub(in crate::app) fn release_lease_on_exit(&mut self) {
        if self.background && self.discovery_lease_held {
            self.discovery_lease_held = false;
            let client_id = self.client_id.clone();
            let (tx, rx) = mpsc::sync_channel(1);
            if std::thread::Builder::new()
                .name("qs-lease-exit".into())
                .spawn(move || {
                    let _ = quickshare_release_discovery_lease(client_id);
                    let _ = tx.send(());
                })
                .is_ok()
            {
                let _ = rx.recv_timeout(Duration::from_millis(250));
            }
        }
    }

    fn spawn_cmd(&mut self, f: impl FnOnce() -> QuickShareCmdResult + Send + 'static) {
        if !self.background {
            return;
        }
        let (tx, rx) = mpsc::channel();
        match std::thread::Builder::new()
            .name("qs-cmd".into())
            .spawn(move || {
                let _ = tx.send(f());
            }) {
            Ok(_) => self.cmd_rx = Some(rx),
            Err(error) => {
                let msg = format!("Quick-Share-Aktion konnte nicht starten: {error}");
                if self.send_dialog.open {
                    self.send_dialog.validation_error = Some(msg.clone());
                }
                self.last_error = Some(msg);
            }
        }
    }

    pub(in crate::app) fn set_visibility(&mut self, visibility: QsVisibility) {
        self.last_error = None;
        self.spawn_cmd(move || {
            QuickShareCmdResult::Snapshot(quickshare_set_visibility(visibility))
        });
    }

    pub(in crate::app) fn save_settings(&mut self) {
        let trimmed_port = self.draft_port.trim();
        let port_patch = if trimmed_port.is_empty() || trimmed_port.eq_ignore_ascii_case("auto") {
            QsSettingPatch::Clear
        } else {
            match trimmed_port.parse::<u16>() {
                Ok(p) if p >= 1024 => QsSettingPatch::Set(p),
                _ => {
                    self.last_error =
                        Some("Ungültiger Port: erlaubt sind 1024..=65535 oder leer/auto".into());
                    return;
                }
            }
        };
        let dn = self.draft_device_name.trim().to_string();
        let dn_patch = if dn.is_empty() {
            QsSettingPatch::Clear
        } else {
            QsSettingPatch::Set(dn)
        };
        let dd = self.draft_download_dir.trim().to_string();
        let dd_patch = if dd.is_empty() {
            QsSettingPatch::Clear
        } else {
            QsSettingPatch::Set(dd)
        };
        let ble = Some(self.draft_ble_enabled);
        self.draft_dirty = false;
        self.last_error = None;
        self.spawn_cmd(move || {
            QuickShareCmdResult::Snapshot(quickshare_update_settings(dn_patch, dd_patch, port_patch, ble))
        });
    }

    pub(in crate::app) fn accept_offer(&mut self, offer_id: String) {
        self.last_error = None;
        self.spawn_cmd(move || {
            QuickShareCmdResult::Snapshot(quickshare_accept_offer(offer_id, None))
        });
    }

    pub(in crate::app) fn reject_offer(&mut self, offer_id: String) {
        self.last_error = None;
        self.spawn_cmd(move || QuickShareCmdResult::Snapshot(quickshare_reject_offer(offer_id)));
    }

    pub(in crate::app) fn cancel_transfer(&mut self, transfer_id: String) {
        self.last_error = None;
        self.spawn_cmd(move || {
            QuickShareCmdResult::Snapshot(quickshare_cancel_transfer(transfer_id))
        });
    }

    pub(in crate::app) fn start_send(&mut self, target: String, payload: QsSendPayload) {
        self.last_error = None;
        self.send_dialog.validation_error = None;
        self.spawn_cmd(move || {
            QuickShareCmdResult::SendStarted(quickshare_send(target, payload, Some(60)))
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disconnected_poll_and_cmd_channels_clear_receivers_and_stop_active_repaint() {
        let mut state = QuickShareUiState::new(false);
        state.background = true;
        state.next_poll_at = Instant::now() + Duration::from_secs(60);

        let (poll_tx, poll_rx) = mpsc::channel();
        drop(poll_tx);
        state.poll_rx = Some(poll_rx);
        assert!(state.is_active());

        state.drain(false);
        assert!(state.poll_rx.is_none());
        assert!(!state.is_active());
        assert!(state
            .last_error
            .as_deref()
            .is_some_and(|e| e.contains("unerwartet beendet")));

        state.last_error = None;
        state.send_dialog.open = true;
        state.discovery_lease_held = true;
        state.next_lease_renew_at = Instant::now() + Duration::from_secs(60);
        let (cmd_tx, cmd_rx) = mpsc::channel();
        drop(cmd_tx);
        state.cmd_rx = Some(cmd_rx);
        state.next_poll_at = Instant::now() + Duration::from_secs(60);
        state.drain(false);
        assert!(state.cmd_rx.is_none());
        assert!(state.send_dialog.validation_error.is_some());
        state.send_dialog.open = false;
        assert!(!state.is_active());
    }
}
