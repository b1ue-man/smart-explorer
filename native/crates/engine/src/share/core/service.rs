use crossbeam_channel::{bounded, unbounded, Receiver};
use std::collections::HashSet;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::backend::{PeerBackend, ShareIrohNode};
use super::core::{eio, now_secs};
use super::direct_reciprocal_coordinator::DirectReciprocalCoordinator;
use super::direct_reciprocal_transport::shared_direct_repair_store;
use super::direct_repair_store_adapter::DirectRepairRelationStoreAdapter;
use super::discovery_exchange_port_impl::DiscoveryExchangePortImpl;
use super::discovery_relation_store_adapter::SystemRelationStore;
use super::discovery_signal_port::direct_peer_from_identity;
use super::identity::ShareIdentity;
use super::profiles::ShareProfiles;
use super::types::{
    ExecGrantTarget, PeerEndpoint, PeerOpenTarget, PendingShareCmd, ShareAuthState, ShareCmd,
    ShareCmdResult, ShareEvent, ShareScope, ShareStatus,
};

pub struct ShareService {
    pub events: Receiver<ShareEvent>,
    pub(super) cmds: super::types::CmdTx,
    pub identity: ShareIdentity,
    pub listen_port: u16,
    pub(super) auth: Arc<Mutex<ShareAuthState>>,
    pub(super) iroh: Arc<ShareIrohNode>,
    pub(super) stopped: Arc<AtomicBool>,
    pub(super) reciprocal: Arc<DirectReciprocalCoordinator>,
    pub(super) server: String,
    pub(super) profile_home: Option<String>,
    pub(super) owner: bool,
}

impl ShareService {
    pub fn update_lan_link_host(
        &self,
        facts: super::lan_link_facts::LanLinkHostFacts,
    ) -> io::Result<()> {
        self.iroh.update_lan_link_host(facts)
    }

    pub fn lan_link_snapshot(&self) -> Vec<super::lan_link_facts::AuthenticatedLanFact> {
        self.iroh.lan_link_snapshot()
    }

    pub fn cmd(&self, c: ShareCmd) -> Result<ShareCmdResult, String> {
        const ACK_TIMEOUT: Duration = Duration::from_secs(5);
        let is_stop = matches!(&c, ShareCmd::Stop);
        let stop_barrier = if is_stop {
            self.iroh.stop_sharing().map_err(|error| error.to_string())
        } else {
            Ok(())
        };
        let (acknowledge, acknowledged) = bounded(1);
        let expires_at = Instant::now() + ACK_TIMEOUT;
        let send_result = self.cmds.send(PendingShareCmd {
            command: c,
            acknowledgement: acknowledge,
            expires_at,
        });
        let command_result = match send_result {
            Ok(()) => match acknowledged.recv_timeout(ACK_TIMEOUT) {
                Ok(result) => result,
                Err(error) => Err(format!("Share-Kommando nicht bestaetigt: {error}")),
            },
            Err(error) => Err(format!(
                "Share-Kommando konnte nicht zugestellt werden: {error}"
            )),
        };
        let result = match (stop_barrier, command_result) {
            (Ok(()), result) => result,
            (Err(barrier), Ok(_)) => Err(format!("Share-Stopbarriere: {barrier}")),
            (Err(barrier), Err(command)) => {
                Err(format!("Share-Stopbarriere: {barrier}; {command}"))
            }
        };
        if is_stop {
            self.stopped.store(true, Ordering::Relaxed);
            self.iroh.wake_signal_worker();
        }
        result
    }

    pub fn enable_exec(
        &self,
        target: ExecGrantTarget,
    ) -> Result<super::exec_grant_runtime::ExecGrantMutation, String> {
        self.exec_grant_command(ShareCmd::EnableExec { target })
    }

    pub fn disable_exec(
        &self,
        target: ExecGrantTarget,
    ) -> Result<super::exec_grant_runtime::ExecGrantMutation, String> {
        self.exec_grant_command(ShareCmd::DisableExec { target })
    }

    pub fn apply_persisted_exec_grant(
        &self,
        target: ExecGrantTarget,
        principal: super::exec_types::ExecPrincipal,
        policy: super::exec_policy::ExecGrant,
    ) -> Result<super::exec_grant_runtime::ExecGrantMutation, String> {
        self.exec_grant_command(ShareCmd::ApplyExecGrant {
            target,
            principal: Box::new(principal),
            policy,
        })
    }

