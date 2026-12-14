//! Non-Windows UDP socket tuning no-op (`SIO_UDP_CONNRESET` is Windows-only).
use std::net::UdpSocket;

pub fn disable_udp_connreset(_socket: &UdpSocket) {}
