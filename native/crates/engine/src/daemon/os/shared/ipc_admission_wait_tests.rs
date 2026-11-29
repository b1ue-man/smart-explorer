//! The worker's IPC prelude (user report 2026-11-29: every Share call of
//! `se mcp` on a loaded Windows laptop failed with 10054, "connection closed
//! by the remote host"): a proven connection waits for its request line
//! longer than an unproven one, and a request that finds every
//! authentication slot busy gets an answer instead of a reset.
use super::*;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;

const PING: &[u8] = b"{\"t\":\"ping\",\"token\":\"valid\"}\n";

fn pair() -> (TcpStream, TcpStream) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (server, _) = listener.accept().unwrap();
    server.set_nonblocking(true).unwrap();
    (client, server)
}

/// Waits until `server` has received at least one byte.
fn arrived(server: &TcpStream) {
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut byte = [0u8; 1];
    while !matches!(server.peek(&mut byte), Ok(n) if n > 0) {
        assert!(Instant::now() < deadline, "the request never arrived");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn ipc_wait_task_proven_connection_waits_for_a_late_request() {
    let (mut late, proven) = pair();
    let (mut slow, unproven) = pair();
    let late_addr = late.local_addr().unwrap();
    let mut queue = AdmissionQueue::default();
    queue.park(proven, true);
    queue.park(unproven, false);
    // Longer than an unproven connection may take, as long as a client
    // that negotiates the runtime contract first needed.
    std::thread::sleep(PRELUDE_TIMEOUT * 3);
    late.write_all(PING).unwrap();
    slow.write_all(PING).unwrap();
    let mut served = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(2);
    while served.is_empty() && Instant::now() < deadline {
        queue.poll(Authority::Window, "valid", |stream| {
            served.push(stream.peer_addr().unwrap())
        });
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(served, vec![late_addr]);
}

#[test]
fn ipc_wait_task_busy_worker_answers_instead_of_resetting() {
    let (mut client, server) = pair();
    client.write_all(PING).unwrap();
    arrived(&server);
    busy(server);
    client
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    let mut reader = BufReader::new(client);
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    assert!(line.contains(BUSY_CODE), "{line}");
    // The request was consumed: the close is a FIN (end of stream), not a
    // reset that would hide the answer.
    let mut rest = String::new();
    assert_eq!(reader.read_line(&mut rest).unwrap(), 0);
}
