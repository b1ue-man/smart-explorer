//! mDNS advertising and discovery for Quick Share (`_FC9F5ED42C8A._tcp.local.`).
//!
//! Advertises with `.enable_addr_auto()` only after the TCP listener binds a real
//! port, encodes/decodes the `WifiLanServiceInfo` instance name and `n` TXT record
//! (`EndpointInfo`), preserves IPv6 `scope_id`, and filters out our own endpoint ID.

use mdns_sd::{Receiver, ScopedIp, ServiceDaemon, ServiceEvent, ServiceInfo};
use std::collections::HashMap;
use std::net::{SocketAddr, SocketAddrV4, SocketAddrV6};

use crate::quickshare::core::endpoint_info::{
    encode_mdns_instance_name, parse_mdns_fullname, EndpointInfo,
};
use crate::quickshare::core::types::{now_unix_secs, QsDeviceType, QsPeer, MDNS_SERVICE_TYPE};

use super::framing::filter_and_sort_peer_addrs;

pub struct MdnsManager {
    daemon: Option<ServiceDaemon>,
    registered_fullname: Option<String>,
    own_endpoint_id: Option<String>,
    browser: Option<Receiver<ServiceEvent>>,
    peers: HashMap<String, QsPeer>,
}

impl Default for MdnsManager {
    fn default() -> Self {
        Self::new()
    }
}

impl MdnsManager {
    pub fn new() -> Self {
        Self {
            daemon: None,
            registered_fullname: None,
            own_endpoint_id: None,
            browser: None,
            peers: HashMap::new(),
        }
    }

    fn ensure_daemon(&mut self) -> Result<&ServiceDaemon, String> {
        if self.daemon.is_none() {
            let daemon = ServiceDaemon::new()
                .map_err(|e| format!("mDNS-Dienst starten fehlgeschlagen: {e}"))?;
            self.daemon = Some(daemon);
        }
        self.daemon
            .as_ref()
            .ok_or_else(|| "mDNS-Dienst nicht initialisiert".to_string())
    }

    pub fn start_advertising(
        &mut self,
        endpoint_id: &str,
        device_name: &str,
        bound_port: u16,
    ) -> Result<(), String> {
        if bound_port == 0 {
            return Err("mDNS darf niemals mit Port 0 registriert werden".into());
        }
        self.stop_advertising();
        let instance = encode_mdns_instance_name(endpoint_id)?;
        let ep_info = EndpointInfo::new_visible(device_name, QsDeviceType::Laptop)?;
        let txt_n = ep_info.encode_txt_n();
        let host = format!("{}.local.", sanitize_mdns_host(device_name));
        let props = [("n", txt_n.as_str())];
        let info = ServiceInfo::new(MDNS_SERVICE_TYPE, &instance, &host, "", bound_port, &props[..])
            .map_err(|e| format!("mDNS ServiceInfo erstellen: {e}"))?
            .enable_addr_auto();
        let fullname = info.get_fullname().to_string();
        let daemon = self.ensure_daemon()?;
        daemon
            .register(info)
            .map_err(|e| format!("mDNS-Dienst registrieren: {e}"))?;
        self.registered_fullname = Some(fullname);
        self.own_endpoint_id = Some(endpoint_id.to_string());
        Ok(())
    }

    pub fn stop_advertising(&mut self) {
        if let (Some(daemon), Some(fullname)) = (&self.daemon, self.registered_fullname.take()) {
            let _ = daemon.unregister(&fullname);
        }
        self.own_endpoint_id = None;
        self.shutdown_if_idle();
    }

    pub fn start_browsing(&mut self) -> Result<(), String> {
        if self.browser.is_some() {
            return Ok(());
        }
        let daemon = self.ensure_daemon()?;
        let rx = daemon
            .browse(MDNS_SERVICE_TYPE)
            .map_err(|e| format!("mDNS-Suche starten: {e}"))?;
        self.browser = Some(rx);
        Ok(())
    }

    pub fn stop_browsing(&mut self) {
        if self.browser.take().is_some() {
            if let Some(daemon) = &self.daemon {
                let _ = daemon.stop_browse(MDNS_SERVICE_TYPE);
            }
        }
        self.peers.clear();
        self.shutdown_if_idle();
    }

    /// Drains pending mDNS discovery events without blocking. Returns `true` if the peer list changed.
    pub fn poll_events(&mut self) -> bool {
        let Some(rx) = &self.browser else {
            return false;
        };
        let mut changed = false;
        while let Ok(event) = rx.try_recv() {
            match event {
                ServiceEvent::ServiceResolved(resolved) => {
                    let fullname = resolved.get_fullname();
                    let Ok(svc) = parse_mdns_fullname(fullname) else {
                        continue;
                    };
                    // Self-filtering: ignore our own advertisement
                    if self.own_endpoint_id.as_deref() == Some(svc.endpoint_id.as_str()) {
                        continue;
                    }
                    let txt_n = match resolved.get_property("n") {
                        Some(prop) => prop.val_str(),
                        None => continue,
                    };
                    let Ok(ep_info) = EndpointInfo::decode_txt_n(txt_n) else {
                        continue;
                    };
                    // Contacts-only hidden devices (`visibility_bit = 1`) have no plaintext name.
                    let Some(peer_name) = ep_info.device_name else {
                        continue;
                    };
                    let port = resolved.get_port();
                    if port == 0 {
                        continue;
                    }
                    let raw_addrs = resolved.get_addresses().iter().map(|scoped| match scoped {
                        ScopedIp::V4(v4) => SocketAddr::V4(SocketAddrV4::new(*v4.addr(), port)),
                        ScopedIp::V6(v6) => SocketAddr::V6(SocketAddrV6::new(
                            *v6.addr(),
                            port,
                            0,
                            v6.scope_id().index,
                        )),
                        other => SocketAddr::new(other.to_ip_addr(), port),
                    });
                    let addresses = filter_and_sort_peer_addrs(raw_addrs);
                    if addresses.is_empty() {
                        continue;
                    }
                    let peer = QsPeer {
                        endpoint_id: svc.endpoint_id.clone(),
                        name: peer_name,
                        device_type: ep_info.device_type,
                        addresses,
                        last_seen_unix: now_unix_secs(),
                    };
                    self.peers.insert(svc.endpoint_id, peer);
                    changed = true;
                }
                ServiceEvent::ServiceRemoved(_, fullname) => {
                    if let Ok(svc) = parse_mdns_fullname(&fullname) {
                        if self.peers.remove(&svc.endpoint_id).is_some() {
                            changed = true;
                        }
                    }
                }
                _ => {}
            }
        }
        changed
    }

    pub fn peers_sorted(&self) -> Vec<QsPeer> {
        let mut out: Vec<QsPeer> = self.peers.values().cloned().collect();
        out.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.endpoint_id.cmp(&b.endpoint_id))
        });
        out
    }

    pub fn shutdown(&mut self) {
        self.stop_browsing();
        self.stop_advertising();
        if let Some(daemon) = self.daemon.take() {
            let _ = daemon.shutdown();
        }
    }

    fn shutdown_if_idle(&mut self) {
        if self.registered_fullname.is_none() && self.browser.is_none() {
            if let Some(daemon) = self.daemon.take() {
                let _ = daemon.shutdown();
            }
        }
    }
}

impl Drop for MdnsManager {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn sanitize_mdns_host(name: &str) -> String {
    let clean: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .take(32)
        .collect();
    if clean.is_empty() {
        "smart-explorer".to_string()
    } else {
        clean
    }
}
