//! Portable length-prefixed framing (`u32` big-endian, `1..=5 MiB`) and
//! encrypted `D2DConnectionContextV1` channel over any `AsyncRead + AsyncWrite`.

use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use super::bytes_reassembly::build_bytes_payload_frames;
use super::d2d_crypto::D2DConnectionContextV1;
use super::proto_offline::{
    BandwidthUpgradeNegotiationFrame, DisconnectionFrame, KeepAliveFrame, OfflineFrame,
};
use super::proto_payload::{
    ControlMessage, PayloadHeader, PayloadTransferFrame, CONTROL_EVENT_PAYLOAD_CANCELED,
    PACKET_TYPE_CONTROL, PAYLOAD_TYPE_FILE,
};
use super::proto_sharing::SharingFrame;
use super::types::MAX_FRAME_LEN;

pub async fn write_raw_frame<S: AsyncWrite + Unpin>(
    stream: &mut S,
    payload: &[u8],
    timeout: Duration,
) -> Result<(), String> {
    if payload.is_empty() || payload.len() > MAX_FRAME_LEN {
        return Err(format!(
            "Ausgehender Rahmen außerhalb 1..={MAX_FRAME_LEN} Bytes ({})",
            payload.len()
        ));
    }
    let len_be = (payload.len() as u32).to_be_bytes();
    tokio::time::timeout(timeout, async {
        stream.write_all(&len_be).await?;
        stream.write_all(payload).await?;
        stream.flush().await
    })
    .await
    .map_err(|_| "Zeitüberschreitung beim Senden eines TCP-Rahmens".to_string())?
    .map_err(|e| format!("TCP-Schreibfehler: {e}"))
}

/// Result of polling for an encrypted `OfflineFrame` with an idle timeout.
///
/// Only waiting for the very first length-header byte uses `idle_timeout`;
/// any timeout after at least one byte was read, any socket I/O error
/// (including `ECONNRESET` / `WSAECONNRESET`), invalid frame length, or
/// `SecureMessage`/Protobuf error is returned as `Err(...)` so callers never
/// spin on a broken stream or swallow cryptographic failures.
#[derive(Debug)]
pub enum RecvPoll {
    Frame(OfflineFrame),
    CleanEof,
    IdleTimeout,
}

enum RawFramePoll {
    Frame(Vec<u8>),
    CleanEof,
    IdleTimeout,
}

/// Progress belongs to the channel, not the future that select! may
/// discard when an offer is accepted. A resumed body keeps its deadline.
#[derive(Default)]
struct FrameReader {
    prefix: [u8; 4],
    prefix_used: usize,
    body: Vec<u8>,
    body_used: usize,
    deadline: Option<tokio::time::Instant>,
}

impl FrameReader {
    async fn poll<S: AsyncRead + Unpin>(
        &mut self,
        stream: &mut S,
        idle_timeout: Duration,
        body_timeout: Duration,
    ) -> Result<RawFramePoll, String> {
        let deadline = match self.deadline {
            Some(deadline) => deadline,
            None => {
                match tokio::time::timeout(idle_timeout, stream.read(&mut self.prefix)).await {
                    Err(_) => return Ok(RawFramePoll::IdleTimeout),
                    Ok(Ok(0)) => return Ok(RawFramePoll::CleanEof),
                    Ok(Err(e)) => return Err(format!("TCP-Lesefehler: {e}")),
                    Ok(Ok(n)) => self.prefix_used = n,
                }
                let deadline = tokio::time::Instant::now() + body_timeout;
                self.deadline = Some(deadline);
                deadline
            }
        };
        fill(stream, &mut self.prefix, &mut self.prefix_used, deadline).await?;
        if self.body.is_empty() {
            let len = u32::from_be_bytes(self.prefix) as usize;
            if len == 0 || len > MAX_FRAME_LEN {
                return Err(format!("Rahmenlänge {len} außerhalb 1..={MAX_FRAME_LEN}"));
            }
            self.body.resize(len, 0);
        }
        fill(stream, &mut self.body, &mut self.body_used, deadline).await?;
        Ok(RawFramePoll::Frame(std::mem::take(self).body))
    }
}

