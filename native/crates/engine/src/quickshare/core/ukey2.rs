//! UKEY2 (NIST P-256 + SHA-512 commitment) handshake state machine.
//!
//! Preserves exact outer `Ukey2Message` wire bytes for `raw_msg1 || raw_msg2`
//! and `SHA-512(raw_msg3)` commitment verification, encodes P-256 coordinates in
//! signed big-endian two's complement, and validates peer points via `ring`.

use ring::agreement::{agree_ephemeral, EphemeralPrivateKey, UnparsedPublicKey, ECDH_P256};
use ring::rand::SystemRandom;
use sha2::{Digest, Sha256, Sha512};
use zeroize::Zeroizing;

use super::d2d_crypto::{hkdf_sha256_32, to_four_digit_string, D2DConnectionContextV1};
use super::proto_ukey::{
    CipherCommitment, EcP256PublicKey, GenericPublicKey, Ukey2Alert, Ukey2ClientFinished,
    Ukey2ClientInit, Ukey2Message, Ukey2ServerInit, ALERT_BAD_HANDSHAKE_CIPHER, ALERT_BAD_MESSAGE,
    ALERT_BAD_MESSAGE_DATA, ALERT_BAD_MESSAGE_TYPE, ALERT_BAD_NEXT_PROTOCOL, ALERT_BAD_PUBLIC_KEY,
    ALERT_BAD_RANDOM, ALERT_BAD_VERSION, ALERT_INCORRECT_MESSAGE, PUBLIC_KEY_TYPE_EC_P256,
    UKEY2_CIPHER_P256_SHA512, UKEY2_TYPE_ALERT, UKEY2_TYPE_CLIENT_FINISH, UKEY2_TYPE_CLIENT_INIT,
    UKEY2_TYPE_SERVER_INIT,
};

const UKEY2_VERSION: i32 = 1;
const UKEY2_NONCE_LEN: usize = 32;
const UKEY2_NEXT_PROTOCOL: &str = "AES_256_CBC-HMAC_SHA256";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ukey2Error {
    Alert {
        alert_type: i32,
        alert_wire: Vec<u8>,
        reason: String,
    },
    Fatal(String),
}

impl std::fmt::Display for Ukey2Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Alert { reason, .. } | Self::Fatal(reason) => write!(f, "{reason}"),
        }
    }
}

fn make_alert(alert_type: i32, reason: impl Into<String>) -> Ukey2Error {
    let reason = reason.into();
    let alert_wire = Ukey2Message {
        message_type: UKEY2_TYPE_ALERT,
        message_data: Ukey2Alert {
            alert_type,
            error_message: Some(reason.clone()),
        }
        .encode(),
    }
    .encode();
    Ukey2Error::Alert {
        alert_type,
        alert_wire,
        reason,
    }
}

/// Signed big-endian two's-complement encoding matching Java `BigInteger.toByteArray()`.
pub fn encode_twos_complement(coord: &[u8; 32]) -> Vec<u8> {
    let mut start = 0usize;
    while start < 31 && coord[start] == 0 {
        start += 1;
    }
    let slice = &coord[start..];
    if slice[0] & 0x80 != 0 {
        let mut out = Vec::with_capacity(slice.len() + 1);
        out.push(0x00);
        out.extend_from_slice(slice);
        out
    } else {
        slice.to_vec()
    }
}

/// Decodes a signed big-endian two's-complement P-256 coordinate (`1..=33` bytes) into 32 bytes.
pub fn decode_twos_complement(raw: &[u8]) -> Result<[u8; 32], String> {
    if raw.is_empty() || raw.len() > 33 {
        return Err(format!("Ungültige P-256-Koordinatenlänge ({})", raw.len()));
    }
    let src = if raw.len() == 33 {
        if raw[0] != 0x00 {
            return Err("33-Byte-Koordinate ohne führendes Vorzeichen-Nullbyte".into());
        }
        &raw[1..]
    } else {
        raw
    };
    let mut out = [0u8; 32];
    out[32 - src.len()..].copy_from_slice(src);
    Ok(out)
}