    fn exec_grant_command(
        &self,
        command: ShareCmd,
    ) -> Result<super::exec_grant_runtime::ExecGrantMutation, String> {
        match self.cmd(command)? {
            ShareCmdResult::ExecGrant(mutation) => Ok(*mutation),
            ShareCmdResult::Applied
            | ShareCmdResult::DiscoveryOffer(_)
            | ShareCmdResult::DiscoveryExchange(_) => {
                Err("Share worker returned no Exec grant mutation".into())
            }
        }
    }

    /// Opens `target` for operations of `origin`: a person's (`User`) set
    /// metadata presence, the job engine's (`Job`) never (E4, 2026-11-14).
    pub fn probe_backend_for_target(
        &self,
        target: &PeerOpenTarget,
        origin: super::OperationOrigin,
    ) -> Result<(String, crate::vfs::BackendHandle, ShareStatus), String> {
        let endpoint = self.endpoint_for_target(target)?;
        let legacy_confirmed = super::legacy_probe::confirm_pending(self, target, &endpoint)?;
        let label = endpoint.label.clone();
        let be = self.live_backend(endpoint, target).with_origin(origin);
        if legacy_confirmed {
            be.current_endpoint().map_err(|error| error.to_string())?;
        } else {
            match be.probe_root() {
                Ok(_) => {}
                // R2: an accepted session whose root says why it shows no
                // folder (`session_root_notice.rs`) opens; its listings say it.
                Err(error)
                    if error.kind() == std::io::ErrorKind::PermissionDenied
                        && super::session::denial::peer_denial_of(&error).is_none() => {}
                Err(error) => return Err(error.to_string()),
            }
        }
        let status = be.transport_status();
        Ok((label, Arc::new(be), status))
    }

    pub fn probe_mount_capabilities_for_target_until(
        &self,
        target: &PeerOpenTarget,
        root: &str,
        deadline: Instant,
    ) -> Result<crate::vfs::MountPathCapabilities, String> {
        let endpoint = self.endpoint_for_target(target)?;
        let backend = self.live_backend(endpoint, target);
        backend
            .probe_mount_path_capabilities_until(root, deadline)
            .map_err(|error| error.to_string())
    }

    pub fn exec_for_target(
        &self,
        target: &PeerOpenTarget,
        req: super::types::ExecRequest,
    ) -> Result<super::types::ExecResult, String> {
        let endpoint = self.endpoint_for_target(target)?;
        let be = self.live_backend(endpoint, target);
        be.exec(req).map_err(|e| e.to_string())
    }

    /// A backend that follows `target`'s current endpoint (job origin).
    pub(super) fn live_backend(&self, peer: PeerEndpoint, target: &PeerOpenTarget) -> PeerBackend {
        PeerBackend::new_live(
            peer,
            target.clone(),
            self.auth.clone(),
            self.identity.clone(),
            self.iroh.clone(),
        )
    }

    pub fn start_exec_for_target(
        &self,
        target: &PeerOpenTarget,
        start: super::exec_types::ExecStart,
    ) -> Result<super::exec_session::ShareExecSession, String> {
        self.start_exec_for_target_retained(target, start, None)
    }

    pub fn start_exec_for_target_retained(
        &self,
        target: &PeerOpenTarget,
        start: super::exec_types::ExecStart,
        retainer: Option<Arc<dyn Send + Sync>>,
    ) -> Result<super::exec_session::ShareExecSession, String> {
        let endpoint = self.endpoint_for_target(target)?;
        self.iroh
            .start_exec_retained(endpoint, self.identity.clone(), start, retainer)
            .map_err(|error| error.to_string())
    }

    pub fn start_exec_for_target_cancellable(
        &self,
        target: &PeerOpenTarget,
        start: super::exec_types::ExecStart,
        retainer: Option<Arc<dyn Send + Sync>>,
        cancellation: Arc<super::route_cancellation::RouteCancellation>,
        deadline: std::time::Instant,
    ) -> Result<super::exec_session::ShareExecSession, String> {
        cancellation.check().map_err(|error| error.to_string())?;
        let endpoint = self.endpoint_for_target(target)?;
        self.iroh
            .start_exec_cancellable(
                endpoint,
                self.identity.clone(),
                start,
                retainer,
                Some(cancellation),
                Some(deadline),
            )
            .map_err(|error| error.to_string())
    }

    pub fn relay_url(&self) -> String {
        self.iroh.relay_url()
    }

    pub fn peer_candidates(&self) -> Vec<String> {
        self.iroh.candidates()
    }