async fn fill<S: AsyncRead + Unpin>(
    stream: &mut S,
    bytes: &mut [u8],
    used: &mut usize,
    deadline: tokio::time::Instant,
) -> Result<(), String> {
    while *used < bytes.len() {
        let n = tokio::time::timeout_at(deadline, stream.read(&mut bytes[*used..]))
            .await
            .map_err(|_| "Zeitüberschreitung beim Lesen eines angefangenen TCP-Rahmens".to_string())?
            .map_err(|e| format!("TCP-Lesefehler: {e}"))?;
        if n == 0 {
            return Err("TCP-Lesefehler: unvollständiger Rahmen".into());
        }
        *used += n;
    }
    Ok(())
}

/// Reads one length-prefixed frame. Returns `Ok(None)` on clean EOF before the header.
pub async fn read_raw_frame<S: AsyncRead + Unpin>(
    stream: &mut S,
    timeout: Duration,
) -> Result<Option<Vec<u8>>, String> {
    match FrameReader::default().poll(stream, timeout, timeout).await? {
        RawFramePoll::Frame(buf) => Ok(Some(buf)),
        RawFramePoll::CleanEof => Ok(None),
        RawFramePoll::IdleTimeout => Err("Zeitüberschreitung beim Lesen eines TCP-Rahmens".into()),
    }
}

pub struct EncryptedChannel<S> {
    stream: S,
    reader: FrameReader,
    ctx: D2DConnectionContextV1,
    next_payload_id: i64,
    io_timeout: Duration,
}

impl<S: AsyncRead + AsyncWrite + Unpin> EncryptedChannel<S> {
    pub fn new(stream: S, ctx: D2DConnectionContextV1, io_timeout: Duration) -> Self {
        let mut seed = [0u8; 8];
        let _ = getrandom::getrandom(&mut seed);
        let initial = (i64::from_be_bytes(seed) & 0x3FFF_FFFF_FFFF_FFFF).max(1);
        Self {
            stream,
            reader: FrameReader::default(),
            ctx,
            next_payload_id: initial,
            io_timeout,
        }
    }

    pub fn alloc_payload_id(&mut self) -> i64 {
        let id = self.next_payload_id;
        self.next_payload_id = self.next_payload_id.wrapping_add(1).max(1);
        id
    }

    pub async fn send_offline(&mut self, frame: &OfflineFrame) -> Result<(), String> {
        let plain = frame.encode();
        let encrypted = self.ctx.encode_message_to_peer(&plain)?;
        write_raw_frame(&mut self.stream, &encrypted, self.io_timeout).await
    }

    pub async fn recv_offline(&mut self, timeout: Duration) -> Result<Option<OfflineFrame>, String> {
        match self.reader.poll(&mut self.stream, timeout, timeout).await? {
            RawFramePoll::Frame(raw) => self.decode(&raw).map(Some),
            RawFramePoll::CleanEof => Ok(None),
            RawFramePoll::IdleTimeout => Err("Zeitüberschreitung beim Lesen eines TCP-Rahmens".into()),
        }
    }

    fn decode(&mut self, raw: &[u8]) -> Result<OfflineFrame, String> {
        let plain = self.ctx.decode_message_from_peer(raw)?;
        OfflineFrame::decode(&plain).map_err(|e| format!("OfflineFrame ungültig: {e}"))
    }

    pub async fn recv_offline_poll(&mut self, idle_timeout: Duration) -> Result<RecvPoll, String> {
        let raw = match self.reader.poll(&mut self.stream, idle_timeout, self.io_timeout).await?
        {
            RawFramePoll::IdleTimeout => return Ok(RecvPoll::IdleTimeout),
            RawFramePoll::CleanEof => return Ok(RecvPoll::CleanEof),
            RawFramePoll::Frame(raw) => raw,
        };
        self.decode(&raw).map(RecvPoll::Frame)
    }

