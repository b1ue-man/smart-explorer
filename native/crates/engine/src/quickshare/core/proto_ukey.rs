//! Clean-room Protobuf codecs for `ukey.proto` and `GenericPublicKey`/`EcP256PublicKey`.

use super::proto_wire::{Decoder, Encoder, WireError};

pub const UKEY2_TYPE_ALERT: i32 = 1;
pub const UKEY2_TYPE_CLIENT_INIT: i32 = 2;
pub const UKEY2_TYPE_SERVER_INIT: i32 = 3;
pub const UKEY2_TYPE_CLIENT_FINISH: i32 = 4;

pub const UKEY2_CIPHER_P256_SHA512: i32 = 100;
pub const UKEY2_CIPHER_CURVE25519_SHA512: i32 = 200;

pub const ALERT_BAD_MESSAGE: i32 = 1;
pub const ALERT_BAD_MESSAGE_TYPE: i32 = 2;
pub const ALERT_INCORRECT_MESSAGE: i32 = 3;
pub const ALERT_BAD_MESSAGE_DATA: i32 = 4;
pub const ALERT_BAD_VERSION: i32 = 100;
pub const ALERT_BAD_RANDOM: i32 = 101;
pub const ALERT_BAD_HANDSHAKE_CIPHER: i32 = 102;
pub const ALERT_BAD_NEXT_PROTOCOL: i32 = 103;
pub const ALERT_BAD_PUBLIC_KEY: i32 = 104;
pub const ALERT_INTERNAL_ERROR: i32 = 200;

pub const PUBLIC_KEY_TYPE_EC_P256: i32 = 1;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ukey2Message {
    pub message_type: i32,
    pub message_data: Vec<u8>,
}

impl Ukey2Message {
    pub fn encode(&self) -> Vec<u8> {
        let mut enc = Encoder::new();
        enc.int32(1, self.message_type);
        enc.bytes(2, &self.message_data);
        enc.finish()
    }