    /// Locally bound Iroh UDP ports `(IPv4, IPv6)` for the LAN announcement.
    pub fn bound_ports(&self) -> (Option<u16>, Option<u16>) {
        self.iroh.bound_ports()
    }

    pub fn reciprocal_repair_in_flight(&self) -> bool {
        self.reciprocal.repair_in_flight() || self.iroh.reciprocal_transition_in_flight()
    }

    pub fn exec_active_views(&self) -> Vec<super::exec_types::ExecJobView> {
        self.iroh.exec_registry().active_views()
    }

    pub fn exec_history(&self) -> Vec<super::exec_types::ExecJobView> {
        self.iroh.exec_registry().redacted_history()
    }

    pub fn cancel_exec(&self, id: &super::exec_types::ExecId, peer_device_id: &str) -> bool {
        self.iroh.exec_registry().cancel_exact(
            id,
            peer_device_id,
            super::exec_registry::ExecCancelReason::User,
        )
    }

    pub(super) fn endpoint_for_target(
        &self,
        target: &PeerOpenTarget,
    ) -> Result<PeerEndpoint, String> {
        let state = self
            .auth
            .lock()
            .map_err(|_| "Share-State gesperrt")?
            .clone();
        match target {
            PeerOpenTarget::Direct { contact_id } => {
                let contact = state
                    .direct_contacts
                    .iter()
                    .find(|c| &c.id == contact_id)
                    .ok_or_else(|| "Direktgeraet nicht gefunden".to_string())?;
                // Server presence, LAN evidence, or both merged: the peer is
                // dialable as soon as either source is current.
                let presence = super::lan_presence_match::effective_presence(contact, now_secs())
                    .ok_or_else(|| {
                    if contact.presence.is_some() || contact.lan_seen_at.is_some() {
                        "Direktgeraet ist nicht online (gespeicherte Presence ist abgelaufen)"
                            .to_string()
                    } else {
                        "Direktgeraet ist nicht online".to_string()
                    }
                })?;
                let secret = ShareProfiles::direct_secret_checked(contact)?
                    .ok_or_else(|| "Direkt-Secret fehlt".to_string())?;
                let expected_node_id = if contact.expected_node_id.trim().is_empty() {
                    Some(presence.node_id.clone())
                } else {
                    Some(contact.expected_node_id.clone())
                };
                Ok(PeerEndpoint {
                    label: format!("Share Direkt: {}", contact.display_name),
                    scope: ShareScope::Direct {
                        contact_id: contact.id.clone(),
                    },
                    presence,
                    relation_secret: secret,
                    expected_node_id,
                })
            }
            PeerOpenTarget::RoomDevice { room_id, device_id } => {
                let room = state
                    .rooms
                    .iter()
                    .find(|r| &r.id == room_id || &r.room_id == room_id)
                    .ok_or_else(|| "Raum nicht gefunden".to_string())?;
                let member = room
                    .members
                    .iter()
                    .find(|m| &m.device_id == device_id)
                    .ok_or_else(|| "Geraet nicht im Raum".to_string())?;
                if member.blocked {
                    return Err("Geraet ist blockiert".into());
                }
                let presence = member
                    .presence
                    .clone()
                    .ok_or_else(|| "Raumgeraet ist nicht online".to_string())?;
                if !presence.is_current_at(now_secs()) {
                    return Err(
                        "Raumgeraet ist nicht online (gespeicherte Presence ist abgelaufen)".into(),
                    );
                }
                let secret = ShareProfiles::room_secret_checked(room)?
                    .ok_or_else(|| "Raum-Secret fehlt".to_string())?;
                Ok(PeerEndpoint {
                    label: format!("Share Raum {} / {}", room.name, member.device_name),
                    scope: ShareScope::Room {
                        room_id: room.room_id.clone(),
                    },
                    presence,
                    relation_secret: secret,
                    expected_node_id: Some(member.node_id.clone()),
                })
            }
        }
    }

    pub fn start(
        server: String,
        identity: ShareIdentity,
        profiles: ShareProfiles,
    ) -> io::Result<ShareService> {
        Self::start_with_profile_home(server, identity, profiles, None)
    }