    /// Sends a `PayloadType::BYTES` payload using Google's two-frame `LAST_CHUNK` contract.
    pub async fn send_bytes_payload(&mut self, payload_id: i64, data: &[u8]) -> Result<(), String> {
        for frame in build_bytes_payload_frames(payload_id, data) {
            self.send_offline(&OfflineFrame::PayloadTransfer(frame))
                .await?;
        }
        Ok(())
    }

    pub async fn send_sharing(&mut self, frame: &SharingFrame) -> Result<(), String> {
        let id = self.alloc_payload_id();
        self.send_bytes_payload(id, &frame.encode()).await
    }

    pub async fn send_keep_alive(&mut self, ack: bool, seq_num: u32) -> Result<(), String> {
        self.send_offline(&OfflineFrame::KeepAlive(KeepAliveFrame { ack, seq_num }))
            .await
    }

    pub async fn send_upgrade_failure(&mut self, medium: Option<i32>) -> Result<(), String> {
        self.send_offline(&OfflineFrame::BandwidthUpgradeNegotiation(
            BandwidthUpgradeNegotiationFrame::upgrade_failure(medium),
        ))
        .await
    }

    pub async fn send_payload_canceled(&mut self, payload_id: i64, offset: i64) -> Result<(), String> {
        self.send_offline(&OfflineFrame::PayloadTransfer(PayloadTransferFrame {
            packet_type: PACKET_TYPE_CONTROL,
            payload_header: Some(PayloadHeader {
                id: payload_id,
                payload_type: PAYLOAD_TYPE_FILE,
                total_size: 0,
                ..PayloadHeader::default()
            }),
            payload_chunk: None,
            control_message: Some(ControlMessage {
                event: CONTROL_EVENT_PAYLOAD_CANCELED,
                offset,
            }),
        }))
        .await
    }

    pub async fn send_disconnect(
        &mut self,
        request_safe_to_disconnect: bool,
        ack_safe_to_disconnect: bool,
    ) -> Result<(), String> {
        self.send_offline(&OfflineFrame::Disconnection(DisconnectionFrame {
            request_safe_to_disconnect,
            ack_safe_to_disconnect,
        }))
        .await
    }

    pub async fn shutdown(&mut self) {
        let _ = self.stream.shutdown().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quickshare_fragmented_encrypted_read_survives_offer_accept() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            for split in [1, 3, 4, 9] {
                let (mut tx, rx) = tokio::io::duplex(16 * 1024);
                let mut sender = D2DConnectionContextV1::from_next_secret(&[8; 32], true).unwrap();
                let receiver = D2DConnectionContextV1::from_next_secret(&[8; 32], false).unwrap();
                let timeout = Duration::from_secs(2);
                let mut chan = EncryptedChannel::new(rx, receiver, timeout);
                let mut wire = Vec::new();
                for seq_num in [7, 8] {
                    let msg = OfflineFrame::KeepAlive(KeepAliveFrame { ack: false, seq_num });
                    let bytes = sender.encode_message_to_peer(&msg.encode()).unwrap();
                    wire.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
                    wire.extend_from_slice(&bytes);
                }
                tx.write_all(&wire[..split]).await.unwrap();
                tokio::select! {
                    biased;
                    res = chan.recv_offline_poll(timeout) => panic!("incomplete: {res:?}"),
                    _ = std::future::ready(()) => {}
                }
                assert!(chan.reader.deadline.is_some());
                tx.write_all(&wire[split..]).await.unwrap();
                for expected in [7, 8] {
                    assert!(matches!(chan.recv_offline(timeout).await.unwrap(),
                        Some(OfflineFrame::KeepAlive(ka)) if ka.seq_num == expected));
                }
            }
        });
    }
}
