//! The last reply of a refused or answered request reaches the peer before
//! the connection closes. A close discards stream bytes still in flight (a
//! lost packet waits for its retransmission), and the peer then reports only
//! „connection lost“ instead of the reply. Bytes its QUIC stack acknowledged
//! stay readable after the close: noq `RecvStream::poll_read` returns
//! buffered data before it reports the connection error.
use iroh::endpoint::{Connection, SendStream};
use std::time::Duration;

/// How long a peer has to acknowledge the last reply. On a working path the
/// acknowledgement arrives within milliseconds; a lost packet is resent
/// after one probe timeout.
pub const REPLY_ACK_LIMIT: Duration = Duration::from_secs(10);

/// Finishes `send`, waits until the peer acknowledged every byte of it (at
/// most `REPLY_ACK_LIMIT`, `SendStream::stopped`), then gives the peer
/// `close_grace` to close the connection itself.
pub async fn finish_and_linger(
    connection: &Connection,
    send: &mut SendStream,
    close_grace: Duration,
) {
    let _ = send.finish();
    let _ = tokio::time::timeout(REPLY_ACK_LIMIT, send.stopped()).await;
    let _ = tokio::time::timeout(close_grace, connection.closed()).await;
}