    pub fn decode(data: &[u8]) -> Result<Self, WireError> {
        let mut dec = Decoder::new(data)?;
        let mut message_type = None;
        let mut message_data = Vec::new();
        while let Some((field, value)) = dec.next_field()? {
            match field {
                1 => message_type = Some(value.as_i32()?),
                2 => message_data = value.as_bytes()?.to_vec(),
                _ => {}
            }
        }
        Ok(Self {
            message_type: message_type.ok_or(WireError::MissingField("message_type"))?,
            message_data,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ukey2Alert {
    pub alert_type: i32,
    pub error_message: Option<String>,
}

impl Ukey2Alert {
    pub fn encode(&self) -> Vec<u8> {
        let mut enc = Encoder::new();
        enc.int32(1, self.alert_type);
        if let Some(msg) = &self.error_message {
            enc.string(2, msg);
        }
        enc.finish()
    }

    pub fn decode(data: &[u8]) -> Result<Self, WireError> {
        let mut dec = Decoder::new(data)?;
        let mut alert_type = None;
        let mut error_message = None;
        while let Some((field, value)) = dec.next_field()? {
            match field {
                1 => alert_type = Some(value.as_i32()?),
                2 => error_message = Some(value.as_str()?.to_string()),
                _ => {}
            }
        }
        Ok(Self {
            alert_type: alert_type.ok_or(WireError::MissingField("type"))?,
            error_message,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CipherCommitment {
    pub handshake_cipher: i32,
    pub commitment: Vec<u8>,
}

impl CipherCommitment {
    pub fn encode(&self) -> Vec<u8> {
        let mut enc = Encoder::new();
        enc.int32(1, self.handshake_cipher);
        enc.bytes(2, &self.commitment);
        enc.finish()
    }

    pub fn decode_with(mut dec: Decoder<'_>) -> Result<Self, WireError> {
        let mut handshake_cipher = None;
        let mut commitment = None;
        while let Some((field, value)) = dec.next_field()? {
            match field {
                1 => handshake_cipher = Some(value.as_i32()?),
                2 => commitment = Some(value.as_bytes()?.to_vec()),
                _ => {}
            }
        }
        Ok(Self {
            handshake_cipher: handshake_cipher.ok_or(WireError::MissingField("handshake_cipher"))?,
            commitment: commitment.ok_or(WireError::MissingField("commitment"))?,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ukey2ClientInit {
    pub version: i32,
    pub random: Vec<u8>,
    pub cipher_commitments: Vec<CipherCommitment>,
    pub next_protocol: String,
}

impl Ukey2ClientInit {
    pub fn encode(&self) -> Vec<u8> {
        let mut enc = Encoder::new();
        enc.int32(1, self.version);
        enc.bytes(2, &self.random);
        for item in &self.cipher_commitments {
            enc.message(3, &item.encode());
        }
        enc.string(4, &self.next_protocol);
        enc.finish()
    }

    pub fn decode(data: &[u8]) -> Result<Self, WireError> {
        let mut dec = Decoder::new(data)?;
        let mut version = None;
        let mut random = None;
        let mut cipher_commitments = Vec::new();
        let mut next_protocol = None;
        while let Some((field, value)) = dec.next_field()? {
            match field {
                1 => version = Some(value.as_i32()?),
                2 => random = Some(value.as_bytes()?.to_vec()),
                3 => {
                    let sub = dec.nested(value.as_bytes()?)?;
                    cipher_commitments.push(CipherCommitment::decode_with(sub)?);
                }
                4 => next_protocol = Some(value.as_str()?.to_string()),
                _ => {}
            }
        }
        Ok(Self {
            version: version.ok_or(WireError::MissingField("version"))?,
            random: random.ok_or(WireError::MissingField("random"))?,
            cipher_commitments,
            next_protocol: next_protocol.ok_or(WireError::MissingField("next_protocol"))?,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ukey2ServerInit {
    pub version: i32,
    pub random: Vec<u8>,
    pub handshake_cipher: i32,
    pub public_key: Vec<u8>,
}

impl Ukey2ServerInit {
    pub fn encode(&self) -> Vec<u8> {
        let mut enc = Encoder::new();
        enc.int32(1, self.version);
        enc.bytes(2, &self.random);
        enc.int32(3, self.handshake_cipher);
        enc.bytes(4, &self.public_key);
        enc.finish()
    }

    pub fn decode(data: &[u8]) -> Result<Self, WireError> {
        let mut dec = Decoder::new(data)?;
        let mut version = None;
        let mut random = None;
        let mut handshake_cipher = None;
        let mut public_key = None;
        while let Some((field, value)) = dec.next_field()? {
            match field {
                1 => version = Some(value.as_i32()?),
                2 => random = Some(value.as_bytes()?.to_vec()),
                3 => handshake_cipher = Some(value.as_i32()?),
                4 => public_key = Some(value.as_bytes()?.to_vec()),
                _ => {}
            }
        }
        Ok(Self {
            version: version.ok_or(WireError::MissingField("version"))?,
            random: random.ok_or(WireError::MissingField("random"))?,
            handshake_cipher: handshake_cipher.ok_or(WireError::MissingField("handshake_cipher"))?,
            public_key: public_key.ok_or(WireError::MissingField("public_key"))?,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ukey2ClientFinished {
    pub public_key: Vec<u8>,
}

impl Ukey2ClientFinished {
    pub fn encode(&self) -> Vec<u8> {
        let mut enc = Encoder::new();
        enc.bytes(1, &self.public_key);
        enc.finish()
    }

    pub fn decode(data: &[u8]) -> Result<Self, WireError> {
        let mut dec = Decoder::new(data)?;
        let mut public_key = None;
        while let Some((field, value)) = dec.next_field()? {
            if field == 1 {
                public_key = Some(value.as_bytes()?.to_vec());
            }
        }
        Ok(Self {
            public_key: public_key.ok_or(WireError::MissingField("public_key"))?,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EcP256PublicKey {
    pub x: Vec<u8>,
    pub y: Vec<u8>,
}

impl EcP256PublicKey {
    pub fn encode(&self) -> Vec<u8> {
        let mut enc = Encoder::new();
        enc.bytes(1, &self.x);
        enc.bytes(2, &self.y);
        enc.finish()
    }

    pub fn decode_with(mut dec: Decoder<'_>) -> Result<Self, WireError> {
        let mut x = None;
        let mut y = None;
        while let Some((field, value)) = dec.next_field()? {
            match field {
                1 => x = Some(value.as_bytes()?.to_vec()),
                2 => y = Some(value.as_bytes()?.to_vec()),
                _ => {}
            }
        }
        Ok(Self {
            x: x.ok_or(WireError::MissingField("x"))?,
            y: y.ok_or(WireError::MissingField("y"))?,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GenericPublicKey {
    pub key_type: i32,
    pub ec_p256: Option<EcP256PublicKey>,
}

impl GenericPublicKey {
    pub fn encode(&self) -> Vec<u8> {
        let mut enc = Encoder::new();
        enc.int32(1, self.key_type);
        if let Some(ec) = &self.ec_p256 {
            enc.message(2, &ec.encode());
        }
        enc.finish()
    }

    pub fn decode(data: &[u8]) -> Result<Self, WireError> {
        let mut dec = Decoder::new(data)?;
        let mut key_type = None;
        let mut ec_p256 = None;
        while let Some((field, value)) = dec.next_field()? {
            match field {
                1 => key_type = Some(value.as_i32()?),
                2 => {
                    let sub = dec.nested(value.as_bytes()?)?;
                    ec_p256 = Some(EcP256PublicKey::decode_with(sub)?);
                }
                _ => {}
            }
        }
        Ok(Self {
            key_type: key_type.ok_or(WireError::MissingField("type"))?,
            ec_p256,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quickshare_proto_ukey_roundtrip() {
        let ci = Ukey2ClientInit {
            version: 1,
            random: vec![0x11; 32],
            cipher_commitments: vec![CipherCommitment {
                handshake_cipher: UKEY2_CIPHER_P256_SHA512,
                commitment: vec![0xAA; 64],
            }],
            next_protocol: "AES_256_CBC-HMAC_SHA256".into(),
        };
        let outer = Ukey2Message {
            message_type: UKEY2_TYPE_CLIENT_INIT,
            message_data: ci.encode(),
        };
        let decoded_outer = Ukey2Message::decode(&outer.encode()).unwrap();
        assert_eq!(decoded_outer.message_type, UKEY2_TYPE_CLIENT_INIT);
        assert_eq!(
            Ukey2ClientInit::decode(&decoded_outer.message_data).unwrap(),
            ci
        );

        let pub_key = GenericPublicKey {
            key_type: PUBLIC_KEY_TYPE_EC_P256,
            ec_p256: Some(EcP256PublicKey {
                x: vec![0x00, 0x80, 0x01],
                y: vec![0x7F, 0x02],
            }),
        };
        assert_eq!(
            GenericPublicKey::decode(&pub_key.encode()).unwrap(),
            pub_key
        );
    }
}
