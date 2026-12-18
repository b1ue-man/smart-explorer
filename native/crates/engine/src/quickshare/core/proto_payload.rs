//! Clean-room Protobuf codecs for `PayloadTransferFrame` in `offline_wire_formats.proto`.

use super::proto_wire::{Decoder, Encoder, WireError};

pub const PACKET_TYPE_DATA: i32 = 1;
pub const PACKET_TYPE_CONTROL: i32 = 2;
pub const PACKET_TYPE_PAYLOAD_ACK: i32 = 3;

pub const PAYLOAD_TYPE_BYTES: i32 = 1;
pub const PAYLOAD_TYPE_FILE: i32 = 2;
pub const PAYLOAD_TYPE_STREAM: i32 = 3;

pub const CHUNK_FLAG_LAST_CHUNK: i32 = 0x1;

pub const CONTROL_EVENT_PAYLOAD_ERROR: i32 = 1;
pub const CONTROL_EVENT_PAYLOAD_CANCELED: i32 = 2;
pub const CONTROL_EVENT_PAYLOAD_RECEIVED_ACK: i32 = 3;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PayloadHeader {
    pub id: i64,
    pub payload_type: i32,
    pub total_size: i64,
    pub is_sensitive: bool,
    pub file_name: Option<String>,
    pub parent_folder: Option<String>,
}

impl PayloadHeader {
    pub fn encode(&self) -> Vec<u8> {
        let mut enc = Encoder::new();
        enc.int64(1, self.id);
        enc.int32(2, self.payload_type);
        enc.int64(3, self.total_size);
        if self.is_sensitive {
            enc.bool(4, true);
        }
        if let Some(name) = &self.file_name {
            enc.string(5, name);
        }
        if let Some(folder) = &self.parent_folder {
            enc.string(6, folder);
        }
        enc.finish()
    }

    pub fn decode_with(mut dec: Decoder<'_>) -> Result<Self, WireError> {
        let mut out = Self::default();
        while let Some((field, value)) = dec.next_field()? {
            match field {
                1 => out.id = value.as_i64()?,
                2 => out.payload_type = value.as_i32()?,
                3 => out.total_size = value.as_i64()?,
                4 => out.is_sensitive = value.as_bool()?,
                5 => out.file_name = Some(value.as_str()?.to_string()),
                6 => out.parent_folder = Some(value.as_str()?.to_string()),
                _ => {}
            }
        }
        Ok(out)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PayloadChunk {
    pub flags: i32,
    pub offset: i64,
    pub body: Vec<u8>,
}

impl PayloadChunk {
    pub fn is_last(&self) -> bool {
        (self.flags & CHUNK_FLAG_LAST_CHUNK) != 0
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut enc = Encoder::new();
        enc.int32(1, self.flags);
        enc.int64(2, self.offset);
        if !self.body.is_empty() {
            enc.bytes(3, &self.body);
        }
        enc.finish()
    }

    pub fn decode_with(mut dec: Decoder<'_>) -> Result<Self, WireError> {
        let mut out = Self::default();
        while let Some((field, value)) = dec.next_field()? {
            match field {
                1 => out.flags = value.as_i32()?,
                2 => out.offset = value.as_i64()?,
                3 => out.body = value.as_bytes()?.to_vec(),
                _ => {}
            }
        }
        Ok(out)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ControlMessage {
    pub event: i32,
    pub offset: i64,
}

impl ControlMessage {
    pub fn encode(&self) -> Vec<u8> {
        let mut enc = Encoder::new();
        enc.int32(1, self.event);
        enc.int64(2, self.offset);
        enc.finish()
    }

    pub fn decode_with(mut dec: Decoder<'_>) -> Result<Self, WireError> {
        let mut out = Self::default();
        while let Some((field, value)) = dec.next_field()? {
            match field {
                1 => out.event = value.as_i32()?,
                2 => out.offset = value.as_i64()?,
                _ => {}
            }
        }
        Ok(out)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PayloadTransferFrame {
    pub packet_type: i32,
    pub payload_header: Option<PayloadHeader>,
    pub payload_chunk: Option<PayloadChunk>,
    pub control_message: Option<ControlMessage>,
}

impl PayloadTransferFrame {
    pub fn encode(&self) -> Vec<u8> {
        let mut enc = Encoder::new();
        enc.int32(1, self.packet_type);
        if let Some(h) = &self.payload_header {
            enc.message(2, &h.encode());
        }
        if let Some(c) = &self.payload_chunk {
            enc.message(3, &c.encode());
        }
        if let Some(ctrl) = &self.control_message {
            enc.message(4, &ctrl.encode());
        }
        enc.finish()
    }

    pub fn decode_with(mut dec: Decoder<'_>) -> Result<Self, WireError> {
        let mut out = Self::default();
        while let Some((field, value)) = dec.next_field()? {
            match field {
                1 => out.packet_type = value.as_i32()?,
                2 => {
                    let sub = dec.nested(value.as_bytes()?)?;
                    out.payload_header = Some(PayloadHeader::decode_with(sub)?);
                }
                3 => {
                    let sub = dec.nested(value.as_bytes()?)?;
                    out.payload_chunk = Some(PayloadChunk::decode_with(sub)?);
                }
                4 => {
                    let sub = dec.nested(value.as_bytes()?)?;
                    out.control_message = Some(ControlMessage::decode_with(sub)?);
                }
                _ => {}
            }
        }
        Ok(out)
    }
}