fn encode_generic_public_key(uncompressed: &[u8]) -> Result<Vec<u8>, String> {
    if uncompressed.len() != 65 || uncompressed[0] != 0x04 {
        return Err("Erwartet unkomprimierten 65-Byte-P-256-Schlüssel".into());
    }
    let mut x = [0u8; 32];
    let mut y = [0u8; 32];
    x.copy_from_slice(&uncompressed[1..33]);
    y.copy_from_slice(&uncompressed[33..65]);
    Ok(GenericPublicKey {
        key_type: PUBLIC_KEY_TYPE_EC_P256,
        ec_p256: Some(EcP256PublicKey {
            x: encode_twos_complement(&x),
            y: encode_twos_complement(&y),
        }),
    }
    .encode())
}

fn decode_generic_public_key(bytes: &[u8]) -> Result<[u8; 65], String> {
    let key = GenericPublicKey::decode(bytes)
        .map_err(|e| format!("GenericPublicKey ungültig: {e}"))?;
    if key.key_type != PUBLIC_KEY_TYPE_EC_P256 {
        return Err("Nur EC_P256-Schlüssel werden unterstützt".into());
    }
    let ec = key
        .ec_p256
        .ok_or_else(|| "EcP256PublicKey fehlt in GenericPublicKey".to_string())?;
    let x = decode_twos_complement(&ec.x)?;
    let y = decode_twos_complement(&ec.y)?;
    let mut uncompressed = [0u8; 65];
    uncompressed[0] = 0x04;
    uncompressed[1..33].copy_from_slice(&x);
    uncompressed[33..65].copy_from_slice(&y);
    Ok(uncompressed)
}

fn derive_outcome(
    private_key: EphemeralPrivateKey,
    peer_uncompressed: &[u8; 65],
    raw_msg1: &[u8],
    raw_msg2: &[u8],
    is_initiator: bool,
) -> Result<Ukey2Outcome, Ukey2Error> {
    let peer_pub = UnparsedPublicKey::new(&ECDH_P256, peer_uncompressed);
    let derived_secret: Zeroizing<[u8; 32]> =
        agree_ephemeral(private_key, &peer_pub, |shared_x| {
            let mut digest = Zeroizing::new([0u8; 32]);
            digest.copy_from_slice(&Sha256::digest(shared_x));
            digest
        })
        .map_err(|_| make_alert(ALERT_BAD_PUBLIC_KEY, "Ungültiger P-256-Schlüsselpunkt"))?;

    let mut info = Vec::with_capacity(raw_msg1.len() + raw_msg2.len());
    info.extend_from_slice(raw_msg1);
    info.extend_from_slice(raw_msg2);

    let auth = hkdf_sha256_32(derived_secret.as_ref(), b"UKEY2 v1 auth", &info)
        .map_err(Ukey2Error::Fatal)?;
    let pin_code = to_four_digit_string(auth.as_ref());
    let next_secret = hkdf_sha256_32(derived_secret.as_ref(), b"UKEY2 v1 next", &info)
        .map_err(Ukey2Error::Fatal)?;
    let context = D2DConnectionContextV1::from_next_secret(&next_secret, is_initiator)
        .map_err(Ukey2Error::Fatal)?;

    Ok(Ukey2Outcome {
        auth_string: *auth,
        pin_code,
        context,
    })
}

pub struct Ukey2Outcome {
    pub auth_string: [u8; 32],
    pub pin_code: String,
    pub context: D2DConnectionContextV1,
}

pub struct Ukey2Initiator {
    private_key: EphemeralPrivateKey,
    raw_msg1: Vec<u8>,
    raw_msg3: Vec<u8>,
}

impl Ukey2Initiator {
    pub fn start() -> Result<(Self, Vec<u8>), String> {
        let rng = SystemRandom::new();
        let private_key = EphemeralPrivateKey::generate(&ECDH_P256, &rng)
            .map_err(|_| "P-256-Schlüsselerzeugung fehlgeschlagen".to_string())?;
        let pub_bytes = private_key
            .compute_public_key()
            .map_err(|_| "P-256-Public-Key fehlgeschlagen".to_string())?;
        let generic_pub = encode_generic_public_key(pub_bytes.as_ref())?;

        let raw_msg3 = Ukey2Message {
            message_type: UKEY2_TYPE_CLIENT_FINISH,
            message_data: Ukey2ClientFinished {
                public_key: generic_pub,
            }
            .encode(),
        }
        .encode();
        let commitment = Sha512::digest(&raw_msg3).to_vec();

        let mut random = [0u8; UKEY2_NONCE_LEN];
        getrandom::getrandom(&mut random)
            .map_err(|e| format!("Zufallsquelle (UKEY2-Nonce) fehlgeschlagen: {e}"))?;
        let client_init = Ukey2ClientInit {
            version: UKEY2_VERSION,
            random: random.to_vec(),
            cipher_commitments: vec![CipherCommitment {
                handshake_cipher: UKEY2_CIPHER_P256_SHA512,
                commitment,
            }],
            next_protocol: UKEY2_NEXT_PROTOCOL.into(),
        };
        let raw_msg1 = Ukey2Message {
            message_type: UKEY2_TYPE_CLIENT_INIT,
            message_data: client_init.encode(),
        }
        .encode();

        Ok((
            Self {
                private_key,
                raw_msg1: raw_msg1.clone(),
                raw_msg3,
            },
            raw_msg1,
        ))
    }

