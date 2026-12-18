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

/// Reads one length-prefixed frame. Returns `Ok(None)` on clean EOF before the header.
pub async fn read_raw_frame<S: AsyncRead + Unpin>(
    stream: &mut S,
    timeout: Duration,
) -> Result<Option<Vec<u8>>, String> {
    let mut len_buf = [0u8; 4];
    let read_res = tokio::time::timeout(timeout, async {
        let mut got = 0usize;
        while got < 4 {
            let n = stream.read(&mut len_buf[got..]).await?;
            if n == 0 {
                return if got == 0 {
                    Ok(None)
                } else {
                    Err(std::io::Error::new(
                        std::io::ErrorKind::UnexpectedEof,
                        "abgeschnittener Längenheader",
                    ))
                };
            }
            got += n;
        }
        let len = u32::from_be_bytes(len_buf) as usize;
        if len == 0 || len > MAX_FRAME_LEN {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("Rahmenlänge {len} außerhalb 1..={MAX_FRAME_LEN}"),
            ));
        }
        let mut buf = vec![0u8; len];
        stream.read_exact(&mut buf).await?;
        Ok(Some(buf))
    })
    .await
    .map_err(|_| "Zeitüberschreitung beim Lesen eines TCP-Rahmens".to_string())?;
    read_res.map_err(|e| format!("TCP-Lesefehler: {e}"))
}

pub struct EncryptedChannel<S> {
    stream: S,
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
        let Some(raw) = read_raw_frame(&mut self.stream, timeout).await? else {
            return Ok(None);
        };
        let plain = self.ctx.decode_message_from_peer(&raw)?;
        let frame = OfflineFrame::decode(&plain)
            .map_err(|e| format!("OfflineFrame ungültig: {e}"))?;
        Ok(Some(frame))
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
