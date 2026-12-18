//! `D2DConnectionContextV1` encryption/MAC (AES-256-CBC + PKCS#7, Encrypt-then-MAC
//! HMAC-SHA256) and Nearby Connections 4-digit UKEY2 PIN derivation.

use aes_09::cipher::{array::Array, BlockCipherDecrypt, BlockCipherEncrypt, KeyInit};
use aes_09::Aes256;
use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use super::proto_secure_message::{
    DeviceToDeviceMessage, GcmMetadata, HeaderAndBody, SecureMessage, SecureMessageHeader,
    ENC_SCHEME_AES_256_CBC, GCM_TYPE_DEVICE_TO_DEVICE_MESSAGE, SIG_SCHEME_HMAC_SHA256,
};

type HmacSha256 = Hmac<Sha256>;

const AES_BLOCK_LEN: usize = 16;
const HASH_BASE_PRIME: i32 = 9973;
const HASH_BASE_MULTIPLIER: i32 = 31;

/// Google `nearby::byte_utils::ToFourDigitString` over the 32-byte UKEY2 auth string.
pub fn to_four_digit_string(auth_string: &[u8]) -> String {
    let mut hash: i32 = 0;
    let mut mult: i32 = 1;
    for &b in auth_string {
        let signed = (b as i8) as i32;
        hash = (hash + signed * mult) % HASH_BASE_PRIME;
        mult = (mult * HASH_BASE_MULTIPLIER) % HASH_BASE_PRIME;
    }
    format!("{:04}", hash.unsigned_abs())
}

pub fn hkdf_sha256_32(ikm: &[u8], salt: &[u8], info: &[u8]) -> Result<Zeroizing<[u8; 32]>, String> {
    let hk = Hkdf::<Sha256>::new(Some(salt), ikm);
    let mut okm = Zeroizing::new([0u8; 32]);
    hk.expand(info, okm.as_mut())
        .map_err(|_| "HKDF-SHA256-Expansion fehlgeschlagen".to_string())?;
    Ok(okm)
}

pub fn hmac_sha256(key: &[u8; 32], data: &[u8]) -> [u8; 32] {
    // HMAC-SHA256 accepts any key length; 32-byte keys never fail.
    let mut mac = <HmacSha256 as Mac>::new_from_slice(key)
        .expect("HMAC-SHA256 accepts 32-byte keys");
    mac.update(data);
    let result = mac.finalize().into_bytes();
    let mut out = [0u8; 32];
    out.copy_from_slice(&result);
    out
}

/// Constant-time byte-slice equality without deprecated `ring::constant_time`.
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= std::hint::black_box(x ^ y);
    }
    diff == 0
}

pub fn aes256_cbc_pkcs7_encrypt(
    key: &[u8; 32],
    iv: &[u8; 16],
    plaintext: &[u8],
) -> Result<Vec<u8>, String> {
    let cipher = Aes256::new_from_slice(key)
        .map_err(|_| "AES-256-Schlüssellänge ungültig".to_string())?;
    let pad_len = AES_BLOCK_LEN - (plaintext.len() % AES_BLOCK_LEN);
    let total_len = plaintext
        .len()
        .checked_add(pad_len)
        .ok_or_else(|| "Plaintext-Längenüberlauf".to_string())?;
    let mut out = Vec::with_capacity(total_len);
    out.extend_from_slice(plaintext);
    out.resize(total_len, pad_len as u8);

    let mut prev = *iv;
    for chunk in out.chunks_exact_mut(AES_BLOCK_LEN) {
        let mut block_bytes = [0u8; AES_BLOCK_LEN];
        for i in 0..AES_BLOCK_LEN {
            block_bytes[i] = chunk[i] ^ prev[i];
        }
        let mut block = Array::from(block_bytes);
        cipher.encrypt_block(&mut block);
        chunk.copy_from_slice(block.as_slice());
        prev.copy_from_slice(block.as_slice());
    }
    Ok(out)
}

