//! Clean-room Protobuf codecs for `offline_wire_formats.proto` (Nearby Connections v1).

pub use super::proto_payload::{
    ControlMessage, PayloadChunk, PayloadHeader, PayloadTransferFrame, CHUNK_FLAG_LAST_CHUNK,
    CONTROL_EVENT_PAYLOAD_CANCELED, CONTROL_EVENT_PAYLOAD_ERROR,
    CONTROL_EVENT_PAYLOAD_RECEIVED_ACK, PACKET_TYPE_CONTROL, PACKET_TYPE_DATA,
    PACKET_TYPE_PAYLOAD_ACK, PAYLOAD_TYPE_BYTES, PAYLOAD_TYPE_FILE, PAYLOAD_TYPE_STREAM,
};
use super::proto_wire::{Decoder, Encoder, FieldValue, WireError};

pub const OFFLINE_VERSION_V1: i32 = 1;

pub const V1_FRAME_CONNECTION_REQUEST: i32 = 1;
pub const V1_FRAME_CONNECTION_RESPONSE: i32 = 2;
pub const V1_FRAME_PAYLOAD_TRANSFER: i32 = 3;
pub const V1_FRAME_BANDWIDTH_UPGRADE_NEGOTIATION: i32 = 4;
pub const V1_FRAME_KEEP_ALIVE: i32 = 5;
pub const V1_FRAME_DISCONNECTION: i32 = 6;

pub const MEDIUM_WIFI_LAN: i32 = 5;

pub const CONN_RESP_UNKNOWN: i32 = 0;
pub const CONN_RESP_ACCEPT: i32 = 1;
pub const CONN_RESP_REJECT: i32 = 2;

pub const OS_TYPE_UNKNOWN: i32 = 0;
pub const OS_TYPE_ANDROID: i32 = 1;
pub const OS_TYPE_WINDOWS: i32 = 3;
pub const OS_TYPE_LINUX: i32 = 100;

pub const BWU_EVENT_UPGRADE_PATH_AVAILABLE: i32 = 1;
pub const BWU_EVENT_UPGRADE_FAILURE: i32 = 5;
pub const BWU_EVENT_UPGRADE_PATH_REQUEST: i32 = 7;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConnectionRequestFrame {
    pub endpoint_id: String,
    pub endpoint_name: String,
    pub handshake_data: Vec<u8>,
    pub nonce: i32,
    pub mediums: Vec<i32>,
    pub endpoint_info: Vec<u8>,
    pub keep_alive_interval_millis: Option<i32>,
    pub keep_alive_timeout_millis: Option<i32>,
}

impl ConnectionRequestFrame {
    pub fn encode(&self) -> Vec<u8> {
        let mut enc = Encoder::new();
        if !self.endpoint_id.is_empty() {
            enc.string(1, &self.endpoint_id);
        }
        if !self.endpoint_name.is_empty() {
            enc.string(2, &self.endpoint_name);
        }
        if !self.handshake_data.is_empty() {
            enc.bytes(3, &self.handshake_data);
        }
        if self.nonce != 0 {
            enc.int32(4, self.nonce);
        }
        for &m in &self.mediums {
            enc.int32(5, m);
        }
        if !self.endpoint_info.is_empty() {
            enc.bytes(6, &self.endpoint_info);
        }
        if let Some(v) = self.keep_alive_interval_millis {
            enc.int32(8, v);
        }
        if let Some(v) = self.keep_alive_timeout_millis {
            enc.int32(9, v);
        }
        enc.finish()
    }

