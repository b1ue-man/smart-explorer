//! Background actor, dual-stack TCP accept loop, mDNS/BLE reconciliation,
//! and inbound/outbound transfer callbacks for `QuickShareService`.

use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{mpsc, oneshot, watch, Semaphore};
use tokio::task::JoinHandle;

use crate::quickshare::core::endpoint_info::generate_endpoint_id;
use crate::quickshare::core::inbound::{
    run_inbound_session, InboundCallbacks, InboundConfig, InboundDecision, InboundOutcome,
};
use crate::quickshare::core::outbound::OutboundCallbacks;
use crate::quickshare::core::types::{
    now_unix_secs, QsBleMode, QsOfferSummary, QsTextKind, QsTransferState,
};

use super::super::platform;
use super::ble::BleAdvertiser;
use super::framing::bind_dual_stack_listener;
use super::mdns::MdnsManager;
use super::service_state::ServiceSharedState;
use super::staging::FsInboundStorage;

#[derive(Debug)]
pub(super) enum ActorMsg {
    Reconcile,
    Shutdown(oneshot::Sender<()>),
}

struct ActiveListener {
    configured_port: Option<u16>,
    device_name: String,
    accept_task: JoinHandle<()>,
}

pub(super) async fn run_actor(
    shared: Arc<Mutex<ServiceSharedState>>,
    inbound_sem: Arc<Semaphore>,
    mut rx: mpsc::UnboundedReceiver<ActorMsg>,
) {
    let mut mdns = MdnsManager::new();
    let mut ble = BleAdvertiser::new();
    let mut listener: Option<ActiveListener> = None;
    let mut browsing = false;
    let mut tick = tokio::time::interval(Duration::from_millis(500));

    loop {
        tokio::select! {
            msg = rx.recv() => {
                match msg {
                    Some(ActorMsg::Reconcile) => {
                        reconcile(&shared, &inbound_sem, &mut mdns, &mut ble, &mut listener, &mut browsing).await;
                    }
                    Some(ActorMsg::Shutdown(ack)) => {
                        if let Some(l) = listener.take() {
                            l.accept_task.abort();
                        }
                        mdns.shutdown();
                        ble.stop().await;
                        let _ = ack.send(());
                        break;
                    }
                    None => {
                        if let Some(l) = listener.take() {
                            l.accept_task.abort();
                        }
                        mdns.shutdown();
                        ble.stop().await;
                        break;
                    }
                }
            }
            _ = tick.tick() => {
                let mut need_reconcile = false;
                {
                    let mut st = shared.lock().unwrap_or_else(|e| e.into_inner());
                    if st.sweep_expired_leases() || st.sweep_temporary_visibility() {
                        need_reconcile = true;
                    }
                }
                if browsing && mdns.poll_events() {
                    let peers = mdns.peers_sorted();
                    shared.lock().unwrap_or_else(|e| e.into_inner()).peers = peers;
                }
                if need_reconcile {
                    reconcile(&shared, &inbound_sem, &mut mdns, &mut ble, &mut listener, &mut browsing).await;
                }
            }
        }
    }
}

async fn reconcile(
    shared: &Arc<Mutex<ServiceSharedState>>,
    inbound_sem: &Arc<Semaphore>,
    mdns: &mut MdnsManager,
    ble: &mut BleAdvertiser,
    listener: &mut Option<ActiveListener>,
    browsing: &mut bool,
) {
    let (visible, discovering, device_name, cfg_port, ble_enabled) = {
        let mut st = shared.lock().unwrap_or_else(|e| e.into_inner());
        st.sweep_expired_leases();
        st.sweep_temporary_visibility();
        let now = now_unix_secs();
        let vis = st.settings.effective_visibility(now).is_active_at(now);
        (
            vis,
            st.has_active_leases(),
            st.effective_device_name(),
            st.settings.listen_port,
            st.settings.ble_enabled,
        )
    };

    let need_restart = match listener {
        Some(l) if visible => l.configured_port != cfg_port || l.device_name != device_name,
        _ => false,
    };
    if (!visible || need_restart) && listener.is_some() {
        if let Some(l) = listener.take() {
            l.accept_task.abort();
        }
        mdns.stop_advertising();
        shared.lock().unwrap_or_else(|e| e.into_inner()).bound_port = None;
    }
    if visible && listener.is_none() {
        let bind_port = cfg_port.unwrap_or(0);
        match bind_dual_stack_listener(bind_port) {
            Ok((tcp, bound_port)) => {
                let endpoint_id = generate_endpoint_id().unwrap_or_else(|_| "SE01".into());
                if let Err(err) = mdns.start_advertising(&endpoint_id, &device_name, bound_port) {
                    shared.lock().unwrap_or_else(|e| e.into_inner()).last_error = Some(err);
                }
                let shared_acc = Arc::clone(shared);
                let sem_acc = Arc::clone(inbound_sem);
                let accept_task = tokio::spawn(async move {
                    loop {
                        let Ok((stream, _peer)) = tcp.accept().await else {
                            break;
                        };
                        let _ = stream.set_nodelay(true);
                        let Ok(permit) = Arc::clone(&sem_acc).try_acquire_owned() else {
                            drop(stream);
                            continue;
                        };
                        let s_conn = Arc::clone(&shared_acc);
                        tokio::spawn(async move {
                            let _permit = permit;
                            handle_inbound_connection(s_conn, stream).await;
                        });
                    }
                });
                shared.lock().unwrap_or_else(|e| e.into_inner()).bound_port = Some(bound_port);
                *listener = Some(ActiveListener {
                    configured_port: cfg_port,
                    device_name,
                    accept_task,
                });
            }
            Err(err) => {
                let mut st = shared.lock().unwrap_or_else(|e| e.into_inner());
                st.bound_port = None;
                st.last_error = Some(err);
            }
        }
    }

    if discovering && !*browsing {
        match mdns.start_browsing() {
            Ok(()) => *browsing = true,
            Err(err) => shared.lock().unwrap_or_else(|e| e.into_inner()).last_error = Some(err),
        }
    } else if !discovering && *browsing {
        mdns.stop_browsing();
        *browsing = false;
        shared.lock().unwrap_or_else(|e| e.into_inner()).peers.clear();
    }

    let desired_ble = if !ble_enabled {
        None
    } else if discovering {
        Some(QsBleMode::Notify)
    } else if visible {
        Some(QsBleMode::Silent)
    } else {
        None
    };
    ble.set_mode(desired_ble).await;
    shared.lock().unwrap_or_else(|e| e.into_inner()).ble_status = ble.status();
}