pub fn aes256_cbc_pkcs7_decrypt(
    key: &[u8; 32],
    iv: &[u8; 16],
    ciphertext: &[u8],
) -> Result<Vec<u8>, String> {
    if ciphertext.is_empty() || ciphertext.len() % AES_BLOCK_LEN != 0 {
        return Err("Ungültige AES-CBC-Chiffretextlänge".into());
    }
    let cipher = Aes256::new_from_slice(key)
        .map_err(|_| "AES-256-Schlüssellänge ungültig".to_string())?;
    let mut out = vec![0u8; ciphertext.len()];
    let mut prev = *iv;
    for (ct_chunk, pt_chunk) in ciphertext
        .chunks_exact(AES_BLOCK_LEN)
        .zip(out.chunks_exact_mut(AES_BLOCK_LEN))
    {
        let mut ct_arr = [0u8; AES_BLOCK_LEN];
        ct_arr.copy_from_slice(ct_chunk);
        let mut block = Array::from(ct_arr);
        cipher.decrypt_block(&mut block);
        let dec = block.as_slice();
        for i in 0..AES_BLOCK_LEN {
            pt_chunk[i] = dec[i] ^ prev[i];
        }
        prev = ct_arr;
    }

    // Constant-time PKCS#7 padding check over the final 16-byte block.
    let last_block = &out[out.len() - AES_BLOCK_LEN..];
    let pad = last_block[AES_BLOCK_LEN - 1];
    let mut bad = u8::from(pad == 0 || (pad as usize) > AES_BLOCK_LEN);
    let pad_start = AES_BLOCK_LEN.saturating_sub(pad as usize);
    for (idx, &byte) in last_block.iter().enumerate() {
        if idx >= pad_start {
            bad |= byte ^ pad;
        }
    }
    if bad != 0 {
        return Err("Ungültiges PKCS#7-Padding in SecureMessage".into());
    }
    out.truncate(out.len() - (pad as usize));
    Ok(out)
}

pub struct D2DConnectionContextV1 {
    encode_enc: Zeroizing<[u8; 32]>,
    encode_mac: Zeroizing<[u8; 32]>,
    decode_enc: Zeroizing<[u8; 32]>,
    decode_mac: Zeroizing<[u8; 32]>,
    encode_seq: i32,
    decode_seq: i32,
}

impl D2DConnectionContextV1 {
    /// Derives the four symmetric direction keys from UKEY2 `next_secret`.
    /// Initiator encodes with `(client_enc, client_mac)` and decodes with `(server_enc, server_mac)`.
    pub fn from_next_secret(next_secret: &[u8; 32], is_initiator: bool) -> Result<Self, String> {
        let d2d_salt = Sha256::digest(b"D2D");
        let d2d_client = hkdf_sha256_32(next_secret, &d2d_salt, b"client")?;
        let d2d_server = hkdf_sha256_32(next_secret, &d2d_salt, b"server")?;

        let smsg_salt = Sha256::digest(b"SecureMessage");
        let client_enc = hkdf_sha256_32(d2d_client.as_ref(), &smsg_salt, b"ENC:2")?;
        let client_mac = hkdf_sha256_32(d2d_client.as_ref(), &smsg_salt, b"SIG:1")?;
        let server_enc = hkdf_sha256_32(d2d_server.as_ref(), &smsg_salt, b"ENC:2")?;
        let server_mac = hkdf_sha256_32(d2d_server.as_ref(), &smsg_salt, b"SIG:1")?;

        if is_initiator {
            Ok(Self {
                encode_enc: client_enc,
                encode_mac: client_mac,
                decode_enc: server_enc,
                decode_mac: server_mac,
                encode_seq: 0,
                decode_seq: 0,
            })
        } else {
            Ok(Self {
                encode_enc: server_enc,
                encode_mac: server_mac,
                decode_enc: client_enc,
                decode_mac: client_mac,
                encode_seq: 0,
                decode_seq: 0,
            })
        }
    }