    pub fn decode_with(mut dec: Decoder<'_>) -> Result<Self, WireError> {
        let mut out = Self::default();
        while let Some((field, value)) = dec.next_field()? {
            match field {
                1 => out.endpoint_id = value.as_str()?.to_string(),
                2 => out.endpoint_name = value.as_str()?.to_string(),
                3 => out.handshake_data = value.as_bytes()?.to_vec(),
                4 => out.nonce = value.as_i32()?,
                5 => match value {
                    FieldValue::Varint(v) => out.mediums.push(v as i32),
                    FieldValue::Bytes(packed) => {
                        for v in Decoder::decode_packed_varints(packed)? {
                            out.mediums.push(v as i32);
                        }
                    }
                    _ => return Err(WireError::InvalidValue("mediums")),
                },
                6 => out.endpoint_info = value.as_bytes()?.to_vec(),
                8 => out.keep_alive_interval_millis = Some(value.as_i32()?),
                9 => out.keep_alive_timeout_millis = Some(value.as_i32()?),
                _ => {}
            }
        }
        Ok(out)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OfflineConnectionResponseFrame {
    pub status: i32,
    pub response: i32,
    pub os_type: Option<i32>,
    pub safe_to_disconnect_version: Option<i32>,
    pub keep_alive_timeout_millis: Option<i32>,
}

impl OfflineConnectionResponseFrame {
    pub fn accept(os_type: i32) -> Self {
        Self {
            status: 0,
            response: CONN_RESP_ACCEPT,
            os_type: Some(os_type),
            safe_to_disconnect_version: Some(0),
            keep_alive_timeout_millis: Some(30_000),
        }
    }

    pub fn is_accepted(&self) -> bool {
        self.response == CONN_RESP_ACCEPT
            || (self.response == CONN_RESP_UNKNOWN && self.status == 0)
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut enc = Encoder::new();
        enc.int32(1, self.status);
        enc.int32(3, self.response);
        if let Some(os) = self.os_type {
            let mut os_enc = Encoder::new();
            os_enc.int32(1, os);
            enc.message(4, &os_enc.finish());
        }
        if let Some(v) = self.safe_to_disconnect_version {
            enc.int32(7, v);
        }
        if let Some(v) = self.keep_alive_timeout_millis {
            enc.int32(9, v);
        }
        enc.finish()
    }

    pub fn decode_with(mut dec: Decoder<'_>) -> Result<Self, WireError> {
        let mut out = Self::default();
        while let Some((field, value)) = dec.next_field()? {
            match field {
                1 => out.status = value.as_i32()?,
                3 => out.response = value.as_i32()?,
                4 => {
                    let mut os_dec = dec.nested(value.as_bytes()?)?;
                    while let Some((f, v)) = os_dec.next_field()? {
                        if f == 1 {
                            out.os_type = Some(v.as_i32()?);
                        }
                    }
                }
                7 => out.safe_to_disconnect_version = Some(value.as_i32()?),
                9 => out.keep_alive_timeout_millis = Some(value.as_i32()?),
                _ => {}
            }
        }
        Ok(out)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BandwidthUpgradeNegotiationFrame {
    pub event_type: i32,
    pub medium: Option<i32>,
}

impl BandwidthUpgradeNegotiationFrame {
    pub fn upgrade_failure(medium: Option<i32>) -> Self {
        Self {
            event_type: BWU_EVENT_UPGRADE_FAILURE,
            medium,
        }
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut enc = Encoder::new();
        enc.int32(1, self.event_type);
        if let Some(medium) = self.medium {
            let mut info = Encoder::new();
            info.int32(1, medium);
            enc.message(2, &info.finish());
        }
        enc.finish()
    }

    pub fn decode_with(mut dec: Decoder<'_>) -> Result<Self, WireError> {
        let mut out = Self::default();
        while let Some((field, value)) = dec.next_field()? {
            match field {
                1 => out.event_type = value.as_i32()?,
                2 => {
                    let mut info = dec.nested(value.as_bytes()?)?;
                    while let Some((f, v)) = info.next_field()? {
                        if f == 1 {
                            out.medium = Some(v.as_i32()?);
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(out)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeepAliveFrame {
    pub ack: bool,
    pub seq_num: u32,
}

impl KeepAliveFrame {
    pub fn encode(&self) -> Vec<u8> {
        let mut enc = Encoder::new();
        enc.bool(1, self.ack);
        enc.uint32(2, self.seq_num);
        enc.finish()
    }

    pub fn decode_with(mut dec: Decoder<'_>) -> Result<Self, WireError> {
        let mut out = Self::default();
        while let Some((field, value)) = dec.next_field()? {
            match field {
                1 => out.ack = value.as_bool()?,
                2 => out.seq_num = value.as_u32()?,
                _ => {}
            }
        }
        Ok(out)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DisconnectionFrame {
    pub request_safe_to_disconnect: bool,
    pub ack_safe_to_disconnect: bool,
}

impl DisconnectionFrame {
    pub fn encode(&self) -> Vec<u8> {
        let mut enc = Encoder::new();
        if self.request_safe_to_disconnect {
            enc.bool(1, true);
        }
        if self.ack_safe_to_disconnect {
            enc.bool(2, true);
        }
        enc.finish()
    }

    pub fn decode_with(mut dec: Decoder<'_>) -> Result<Self, WireError> {
        let mut out = Self::default();
        while let Some((field, value)) = dec.next_field()? {
            match field {
                1 => out.request_safe_to_disconnect = value.as_bool()?,
                2 => out.ack_safe_to_disconnect = value.as_bool()?,
                _ => {}
            }
        }
        Ok(out)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OfflineFrame {
    ConnectionRequest(ConnectionRequestFrame),
    ConnectionResponse(OfflineConnectionResponseFrame),
    PayloadTransfer(PayloadTransferFrame),
    BandwidthUpgradeNegotiation(BandwidthUpgradeNegotiationFrame),
    KeepAlive(KeepAliveFrame),
    Disconnection(DisconnectionFrame),
    Unknown(i32),
}

impl OfflineFrame {
    pub fn encode(&self) -> Vec<u8> {
        let mut v1 = Encoder::new();
        match self {
            Self::ConnectionRequest(f) => {
                v1.int32(1, V1_FRAME_CONNECTION_REQUEST);
                v1.message(2, &f.encode());
            }
            Self::ConnectionResponse(f) => {
                v1.int32(1, V1_FRAME_CONNECTION_RESPONSE);
                v1.message(3, &f.encode());
            }
            Self::PayloadTransfer(f) => {
                v1.int32(1, V1_FRAME_PAYLOAD_TRANSFER);
                v1.message(4, &f.encode());
            }
            Self::BandwidthUpgradeNegotiation(f) => {
                v1.int32(1, V1_FRAME_BANDWIDTH_UPGRADE_NEGOTIATION);
                v1.message(5, &f.encode());
            }
            Self::KeepAlive(f) => {
                v1.int32(1, V1_FRAME_KEEP_ALIVE);
                v1.message(6, &f.encode());
            }
            Self::Disconnection(f) => {
                v1.int32(1, V1_FRAME_DISCONNECTION);
                v1.message(7, &f.encode());
            }
            Self::Unknown(t) => v1.int32(1, *t),
        }
        let mut outer = Encoder::new();
        outer.int32(1, OFFLINE_VERSION_V1);
        outer.message(2, &v1.finish());
        outer.finish()
    }

    pub fn decode(data: &[u8]) -> Result<Self, WireError> {
        let mut outer = Decoder::new(data)?;
        let mut version = 0i32;
        let mut v1_bytes: Option<&[u8]> = None;
        while let Some((field, value)) = outer.next_field()? {
            match field {
                1 => version = value.as_i32()?,
                2 => v1_bytes = Some(value.as_bytes()?),
                _ => {}
            }
        }
        if version != OFFLINE_VERSION_V1 {
            return Err(WireError::InvalidValue("unsupported OfflineFrame version"));
        }
        let mut v1 = outer.nested(v1_bytes.ok_or(WireError::MissingField("v1"))?)?;
        let mut frame_type = 0i32;
        let mut conn_req = None;
        let mut conn_resp = None;
        let mut payload = None;
        let mut bwu = None;
        let mut keep_alive = None;
        let mut disconnect = None;
        while let Some((field, value)) = v1.next_field()? {
            match field {
                1 => frame_type = value.as_i32()?,
                2 => conn_req = Some(ConnectionRequestFrame::decode_with(v1.nested(value.as_bytes()?)?)?),
                3 => conn_resp = Some(OfflineConnectionResponseFrame::decode_with(v1.nested(value.as_bytes()?)?)?),
                4 => payload = Some(PayloadTransferFrame::decode_with(v1.nested(value.as_bytes()?)?)?),
                5 => bwu = Some(BandwidthUpgradeNegotiationFrame::decode_with(v1.nested(value.as_bytes()?)?)?),
                6 => keep_alive = Some(KeepAliveFrame::decode_with(v1.nested(value.as_bytes()?)?)?),
                7 => disconnect = Some(DisconnectionFrame::decode_with(v1.nested(value.as_bytes()?)?)?),
                _ => {}
            }
        }
        match frame_type {
            V1_FRAME_CONNECTION_REQUEST => Ok(Self::ConnectionRequest(conn_req.unwrap_or_default())),
            V1_FRAME_CONNECTION_RESPONSE => Ok(Self::ConnectionResponse(conn_resp.unwrap_or_default())),
            V1_FRAME_PAYLOAD_TRANSFER => Ok(Self::PayloadTransfer(payload.unwrap_or_default())),
            V1_FRAME_BANDWIDTH_UPGRADE_NEGOTIATION => {
                Ok(Self::BandwidthUpgradeNegotiation(bwu.unwrap_or_default()))
            }
            V1_FRAME_KEEP_ALIVE => Ok(Self::KeepAlive(keep_alive.unwrap_or_default())),
            V1_FRAME_DISCONNECTION => Ok(Self::Disconnection(disconnect.unwrap_or_default())),
            other => Ok(Self::Unknown(other)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quickshare_proto_offline_frame_roundtrip_all_variants() {
        let frames = vec![
            OfflineFrame::ConnectionRequest(ConnectionRequestFrame {
                endpoint_id: "AB12".into(),
                endpoint_name: "Pixel".into(),
                handshake_data: vec![1, 2],
                nonce: 77,
                mediums: vec![MEDIUM_WIFI_LAN],
                endpoint_info: vec![0x06, 1, 2],
                keep_alive_interval_millis: Some(5000),
                keep_alive_timeout_millis: Some(30_000),
            }),
            OfflineFrame::ConnectionResponse(OfflineConnectionResponseFrame::accept(OS_TYPE_LINUX)),
            OfflineFrame::PayloadTransfer(PayloadTransferFrame {
                packet_type: PACKET_TYPE_DATA,
                payload_header: Some(PayloadHeader {
                    id: 123_456,
                    payload_type: PAYLOAD_TYPE_FILE,
                    total_size: 4096,
                    is_sensitive: false,
                    file_name: Some("doc.pdf".into()),
                    parent_folder: Some("a/b".into()),
                }),
                payload_chunk: Some(PayloadChunk {
                    flags: 0,
                    offset: 0,
                    body: vec![0x42; 8],
                }),
                control_message: None,
            }),
            OfflineFrame::BandwidthUpgradeNegotiation(
                BandwidthUpgradeNegotiationFrame::upgrade_failure(Some(MEDIUM_WIFI_LAN)),
            ),
            OfflineFrame::KeepAlive(KeepAliveFrame {
                ack: true,
                seq_num: 9,
            }),
            OfflineFrame::Disconnection(DisconnectionFrame {
                request_safe_to_disconnect: true,
                ack_safe_to_disconnect: false,
            }),
        ];
        for frame in frames {
            assert_eq!(OfflineFrame::decode(&frame.encode()).unwrap(), frame);
        }
    }
}
