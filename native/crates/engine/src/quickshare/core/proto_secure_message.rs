//! Clean-room Protobuf codecs for `securemessage.proto`,
//! `device_to_device_messages.proto`, and `GcmMetadata` (`securegcm.proto`).

use super::proto_wire::{Decoder, Encoder, WireError};

pub const SIG_SCHEME_HMAC_SHA256: i32 = 1;
pub const ENC_SCHEME_NONE: i32 = 1;
pub const ENC_SCHEME_AES_256_CBC: i32 = 2;
pub const GCM_TYPE_DEVICE_TO_DEVICE_MESSAGE: i32 = 13;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SecureMessage {
    pub header_and_body: Vec<u8>,
    pub signature: Vec<u8>,
}

impl SecureMessage {
    pub fn encode(&self) -> Vec<u8> {
        let mut enc = Encoder::new();
        enc.bytes(1, &self.header_and_body);
        enc.bytes(2, &self.signature);
        enc.finish()
    }

    pub fn decode(data: &[u8]) -> Result<Self, WireError> {
        let mut dec = Decoder::new(data)?;
        let mut header_and_body = None;
        let mut signature = None;
        while let Some((field, value)) = dec.next_field()? {
            match field {
                1 => header_and_body = Some(value.as_bytes()?.to_vec()),
                2 => signature = Some(value.as_bytes()?.to_vec()),
                _ => {}
            }
        }
        Ok(Self {
            header_and_body: header_and_body.ok_or(WireError::MissingField("header_and_body"))?,
            signature: signature.ok_or(WireError::MissingField("signature"))?,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SecureMessageHeader {
    pub signature_scheme: i32,
    pub encryption_scheme: i32,
    pub iv: Vec<u8>,
    pub public_metadata: Option<Vec<u8>>,
    pub associated_data_length: u32,
}

impl SecureMessageHeader {
    pub fn encode(&self) -> Vec<u8> {
        let mut enc = Encoder::new();
        enc.int32(1, self.signature_scheme);
        enc.int32(2, self.encryption_scheme);
        if !self.iv.is_empty() {
            enc.bytes(5, &self.iv);
        }
        if let Some(meta) = &self.public_metadata {
            enc.bytes(6, meta);
        }
        if self.associated_data_length != 0 {
            enc.uint32(7, self.associated_data_length);
        }
        enc.finish()
    }

    pub fn decode_with(mut dec: Decoder<'_>) -> Result<Self, WireError> {
        let mut signature_scheme = None;
        let mut encryption_scheme = None;
        let mut iv = Vec::new();
        let mut public_metadata = None;
        let mut associated_data_length = 0u32;
        while let Some((field, value)) = dec.next_field()? {
            match field {
                1 => signature_scheme = Some(value.as_i32()?),
                2 => encryption_scheme = Some(value.as_i32()?),
                5 => iv = value.as_bytes()?.to_vec(),
                6 => public_metadata = Some(value.as_bytes()?.to_vec()),
                7 => associated_data_length = value.as_u32()?,
                _ => {}
            }
        }
        Ok(Self {
            signature_scheme: signature_scheme.ok_or(WireError::MissingField("signature_scheme"))?,
            encryption_scheme: encryption_scheme
                .ok_or(WireError::MissingField("encryption_scheme"))?,
            iv,
            public_metadata,
            associated_data_length,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeaderAndBody {
    pub header: SecureMessageHeader,
    pub body: Vec<u8>,
}

impl HeaderAndBody {
    pub fn encode(&self) -> Vec<u8> {
        let mut enc = Encoder::new();
        enc.message(1, &self.header.encode());
        enc.bytes(2, &self.body);
        enc.finish()
    }

    pub fn decode(data: &[u8]) -> Result<Self, WireError> {
        let mut dec = Decoder::new(data)?;
        let mut header = None;
        let mut body = None;
        while let Some((field, value)) = dec.next_field()? {
            match field {
                1 => {
                    let sub = dec.nested(value.as_bytes()?)?;
                    header = Some(SecureMessageHeader::decode_with(sub)?);
                }
                2 => body = Some(value.as_bytes()?.to_vec()),
                _ => {}
            }
        }
        Ok(Self {
            header: header.ok_or(WireError::MissingField("header"))?,
            body: body.ok_or(WireError::MissingField("body"))?,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GcmMetadata {
    pub msg_type: i32,
    pub version: i32,
}

impl GcmMetadata {
    pub fn encode(&self) -> Vec<u8> {
        let mut enc = Encoder::new();
        enc.int32(1, self.msg_type);
        enc.int32(2, self.version);
        enc.finish()
    }

    pub fn decode(data: &[u8]) -> Result<Self, WireError> {
        let mut dec = Decoder::new(data)?;
        let mut msg_type = None;
        let mut version = 0i32;
        while let Some((field, value)) = dec.next_field()? {
            match field {
                1 => msg_type = Some(value.as_i32()?),
                2 => version = value.as_i32()?,
                _ => {}
            }
        }
        Ok(Self {
            msg_type: msg_type.ok_or(WireError::MissingField("type"))?,
            version,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceToDeviceMessage {
    pub message: Vec<u8>,
    pub sequence_number: i32,
}

impl DeviceToDeviceMessage {
    pub fn encode(&self) -> Vec<u8> {
        let mut enc = Encoder::new();
        enc.bytes(1, &self.message);
        enc.int32(2, self.sequence_number);
        enc.finish()
    }

    pub fn decode(data: &[u8]) -> Result<Self, WireError> {
        let mut dec = Decoder::new(data)?;
        let mut message = Vec::new();
        let mut sequence_number = None;
        while let Some((field, value)) = dec.next_field()? {
            match field {
                1 => message = value.as_bytes()?.to_vec(),
                2 => sequence_number = Some(value.as_i32()?),
                _ => {}
            }
        }
        Ok(Self {
            message,
            sequence_number: sequence_number.ok_or(WireError::MissingField("sequence_number"))?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quickshare_proto_secure_message_and_d2d_roundtrip() {
        let hab = HeaderAndBody {
            header: SecureMessageHeader {
                signature_scheme: SIG_SCHEME_HMAC_SHA256,
                encryption_scheme: ENC_SCHEME_AES_256_CBC,
                iv: vec![0x55; 16],
                public_metadata: Some(
                    GcmMetadata {
                        msg_type: GCM_TYPE_DEVICE_TO_DEVICE_MESSAGE,
                        version: 1,
                    }
                    .encode(),
                ),
                associated_data_length: 0,
            },
            body: vec![1, 2, 3, 4],
        };
        let sm = SecureMessage {
            header_and_body: hab.encode(),
            signature: vec![0xCC; 32],
        };
        let dec_sm = SecureMessage::decode(&sm.encode()).unwrap();
        let dec_hab = HeaderAndBody::decode(&dec_sm.header_and_body).unwrap();
        assert_eq!(dec_hab, hab);
        let meta = GcmMetadata::decode(dec_hab.header.public_metadata.as_deref().unwrap()).unwrap();
        assert_eq!(meta.msg_type, GCM_TYPE_DEVICE_TO_DEVICE_MESSAGE);
        assert_eq!(meta.version, 1);

        let d2d = DeviceToDeviceMessage {
            message: vec![9, 8, 7],
            sequence_number: 42,
        };
        assert_eq!(DeviceToDeviceMessage::decode(&d2d.encode()).unwrap(), d2d);
    }
}
