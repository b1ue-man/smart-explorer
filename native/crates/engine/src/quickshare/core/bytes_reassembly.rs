//! Nearby Connections `PayloadType::BYTES` two-frame `LAST_CHUNK` encoder
//! and bounded multi-chunk reassembler (enforcing `B1` and `H2`).

use std::collections::HashMap;

use super::proto_payload::{
    PayloadChunk, PayloadHeader, PayloadTransferFrame, CHUNK_FLAG_LAST_CHUNK, PACKET_TYPE_DATA,
    PAYLOAD_TYPE_BYTES,
};
use super::types::{MAX_BYTES_PAYLOAD_LEN, MAX_INCOMPLETE_BYTES_BUFFERS};

const BYTES_SEND_CHUNK_SIZE: usize = 32 * 1024;

/// Builds Nearby Connections `PayloadTransferFrame`s for a `BYTES` payload using
/// Google's two-frame `LAST_CHUNK` contract:
/// - Non-empty payload: data chunk(s) with `flags = 0`, then a separate empty
///   frame with `offset = total_size`, `body = []`, `flags = LAST_CHUNK`.
/// - 0-byte payload: single empty frame with `offset = 0`, `body = []`, `flags = LAST_CHUNK`.
pub fn build_bytes_payload_frames(payload_id: i64, data: &[u8]) -> Vec<PayloadTransferFrame> {
    let total_size = data.len() as i64;
    let header = PayloadHeader {
        id: payload_id,
        payload_type: PAYLOAD_TYPE_BYTES,
        total_size,
        is_sensitive: false,
        file_name: None,
        parent_folder: None,
    };
    let mut frames = Vec::new();
    if data.is_empty() {
        frames.push(PayloadTransferFrame {
            packet_type: PACKET_TYPE_DATA,
            payload_header: Some(header),
            payload_chunk: Some(PayloadChunk {
                flags: CHUNK_FLAG_LAST_CHUNK,
                offset: 0,
                body: Vec::new(),
            }),
            control_message: None,
        });
        return frames;
    }

    let mut offset = 0usize;
    while offset < data.len() {
        let end = (offset + BYTES_SEND_CHUNK_SIZE).min(data.len());
        frames.push(PayloadTransferFrame {
            packet_type: PACKET_TYPE_DATA,
            payload_header: Some(header.clone()),
            payload_chunk: Some(PayloadChunk {
                flags: 0,
                offset: offset as i64,
                body: data[offset..end].to_vec(),
            }),
            control_message: None,
        });
        offset = end;
    }
    frames.push(PayloadTransferFrame {
        packet_type: PACKET_TYPE_DATA,
        payload_header: Some(header),
        payload_chunk: Some(PayloadChunk {
            flags: CHUNK_FLAG_LAST_CHUNK,
            offset: total_size,
            body: Vec::new(),
        }),
        control_message: None,
    });
    frames
}

struct PartialBytes {
    total_size: usize,
    buf: Vec<u8>,
}

/// Reassembles incoming `PayloadType::BYTES` frames by `PayloadHeader.id` with
/// strict memory caps (`<= 1 MiB` per payload, `<= 8` concurrent incomplete buffers).
/// Accepts both Google's two-frame `LAST_CHUNK` contract and third-party single-frame
/// `[body, flags=LAST_CHUNK]` frames when offsets and total size match.
#[derive(Default)]
pub struct BytesReassembler {
    in_flight: HashMap<i64, PartialBytes>,
}