    pub fn handle_server_init(
        self,
        raw_msg2: &[u8],
    ) -> Result<(Vec<u8>, Ukey2Outcome), Ukey2Error> {
        let msg = Ukey2Message::decode(raw_msg2)
            .map_err(|e| make_alert(ALERT_BAD_MESSAGE, format!("ServerInit-Rahmen: {e}")))?;
        if msg.message_type == UKEY2_TYPE_ALERT {
            let alert = Ukey2Alert::decode(&msg.message_data).ok();
            let detail = alert
                .and_then(|a| a.error_message)
                .unwrap_or_else(|| "UKEY2-Alert vom Gegenüber".into());
            return Err(Ukey2Error::Fatal(format!("UKEY2-Alert: {detail}")));
        }
        if msg.message_type != UKEY2_TYPE_SERVER_INIT {
            return Err(make_alert(
                ALERT_INCORRECT_MESSAGE,
                "Erwartet Ukey2ServerInit",
            ));
        }
        let server_init = Ukey2ServerInit::decode(&msg.message_data)
            .map_err(|e| make_alert(ALERT_BAD_MESSAGE_DATA, format!("ServerInit-Daten: {e}")))?;
        if server_init.version != UKEY2_VERSION {
            return Err(make_alert(ALERT_BAD_VERSION, "UKEY2-Version ungültig"));
        }
        if server_init.random.len() != UKEY2_NONCE_LEN {
            return Err(make_alert(ALERT_BAD_RANDOM, "ServerInit-Nonce ungültig"));
        }
        if server_init.handshake_cipher != UKEY2_CIPHER_P256_SHA512 {
            return Err(make_alert(
                ALERT_BAD_HANDSHAKE_CIPHER,
                "Nicht unterstützte Handshake-Cipher",
            ));
        }
        let peer_uncompressed = decode_generic_public_key(&server_init.public_key)
            .map_err(|e| make_alert(ALERT_BAD_PUBLIC_KEY, e))?;
        let outcome = derive_outcome(
            self.private_key,
            &peer_uncompressed,
            &self.raw_msg1,
            raw_msg2,
            true,
        )?;
        Ok((self.raw_msg3, outcome))
    }
}

pub struct Ukey2Responder {
    private_key: EphemeralPrivateKey,
    raw_msg1: Vec<u8>,
    raw_msg2: Vec<u8>,
    expected_commitment: [u8; 64],
}

