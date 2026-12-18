//! Shared TCP framing wrapper and dual-stack socket helpers for Quick Share.

pub use crate::quickshare::core::frame_io::{read_raw_frame, write_raw_frame, EncryptedChannel};

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, SocketAddrV6};
use std::time::Duration;
use tokio::net::{TcpListener, TcpStream};

const CONNECT_CANDIDATE_TIMEOUT: Duration = Duration::from_secs(3);

/// Binds a dual-stack TCP listener (`[::]:port` with `IPV6_V6ONLY = false`) and
/// falls back to IPv4 (`0.0.0.0:port`) when IPv6 is unavailable on the host.
pub fn bind_dual_stack_listener(port: u16) -> Result<(TcpListener, u16), String> {
    if let Ok(listener) = try_bind_v6_dual_stack(port) {
        let bound = listener
            .local_addr()
            .map_err(|e| format!("Quick-Share-Listener-Port abfragen: {e}"))?
            .port();
        return Ok((listener, bound));
    }
    let sock = socket2::Socket::new(
        socket2::Domain::IPV4,
        socket2::Type::STREAM,
        Some(socket2::Protocol::TCP),
    )
    .map_err(|e| format!("IPv4-Socket erstellen: {e}"))?;
    let _ = sock.set_reuse_address(true);
    let addr = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port));
    sock.bind(&addr.into())
        .map_err(|e| format!("Quick-Share TCP-Port {port} binden: {e}"))?;
    sock.listen(16)
        .map_err(|e| format!("Quick-Share TCP-Listener starten: {e}"))?;
    sock.set_nonblocking(true)
        .map_err(|e| format!("TCP-Listener non-blocking setzen: {e}"))?;
    let std_listener: std::net::TcpListener = sock.into();
    let listener = TcpListener::from_std(std_listener)
        .map_err(|e| format!("Tokio-TCP-Listener erstellen: {e}"))?;
    let bound = listener
        .local_addr()
        .map_err(|e| format!("Quick-Share-Listener-Port abfragen: {e}"))?
        .port();
    Ok((listener, bound))
}

fn try_bind_v6_dual_stack(port: u16) -> Result<TcpListener, String> {
    let sock = socket2::Socket::new(
        socket2::Domain::IPV6,
        socket2::Type::STREAM,
        Some(socket2::Protocol::TCP),
    )
    .map_err(|e| e.to_string())?;
    let _ = sock.set_reuse_address(true);
    sock.set_only_v6(false).map_err(|e| e.to_string())?;
    let addr = SocketAddr::V6(SocketAddrV6::new(Ipv6Addr::UNSPECIFIED, port, 0, 0));
    sock.bind(&addr.into()).map_err(|e| e.to_string())?;
    sock.listen(16).map_err(|e| e.to_string())?;
    sock.set_nonblocking(true).map_err(|e| e.to_string())?;
    let std_listener: std::net::TcpListener = sock.into();
    TcpListener::from_std(std_listener).map_err(|e| e.to_string())
}

/// Filters candidate peer addresses: removes loopback, unspecified, multicast,
/// and unscoped IPv6 link-local addresses (`fe80::/10` with `scope_id == 0`),
/// then orders IPv4 ahead of IPv6 for reliable LAN connections.
pub fn filter_and_sort_peer_addrs(addrs: impl IntoIterator<Item = SocketAddr>) -> Vec<SocketAddr> {
    let mut v4 = Vec::new();
    let mut v6 = Vec::new();
    for addr in addrs {
        match addr {
            SocketAddr::V4(a) => {
                let ip = a.ip();
                if ip.is_loopback() || ip.is_unspecified() || ip.is_multicast() {
                    continue;
                }
                if !v4.contains(&addr) {
                    v4.push(addr);
                }
            }
            SocketAddr::V6(a) => {
                let ip = a.ip();
                if ip.is_loopback() || ip.is_unspecified() || ip.is_multicast() {
                    continue;
                }
                if is_ipv6_link_local(ip) && a.scope_id() == 0 {
                    continue;
                }
                if !v6.contains(&addr) {
                    v6.push(addr);
                }
            }
        }
    }
    v4.extend(v6);
    v4
}

pub fn is_ipv6_link_local(ip: &Ipv6Addr) -> bool {
    (ip.segments()[0] & 0xffc0) == 0xfe80
}

pub fn is_routable_lan_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => !v4.is_loopback() && !v4.is_unspecified() && !v4.is_multicast(),
        IpAddr::V6(v6) => !v6.is_loopback() && !v6.is_unspecified() && !v6.is_multicast(),
    }
}

/// Connects to the first reachable peer address candidate (IPv4 prioritized).
pub async fn connect_first_candidate(candidates: &[SocketAddr]) -> Result<TcpStream, String> {
    if candidates.is_empty() {
        return Err("Keine erreichbare Zieladresse für Quick-Share-Gerät bekannt".into());
    }
    let mut last_err = String::new();
    for &addr in candidates {
        match tokio::time::timeout(CONNECT_CANDIDATE_TIMEOUT, TcpStream::connect(addr)).await {
            Ok(Ok(stream)) => {
                let _ = stream.set_nodelay(true);
                return Ok(stream);
            }
            Ok(Err(e)) => last_err = format!("{addr}: {e}"),
            Err(_) => last_err = format!("{addr}: Zeitüberschreitung"),
        }
    }
    Err(format!("Verbindung zu Quick-Share-Gerät fehlgeschlagen ({last_err})"))
}