async fn handle_inbound_connection(
    shared: Arc<Mutex<ServiceSharedState>>,
    stream: tokio::net::TcpStream,
) {
    let (tid, download_dir, cancel_rx) = {
        let mut st = shared.lock().unwrap_or_else(|e| e.into_inner());
        let tid = st.alloc_id("in");
        let dir = st.effective_download_dir();
        let (tx, rx) = watch::channel(false);
        st.cancel_handles.insert(tid.clone(), tx);
        (tid, dir, rx)
    };
    let cfg = InboundConfig::new(
        tid.clone(),
        platform::local_os_type_offline(),
        platform::local_os_type_sharing(),
    );
    let storage = FsInboundStorage::new(download_dir);
    let mut cb = ServiceInboundCb {
        shared: Arc::clone(&shared),
        transfer_id: tid.clone(),
    };
    match run_inbound_session(stream, cfg, storage, &mut cb, cancel_rx).await {
        Ok(InboundOutcome::Completed {
            saved_paths,
            received_texts,
            received_wifi,
            ..
        }) => {
            shared.lock().unwrap_or_else(|e| e.into_inner()).finish_inbound(
                &tid,
                QsTransferState::Completed,
                saved_paths,
                received_texts,
                received_wifi,
                None,
            );
        }
        Ok(InboundOutcome::Rejected { .. }) => {
            shared.lock().unwrap_or_else(|e| e.into_inner()).finish_inbound(
                &tid,
                QsTransferState::Rejected,
                Vec::new(),
                Vec::new(),
                Vec::new(),
                None,
            );
        }
        Ok(InboundOutcome::TimedOut { .. }) => {
            shared.lock().unwrap_or_else(|e| e.into_inner()).finish_inbound(
                &tid,
                QsTransferState::TimedOut,
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Some("Zeitüberschreitung beim Warten auf Bestätigung".into()),
            );
        }
        Ok(InboundOutcome::Cancelled { reason, .. }) => {
            shared.lock().unwrap_or_else(|e| e.into_inner()).finish_inbound(
                &tid,
                QsTransferState::Cancelled,
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Some(reason),
            );
        }
        Err(e) => {
            shared.lock().unwrap_or_else(|e| e.into_inner()).finish_inbound(
                &tid,
                QsTransferState::Failed,
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Some(e),
            );
        }
    }
}

struct ServiceInboundCb {
    shared: Arc<Mutex<ServiceSharedState>>,
    transfer_id: String,
}

impl InboundCallbacks for ServiceInboundCb {
    fn on_offer(&mut self, offer: QsOfferSummary) -> oneshot::Receiver<InboundDecision> {
        let (tx, rx) = oneshot::channel();
        let notify_body = format_offer_notification(&offer);
        let registered = self
            .shared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .register_offer(offer, tx);
        if registered.is_ok() {
            crate::notify_desktop::notify_access("Smart Explorer · Quick Share", &notify_body);
        }
        rx
    }

    fn on_progress(&mut self, transferred_bytes: u64, total_bytes: u64) {
        self.shared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .update_transfer(&self.transfer_id, |rec| {
                rec.state = QsTransferState::InProgress;
                rec.transferred_bytes = transferred_bytes;
                rec.total_bytes = total_bytes;
            });
    }
}

pub(super) struct ServiceOutboundCb {
    pub shared: Arc<Mutex<ServiceSharedState>>,
    pub transfer_id: String,
}

impl OutboundCallbacks for ServiceOutboundCb {
    fn on_pin_ready(&mut self, pin_code: &str) {
        self.shared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .update_transfer(&self.transfer_id, |rec| {
                rec.pin_code = Some(pin_code.to_string());
                rec.state = QsTransferState::WaitingForAccept;
            });
    }

    fn on_progress(&mut self, transferred_bytes: u64, total_bytes: u64) {
        self.shared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .update_transfer(&self.transfer_id, |rec| {
                rec.state = QsTransferState::InProgress;
                rec.transferred_bytes = transferred_bytes;
                rec.total_bytes = total_bytes;
            });
    }
}

/// Formats a desktop notification for an incoming offer; never includes Wi-Fi passwords (`B8`).
fn format_offer_notification(offer: &QsOfferSummary) -> String {
    let what = if !offer.files.is_empty() {
        format!("{} Datei(en)", offer.files.len())
    } else if let Some(ssid) = &offer.wifi_ssid {
        format!("WLAN „{ssid}“")
    } else if offer.text_kind == Some(QsTextKind::Url) {
        "Link".into()
    } else {
        "Text".into()
    };
    format!(
        "{} möchte {what} senden · PIN {}",
        offer.sender_name, offer.pin_code
    )
}
