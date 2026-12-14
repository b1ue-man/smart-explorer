//! Windows UDP socket tuning: disables `SIO_UDP_CONNRESET` so an ICMP
//! port-unreachable from a probing peer does not make subsequent `recv_from`
//! calls fail with `WSAECONNRESET` (10054) and tear down the direct UDP pair.
use std::net::UdpSocket;
use std::os::windows::io::AsRawSocket;
use std::ptr;

use windows_sys::Win32::Networking::WinSock::{WSAIoctl, SIO_UDP_CONNRESET, SOCKET};

pub fn disable_udp_connreset(socket: &UdpSocket) {
    let raw = socket.as_raw_socket() as SOCKET;
    let mut enable: u32 = 0;
    let mut returned: u32 = 0;
    // SAFETY: `raw` is a live UDP socket owned by `socket`, `enable` is a valid
    // 4-byte `BOOL` input buffer and `returned` receives the output byte count.
    let _ = unsafe {
        WSAIoctl(
            raw,
            SIO_UDP_CONNRESET,
            (&mut enable as *mut u32).cast(),
            std::mem::size_of::<u32>() as u32,
            ptr::null_mut(),
            0,
            &mut returned,
            ptr::null_mut(),
            None,
        )
    };
}
