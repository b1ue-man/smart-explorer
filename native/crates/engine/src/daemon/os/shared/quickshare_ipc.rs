//! Daemon IPC handler for `IpcRequest::QuickShare`.

use std::io;
use std::net::TcpStream;

use super::ipc_protocol_quickshare::QuickShareIpcRequest;
use crate::daemon::ipc_host::ShareHost;
use crate::daemon::ipc_protocol::{write_response, IpcResponse};

pub(in crate::daemon) fn serve(
    host: &ShareHost,
    mut stream: TcpStream,
    req: QuickShareIpcRequest,
) -> io::Result<()> {
    let response = match host.handle_quickshare(req) {
        Ok(reply) => IpcResponse::QuickShare(reply),
        Err(msg) => IpcResponse::Err { msg, code: None },
    };
    write_response(&mut stream, &response)
}