impl Ukey2Responder {
    pub fn handle_client_init(raw_msg1: &[u8]) -> Result<(Self, Vec<u8>), Ukey2Error> {
        let msg = Ukey2Message::decode(raw_msg1)
            .map_err(|e| make_alert(ALERT_BAD_MESSAGE, format!("ClientInit-Rahmen: {e}")))?;
        if msg.message_type == UKEY2_TYPE_ALERT {
            return Err(Ukey2Error::Fatal("UKEY2-Alert statt ClientInit".into()));
        }
        if msg.message_type != UKEY2_TYPE_CLIENT_INIT {
            return Err(make_alert(
                ALERT_BAD_MESSAGE_TYPE,
                "Erwartet Ukey2ClientInit",
            ));
        }
        let client_init = Ukey2ClientInit::decode(&msg.message_data)
            .map_err(|e| make_alert(ALERT_BAD_MESSAGE_DATA, format!("ClientInit-Daten: {e}")))?;
        if client_init.version != UKEY2_VERSION {
            return Err(make_alert(ALERT_BAD_VERSION, "UKEY2-Version ungültig"));
        }
        if client_init.random.len() != UKEY2_NONCE_LEN {
            return Err(make_alert(ALERT_BAD_RANDOM, "ClientInit-Nonce ungültig"));
        }
        if client_init.next_protocol != UKEY2_NEXT_PROTOCOL {
            return Err(make_alert(
                ALERT_BAD_NEXT_PROTOCOL,
                "Nicht unterstütztes next_protocol",
            ));
        }
        let commitment_slice = client_init
            .cipher_commitments
            .iter()
            .find(|c| c.handshake_cipher == UKEY2_CIPHER_P256_SHA512)
            .map(|c| c.commitment.as_slice())
            .ok_or_else(|| {
                make_alert(ALERT_BAD_HANDSHAKE_CIPHER, "Kein P256_SHA512-Commitment")
            })?;
        let expected_commitment: [u8; 64] = commitment_slice.try_into().map_err(|_| {
            make_alert(ALERT_BAD_HANDSHAKE_CIPHER, "SHA-512-Commitment muss 64 Bytes lang sein")
        })?;

        let rng = SystemRandom::new();
        let private_key = EphemeralPrivateKey::generate(&ECDH_P256, &rng)
            .map_err(|_| Ukey2Error::Fatal("P-256-Schlüsselerzeugung fehlgeschlagen".into()))?;
        let pub_bytes = private_key
            .compute_public_key()
            .map_err(|_| Ukey2Error::Fatal("P-256-Public-Key fehlgeschlagen".into()))?;
        let generic_pub = encode_generic_public_key(pub_bytes.as_ref())
            .map_err(Ukey2Error::Fatal)?;

        let mut random = [0u8; UKEY2_NONCE_LEN];
        getrandom::getrandom(&mut random)
            .map_err(|e| Ukey2Error::Fatal(format!("Zufallsquelle fehlgeschlagen: {e}")))?;
        let raw_msg2 = Ukey2Message {
            message_type: UKEY2_TYPE_SERVER_INIT,
            message_data: Ukey2ServerInit {
                version: UKEY2_VERSION,
                random: random.to_vec(),
                handshake_cipher: UKEY2_CIPHER_P256_SHA512,
                public_key: generic_pub,
            }
            .encode(),
        }
        .encode();

        Ok((
            Self {
                private_key,
                raw_msg1: raw_msg1.to_vec(),
                raw_msg2: raw_msg2.clone(),
                expected_commitment,
            },
            raw_msg2,
        ))
    }