    pub fn encode_message_to_peer(&mut self, plaintext: &[u8]) -> Result<Vec<u8>, String> {
        let next_seq = self
            .encode_seq
            .checked_add(1)
            .ok_or_else(|| "D2D-Sendesequenznummer-Überlauf".to_string())?;
        let d2d = DeviceToDeviceMessage {
            message: plaintext.to_vec(),
            sequence_number: next_seq,
        }
        .encode();
        let mut iv = [0u8; AES_BLOCK_LEN];
        getrandom::getrandom(&mut iv)
            .map_err(|e| format!("Zufallsquelle (IV) fehlgeschlagen: {e}"))?;
        let body = aes256_cbc_pkcs7_encrypt(&self.encode_enc, &iv, &d2d)?;
        let meta = GcmMetadata {
            msg_type: GCM_TYPE_DEVICE_TO_DEVICE_MESSAGE,
            version: 1,
        }
        .encode();
        let hab = HeaderAndBody {
            header: SecureMessageHeader {
                signature_scheme: SIG_SCHEME_HMAC_SHA256,
                encryption_scheme: ENC_SCHEME_AES_256_CBC,
                iv: iv.to_vec(),
                public_metadata: Some(meta),
                associated_data_length: 0,
            },
            body,
        }
        .encode();
        let sig = hmac_sha256(&self.encode_mac, &hab);
        self.encode_seq = next_seq;
        Ok(SecureMessage {
            header_and_body: hab,
            signature: sig.to_vec(),
        }
        .encode())
    }