    pub fn start_with_profile_home(
        server: String,
        identity: ShareIdentity,
        profiles: ShareProfiles,
        default_home: Option<String>,
    ) -> io::Result<ShareService> {
        let listen_port = 0;
        let (cmd_tx, cmd_rx) = unbounded::<PendingShareCmd>();
        let (ev_tx, ev_rx) = super::connection_events::channel();
        let stopped = Arc::new(AtomicBool::new(false));
        // A missing or outdated firewall rule is set up before peers connect,
        // with the system's confirmation when needed (user orders 2026-11-25);
        // the listener does not wait for that answer.
        let firewall_events = ev_tx.clone();
        let _ = std::thread::Builder::new()
            .name("share-firewall".into())
            .spawn(move || {
                let line = super::system::ensure_firewall_rule()
                    .unwrap_or_else(|error| format!("Firewall nicht eingerichtet: {error}"));
                let _ = firewall_events.send(ShareEvent::Status(line));
            });

        let auth = Arc::new(Mutex::new(ShareAuthState {
            direct_secret: identity.direct_secret(),
            identity: identity.clone(),
            default_direct_exports: profiles.default_direct_exports.clone(),
            direct_contacts: profiles.direct_contacts.clone(),
            direct_grants: profiles.direct_grants.clone(),
            rooms: profiles.rooms.clone(),
            direct_requests: profiles.direct_requests.clone(),
            direct_request_tombstones: profiles.direct_request_tombstones.clone(),
            seen_nonces: HashSet::new(),
            direct_online: true,
            authorization_epoch: 0,
        }));

        let repair_store = shared_direct_repair_store(DirectRepairRelationStoreAdapter::new(
            SystemRelationStore::new(default_home.clone()),
        ));
        let iroh = ShareIrohNode::start_with_repair_store(
            &server,
            &identity,
            auth.clone(),
            ev_tx.clone(),
            repair_store,
        )?;
        let (reciprocal, repair_completions) = DirectReciprocalCoordinator::start(iroh.clone(), 0)?;
        let reciprocal = Arc::new(reciprocal);
        iroh.install_direct_repair_coordinator(&reciprocal)?;
        super::exec_grant_runtime::seed_registry(&auth, iroh.exec_registry())?;
        super::configuration_runtime::schedule_current(&auth, &iroh)?;
        // A6: this host reports every change of its rights to the device
        // feeds from now on (configuration, Exec grants, grant ends).
        crate::screen::core::feed_host::rights_reported();
        let _ = ev_tx.send(ShareEvent::Status(format!(
            "Iroh bereit: node={}, relay={}",
            identity.node_id,
            iroh.relay_url()
        )));

        {
            let auth = auth.clone();
            let ev = ev_tx.clone();
            let identity_worker = identity.clone();
            let iroh_worker = iroh.clone();
            let stopped = stopped.clone();
            let reciprocal_worker = reciprocal.clone();
            let worker_server = server.clone();
            let direct_peer_auth = auth.clone();
            let discovery_port = DiscoveryExchangePortImpl::new(
                Box::new(move || {
                    let state = direct_peer_auth
                        .lock()
                        .map_err(|_| "Share-State gesperrt".to_string())?;
                    direct_peer_from_identity(&state.identity)
                }),
                Box::new(SystemRelationStore::new(default_home.clone())),
            );
            std::thread::Builder::new()
                .name("share-signal".into())
                .spawn(move || {
                    super::signal_worker::worker(
                        worker_server,
                        identity_worker,
                        iroh_worker,
                        auth,
                        cmd_rx,
                        ev,
                        stopped,
                        Box::new(discovery_port),
                        reciprocal_worker,
                        repair_completions,
                    )
                })
                .map_err(eio)?;
        }

        Ok(ShareService {
            events: ev_rx,
            cmds: cmd_tx,
            identity,
            listen_port,
            auth,
            iroh,
            stopped,
            reciprocal,
            server,
            profile_home: default_home,
            owner: true,
        })
    }
}

impl Clone for ShareService {
    fn clone(&self) -> Self {
        Self {
            events: self.events.clone(),
            cmds: self.cmds.clone(),
            identity: self.identity.clone(),
            listen_port: self.listen_port,
            auth: self.auth.clone(),
            iroh: self.iroh.clone(),
            stopped: self.stopped.clone(),
            reciprocal: self.reciprocal.clone(),
            server: self.server.clone(),
            profile_home: self.profile_home.clone(),
            owner: false,
        }
    }
}

impl Drop for ShareService {
    fn drop(&mut self) {
        if self.owner {
            let _ = self.iroh.stop_sharing();
            self.stopped.store(true, Ordering::Relaxed);
            // The worker waits for events; this is its stop signal.
            self.iroh.wake_signal_worker();
            self.reciprocal.request_stop();
        }
    }
}