    pub fn handle_client_finish(self, raw_msg3: &[u8]) -> Result<Ukey2Outcome, Ukey2Error> {
        let actual_commitment = Sha512::digest(raw_msg3);
        ring::constant_time::verify_slices_are_equal(&self.expected_commitment, &actual_commitment)
            .map_err(|_| {
                make_alert(
                    ALERT_BAD_MESSAGE,
                    "ClientFinished-Commitment stimmt nicht überein",
                )
            })?;

        let msg = Ukey2Message::decode(raw_msg3)
            .map_err(|e| make_alert(ALERT_BAD_MESSAGE, format!("ClientFinish-Rahmen: {e}")))?;
        if msg.message_type != UKEY2_TYPE_CLIENT_FINISH {
            return Err(make_alert(
                ALERT_INCORRECT_MESSAGE,
                "Erwartet Ukey2ClientFinished",
            ));
        }
        let finished = Ukey2ClientFinished::decode(&msg.message_data)
            .map_err(|e| make_alert(ALERT_BAD_MESSAGE_DATA, format!("ClientFinish-Daten: {e}")))?;
        let peer_uncompressed = decode_generic_public_key(&finished.public_key)
            .map_err(|e| make_alert(ALERT_BAD_PUBLIC_KEY, e))?;
        derive_outcome(
            self.private_key,
            &peer_uncompressed,
            &self.raw_msg1,
            &self.raw_msg2,
            false,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quickshare::core::proto_ukey::UKEY2_CIPHER_CURVE25519_SHA512;

    #[test]
    fn quickshare_ukey2_handshake_coordinates_multi_commitment_and_tamper() {
        // Two's-complement P-256 coordinate edge cases: 31, 32, and 33 bytes
        let mut high_bit = [0u8; 32];
        high_bit[0] = 0x80;
        let enc_33 = encode_twos_complement(&high_bit);
        assert_eq!(enc_33.len(), 33);
        assert_eq!(enc_33[0], 0x00);
        assert_eq!(decode_twos_complement(&enc_33).unwrap(), high_bit);

        let mut short = [0u8; 32];
        short[1] = 0x7F;
        let enc_31 = encode_twos_complement(&short);
        assert_eq!(enc_31.len(), 31);
        assert_eq!(decode_twos_complement(&enc_31).unwrap(), short);

        assert!(decode_twos_complement(&[]).is_err());
        assert!(decode_twos_complement(&[0x01; 33]).is_err());

        // Full initiator <-> responder handshake + bidirectional encrypted exchange
        let (initiator, msg1) = Ukey2Initiator::start().unwrap();
        let (responder, msg2) = Ukey2Responder::handle_client_init(&msg1).unwrap();
        let (msg3, mut init_out) = initiator.handle_server_init(&msg2).unwrap();
        let mut resp_out = responder.handle_client_finish(&msg3).unwrap();

        assert_eq!(init_out.auth_string, resp_out.auth_string);
        assert_eq!(init_out.pin_code, resp_out.pin_code);
        assert_eq!(init_out.pin_code.len(), 4);
        assert!(init_out.pin_code.bytes().all(|b| b.is_ascii_digit()));

        let c1 = init_out.context.encode_message_to_peer(b"hello-qs").unwrap();
        assert_eq!(resp_out.context.decode_message_from_peer(&c1).unwrap(), b"hello-qs");
        let c2 = resp_out.context.encode_message_to_peer(b"reply-qs").unwrap();
        assert_eq!(init_out.context.decode_message_from_peer(&c2).unwrap(), b"reply-qs");

        // Multi-commitment ClientInit selects P256_SHA512
        let mut ci = Ukey2ClientInit::decode(&Ukey2Message::decode(&msg1).unwrap().message_data).unwrap();
        ci.cipher_commitments.insert(
            0,
            CipherCommitment {
                handshake_cipher: UKEY2_CIPHER_CURVE25519_SHA512,
                commitment: vec![0x99; 64],
            },
        );
        let multi_msg1 = Ukey2Message {
            message_type: UKEY2_TYPE_CLIENT_INIT,
            message_data: ci.encode(),
        }
        .encode();
        let (resp_multi, _) = Ukey2Responder::handle_client_init(&multi_msg1).unwrap();
        // Tampered msg3 fails commitment check with ALERT_BAD_MESSAGE
        let mut bad_msg3 = msg3.clone();
        bad_msg3[bad_msg3.len() - 1] ^= 0xFF;
        let err = resp_multi.handle_client_finish(&bad_msg3).err().unwrap();
        assert!(matches!(err, Ukey2Error::Alert { alert_type: ALERT_BAD_MESSAGE, .. }));

        // Off-curve P-256 point rejected with ALERT_BAD_PUBLIC_KEY
        let off_curve = GenericPublicKey {
            key_type: PUBLIC_KEY_TYPE_EC_P256,
            ec_p256: Some(EcP256PublicKey {
                x: vec![0x01; 32],
                y: vec![0x02; 32],
            }),
        }
        .encode();
        let bad_msg3_off = Ukey2Message {
            message_type: UKEY2_TYPE_CLIENT_FINISH,
            message_data: Ukey2ClientFinished {
                public_key: off_curve,
            }
            .encode(),
        }
        .encode();
        let ci_off = Ukey2ClientInit {
            version: 1,
            random: vec![0x77; 32],
            cipher_commitments: vec![CipherCommitment {
                handshake_cipher: UKEY2_CIPHER_P256_SHA512,
                commitment: Sha512::digest(&bad_msg3_off).to_vec(),
            }],
            next_protocol: UKEY2_NEXT_PROTOCOL.into(),
        };
        let msg1_off = Ukey2Message {
            message_type: UKEY2_TYPE_CLIENT_INIT,
            message_data: ci_off.encode(),
        }
        .encode();
        let (resp_off, _) = Ukey2Responder::handle_client_init(&msg1_off).unwrap();
        let err_off = resp_off.handle_client_finish(&bad_msg3_off).err().unwrap();
        assert!(matches!(err_off, Ukey2Error::Alert { alert_type: ALERT_BAD_PUBLIC_KEY, .. }));
    }
}