    pub fn decode_message_from_peer(&mut self, wire_bytes: &[u8]) -> Result<Vec<u8>, String> {
        let sm = SecureMessage::decode(wire_bytes)
            .map_err(|e| format!("SecureMessage ungültig: {e}"))?;
        // Encrypt-then-MAC: constant-time HMAC check strictly BEFORE any decryption.
        let mut mac = <HmacSha256 as Mac>::new_from_slice(&*self.decode_mac)
            .expect("HMAC-SHA256 accepts 32-byte keys");
        mac.update(&sm.header_and_body);
        mac.verify_slice(&sm.signature)
            .map_err(|_| "SecureMessage-HMAC-Prüfung fehlgeschlagen".to_string())?;

        let hab = HeaderAndBody::decode(&sm.header_and_body)
            .map_err(|e| format!("HeaderAndBody ungültig: {e}"))?;
        if hab.header.signature_scheme != SIG_SCHEME_HMAC_SHA256 {
            return Err("Unerwartetes SecureMessage-Signaturschema".into());
        }
        if hab.header.encryption_scheme != ENC_SCHEME_AES_256_CBC {
            return Err("Unerwartetes SecureMessage-Verschlüsselungsschema".into());
        }
        if hab.header.associated_data_length != 0 {
            return Err("Nicht-leere associated_data_length wird abgelehnt".into());
        }
        let iv: [u8; AES_BLOCK_LEN] = hab
            .header
            .iv
            .as_slice()
            .try_into()
            .map_err(|_| "SecureMessage-IV muss genau 16 Bytes lang sein".to_string())?;
        let meta_bytes = hab
            .header
            .public_metadata
            .as_deref()
            .ok_or_else(|| "SecureMessage ohne GcmMetadata".to_string())?;
        let meta = GcmMetadata::decode(meta_bytes)
            .map_err(|e| format!("GcmMetadata ungültig: {e}"))?;
        if meta.msg_type != GCM_TYPE_DEVICE_TO_DEVICE_MESSAGE {
            return Err("Unerwarteter GcmMetadata-Nachrichtentyp".into());
        }
        if meta.version < 0 || meta.version > 1 {
            return Err("Nicht unterstützte GcmMetadata-Version".into());
        }

        let decrypted = aes256_cbc_pkcs7_decrypt(&self.decode_enc, &iv, &hab.body)?;
        let d2d = DeviceToDeviceMessage::decode(&decrypted)
            .map_err(|e| format!("DeviceToDeviceMessage ungültig: {e}"))?;
        let expected_seq = self
            .decode_seq
            .checked_add(1)
            .ok_or_else(|| "D2D-Empfangssequenznummer-Überlauf".to_string())?;
        if d2d.sequence_number != expected_seq {
            return Err(format!(
                "Ungültige D2D-Sequenznummer {} (erwartet {expected_seq})",
                d2d.sequence_number
            ));
        }
        self.decode_seq = expected_seq;
        Ok(d2d.message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quickshare_d2d_pin_nist_aes256_cbc_and_securemessage_guards() {
        // Google byte_utils::ToFourDigitString vectors (signed i8 arithmetic + leading zeros)
        assert_eq!(to_four_digit_string(&[0u8; 32]), "0000");
        assert_eq!(to_four_digit_string(&[7u8]), "0007");
        // byte 0xFF as i8 = -1 -> abs(-1) = 1 -> "0001"
        assert_eq!(to_four_digit_string(&[0xFFu8]), "0001");
        // [0x80, 0x01]: (-128 * 1 + 1 * 31) = -97 -> "0097"
        assert_eq!(to_four_digit_string(&[0x80u8, 0x01u8]), "0097");

        // NIST SP 800-38A F.2.5 CBC-AES256.Encrypt first 16-byte block check
        let key: [u8; 32] = [
            0x60, 0x3d, 0xeb, 0x10, 0x15, 0xca, 0x71, 0xbe, 0x2b, 0x73, 0xae, 0xf0, 0x85, 0x7d,
            0x77, 0x81, 0x1f, 0x35, 0x2c, 0x07, 0x3b, 0x61, 0x08, 0xd7, 0x2d, 0x98, 0x10, 0xa3,
            0x09, 0x14, 0xdf, 0xf4,
        ];
        let iv: [u8; 16] = [
            0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d,
            0x0e, 0x0f,
        ];
        let pt: [u8; 16] = [
            0x6b, 0xc1, 0xbe, 0xe2, 0x2e, 0x40, 0x9f, 0x96, 0xe9, 0x3d, 0x7e, 0x11, 0x73, 0x93,
            0x17, 0x2a,
        ];
        let expected_c0: [u8; 16] = [
            0xf5, 0x8c, 0x4c, 0x04, 0xd6, 0xe5, 0xf1, 0xba, 0x77, 0x9e, 0xab, 0xfb, 0x5f, 0x7b,
            0xfb, 0xd6,
        ];
        let ct = aes256_cbc_pkcs7_encrypt(&key, &iv, &pt).unwrap();
        assert_eq!(ct.len(), 32); // 16 bytes + 16 bytes PKCS#7 pad block
        assert_eq!(&ct[..16], &expected_c0);
        assert_eq!(aes256_cbc_pkcs7_decrypt(&key, &iv, &ct).unwrap(), pt);

        // Direction keys & tamper / replay / scheme / metadata rejections
        let secret = [0x42u8; 32];
        let mut init = D2DConnectionContextV1::from_next_secret(&secret, true).unwrap();
        let mut resp = D2DConnectionContextV1::from_next_secret(&secret, false).unwrap();

        let msg1 = init.encode_message_to_peer(b"ping-1").unwrap();
        // Direction separation: initiator cannot decrypt its own message
        assert!(init.decode_message_from_peer(&msg1).is_err());
        assert_eq!(resp.decode_message_from_peer(&msg1).unwrap(), b"ping-1");
        // Replay rejected (sequence number mismatch)
        assert!(resp.decode_message_from_peer(&msg1).is_err());

        // Tampered ciphertext rejected via HMAC before decryption
        let msg2 = resp.encode_message_to_peer(b"pong-1").unwrap();
        let mut bad = msg2.clone();
        bad[4] ^= 0x01;
        assert!(init.decode_message_from_peer(&bad).is_err());
        assert_eq!(init.decode_message_from_peer(&msg2).unwrap(), b"pong-1");

        // Signed message with non-zero associated_data_length rejected
        let forged_hab = HeaderAndBody {
            header: SecureMessageHeader {
                signature_scheme: SIG_SCHEME_HMAC_SHA256,
                encryption_scheme: ENC_SCHEME_AES_256_CBC,
                iv: vec![0x11; 16],
                public_metadata: Some(
                    GcmMetadata {
                        msg_type: GCM_TYPE_DEVICE_TO_DEVICE_MESSAGE,
                        version: 1,
                    }
                    .encode(),
                ),
                associated_data_length: 4,
            },
            body: vec![0x22; 16],
        }
        .encode();
        let sig = hmac_sha256(&init.encode_mac, &forged_hab);
        let forged = SecureMessage {
            header_and_body: forged_hab,
            signature: sig.to_vec(),
        }
        .encode();
        assert!(resp.decode_message_from_peer(&forged).is_err());
    }
}