impl BytesReassembler {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(
        &mut self,
        header: &PayloadHeader,
        chunk: &PayloadChunk,
    ) -> Result<Option<(i64, Vec<u8>)>, String> {
        if header.payload_type != PAYLOAD_TYPE_BYTES {
            return Err("BytesReassembler erhielt keinen BYTES-Payload".into());
        }
        if header.total_size < 0 {
            return Err("Negatives PayloadHeader.total_size abgelehnt".into());
        }
        let total_size = usize::try_from(header.total_size)
            .map_err(|_| "PayloadHeader.total_size überläuft usize".to_string())?;
        if total_size > MAX_BYTES_PAYLOAD_LEN {
            return Err(format!(
                "BYTES-Payload überschreitet Limit ({total_size} > {MAX_BYTES_PAYLOAD_LEN})"
            ));
        }
        if chunk.offset < 0 {
            return Err("Negatives PayloadChunk.offset abgelehnt".into());
        }
        let offset = usize::try_from(chunk.offset)
            .map_err(|_| "PayloadChunk.offset überläuft usize".to_string())?;

        if !self.in_flight.contains_key(&header.id) {
            if self.in_flight.len() >= MAX_INCOMPLETE_BYTES_BUFFERS {
                return Err(format!(
                    "Zu viele unvollständige BYTES-Payloads gleichzeitig (Limit {MAX_INCOMPLETE_BYTES_BUFFERS})"
                ));
            }
            self.in_flight.insert(
                header.id,
                PartialBytes {
                    total_size,
                    buf: Vec::with_capacity(total_size.min(64 * 1024)),
                },
            );
        }

        let entry = self
            .in_flight
            .get_mut(&header.id)
            .ok_or_else(|| "Interner Reassembler-Fehler".to_string())?;
        if entry.total_size != total_size {
            self.in_flight.remove(&header.id);
            return Err("Widersprüchliches total_size innerhalb eines BYTES-Payloads".into());
        }
        let current_len = entry.buf.len();
        if offset != current_len {
            self.in_flight.remove(&header.id);
            return Err(format!(
                "Lückenhaftes BYTES-Offset {offset} (erwartet {current_len})"
            ));
        }
        let new_len = entry
            .buf
            .len()
            .checked_add(chunk.body.len())
            .ok_or_else(|| "BYTES-Längenüberlauf".to_string())?;
        if new_len > entry.total_size {
            self.in_flight.remove(&header.id);
            return Err("BYTES-Chunk überschreitet deklarierte total_size".into());
        }
        if !chunk.body.is_empty() {
            entry.buf.extend_from_slice(&chunk.body);
        }

        if chunk.is_last() {
            let finished = self
                .in_flight
                .remove(&header.id)
                .ok_or_else(|| "Interner Reassembler-Fehler".to_string())?;
            if finished.buf.len() != finished.total_size {
                return Err(format!(
                    "BYTES-Payload endete vorzeitig ({} != {})",
                    finished.buf.len(),
                    finished.total_size
                ));
            }
            Ok(Some((header.id, finished.buf)))
        } else {
            Ok(None)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quickshare_bytes_two_frame_one_frame_zero_and_cap() {
        // Outbound produces two-frame LAST_CHUNK contract
        let frames = build_bytes_payload_frames(10, b"hello");
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].payload_chunk.as_ref().unwrap().flags, 0);
        assert_eq!(frames[0].payload_chunk.as_ref().unwrap().body, b"hello");
        assert_eq!(
            frames[1].payload_chunk.as_ref().unwrap().flags,
            CHUNK_FLAG_LAST_CHUNK
        );
        assert_eq!(frames[1].payload_chunk.as_ref().unwrap().offset, 5);
        assert!(frames[1].payload_chunk.as_ref().unwrap().body.is_empty());

        let mut reasm = BytesReassembler::new();
        assert_eq!(
            reasm
                .push(
                    frames[0].payload_header.as_ref().unwrap(),
                    frames[0].payload_chunk.as_ref().unwrap()
                )
                .unwrap(),
            None
        );
        assert_eq!(
            reasm
                .push(
                    frames[1].payload_header.as_ref().unwrap(),
                    frames[1].payload_chunk.as_ref().unwrap()
                )
                .unwrap(),
            Some((10, b"hello".to_vec()))
        );

        // Single-frame third-party peer accepted
        let single_hdr = PayloadHeader {
            id: 11,
            payload_type: PAYLOAD_TYPE_BYTES,
            total_size: 3,
            ..PayloadHeader::default()
        };
        let single_chunk = PayloadChunk {
            flags: CHUNK_FLAG_LAST_CHUNK,
            offset: 0,
            body: b"abc".to_vec(),
        };
        assert_eq!(
            reasm.push(&single_hdr, &single_chunk).unwrap(),
            Some((11, b"abc".to_vec()))
        );

        // 0-byte payload
        let empty = build_bytes_payload_frames(12, b"");
        assert_eq!(empty.len(), 1);
        assert_eq!(
            reasm
                .push(
                    empty[0].payload_header.as_ref().unwrap(),
                    empty[0].payload_chunk.as_ref().unwrap()
                )
                .unwrap(),
            Some((12, Vec::new()))
        );

        // Concurrent incomplete buffer cap (H2)
        for i in 0..MAX_INCOMPLETE_BYTES_BUFFERS {
            let hdr = PayloadHeader {
                id: 100 + i as i64,
                payload_type: PAYLOAD_TYPE_BYTES,
                total_size: 10,
                ..PayloadHeader::default()
            };
            let ch = PayloadChunk {
                flags: 0,
                offset: 0,
                body: vec![1],
            };
            assert!(reasm.push(&hdr, &ch).unwrap().is_none());
        }
        let overflow_hdr = PayloadHeader {
            id: 999,
            payload_type: PAYLOAD_TYPE_BYTES,
            total_size: 10,
            ..PayloadHeader::default()
        };
        assert!(reasm
            .push(
                &overflow_hdr,
                &PayloadChunk {
                    flags: 0,
                    offset: 0,
                    body: vec![1]
                }
            )
            .is_err());
    }
}
