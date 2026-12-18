//! mDNS `WifiLanServiceInfo`, Quick Share `EndpointInfo` (`n` TXT record),
//! and BLE Fast Initiation (`0xFE2C`) payload encoding/decoding.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;

use super::types::{truncate_utf8_bytes, QsBleMode, QsDeviceType, MDNS_SERVICE_TYPE, SERVICE_ID_HASH};

pub const MAX_ENDPOINT_INFO_LEN: usize = 131;
const MIN_ENDPOINT_INFO_LEN: usize = 1 + 2 + 14;
const MAX_DEVICE_NAME_BYTES: usize = MAX_ENDPOINT_INFO_LEN - MIN_ENDPOINT_INFO_LEN - 1;
const MAX_SUPPORTED_ADV_VERSION: u8 = 1;

const WIFI_LAN_VERSION_V1: u8 = 1;
const WIFI_LAN_PCP_P2P_POINT_TO_POINT: u8 = 3;
const ENDPOINT_ID_LEN: usize = 4;
const MIN_SERVICE_NAME_BYTES: usize = 1 + ENDPOINT_ID_LEN + 3;

const TLV_QR_CODE: u8 = 1;
const TLV_VENDOR_ID: u8 = 2;

/// BLE Fast Initiation 128-bit GATT/Advertising Service UUID (`0xFE2C`).
pub const BLE_FAST_INIT_UUID: &str = "0000fe2c-0000-1000-8000-00805f9b34fb";
/// BLE AD DataType for 16-bit Service Data (`0x16`).
pub const BLE_AD_TYPE_SERVICE_DATA_16: u8 = 0x16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WifiLanServiceName {
    pub version: u8,
    pub pcp: u8,
    pub endpoint_id: String,
    pub service_id_hash: [u8; 3],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EndpointInfo {
    pub version: u8,
    pub visible: bool,
    pub device_type: QsDeviceType,
    pub salt: [u8; 2],
    pub encrypted_metadata_key: [u8; 14],
    pub device_name: Option<String>,
    pub vendor_id: Option<u8>,
    pub qr_data: Option<Vec<u8>>,
}

/// Generates a random 4-character ASCII alphanumeric Nearby endpoint ID.
pub fn generate_endpoint_id() -> Result<String, String> {
    const ALPHABET: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
    let mut raw = [0u8; 4];
    getrandom::getrandom(&mut raw).map_err(|e| format!("Zufallsquelle fehlgeschlagen: {e}"))?;
    let mut id = String::with_capacity(ENDPOINT_ID_LEN);
    for b in raw {
        id.push(ALPHABET[(b as usize) % ALPHABET.len()] as char);
    }
    Ok(id)
}

/// Encodes `[0x23, endpoint_id(4), 0xFC, 0x9F, 0x5E, 0x00, 0x00]` as Base64url without padding.
pub fn encode_mdns_instance_name(endpoint_id: &str) -> Result<String, String> {
    let id_bytes = endpoint_id.as_bytes();
    if id_bytes.len() != ENDPOINT_ID_LEN || !id_bytes.iter().all(|b| b.is_ascii_alphanumeric()) {
        return Err("endpoint_id muss aus genau 4 ASCII-Zeichen [0-9A-Za-z] bestehen".into());
    }
    let mut raw = [0u8; 10];
    raw[0] = (WIFI_LAN_VERSION_V1 << 5) | WIFI_LAN_PCP_P2P_POINT_TO_POINT;
    raw[1..5].copy_from_slice(id_bytes);
    raw[5..8].copy_from_slice(&SERVICE_ID_HASH);
    raw[8] = 0x00;
    raw[9] = 0x00;
    Ok(URL_SAFE_NO_PAD.encode(raw))
}

fn decode_base64url_lenient(input: &str) -> Result<Vec<u8>, String> {
    let trimmed = input.trim_end_matches('=');
    URL_SAFE_NO_PAD
        .decode(trimmed.as_bytes())
        .map_err(|e| format!("Base64url ungültig: {e}"))
}

/// Decodes a case-sensitive Base64url mDNS instance name into `WifiLanServiceName`.
pub fn decode_mdns_instance_name(instance: &str) -> Result<WifiLanServiceName, String> {
    let bytes = decode_base64url_lenient(instance)?;
    if bytes.len() < MIN_SERVICE_NAME_BYTES {
        return Err(format!("WifiLanServiceInfo zu kurz ({} Bytes)", bytes.len()));
    }
    let version = (bytes[0] >> 5) & 0x07;
    if version != WIFI_LAN_VERSION_V1 {
        return Err(format!("Nicht unterstützte WifiLan-Version {version}"));
    }
    let pcp = bytes[0] & 0x1F;
    if !matches!(pcp, 1..=3) {
        return Err(format!("Nicht unterstützter WifiLan-PCP {pcp}"));
    }
    let id_bytes = &bytes[1..5];
    if !id_bytes.iter().all(|b| b.is_ascii_graphic()) {
        return Err("Ungültige endpoint_id in WifiLanServiceInfo".into());
    }
    let service_id_hash = [bytes[5], bytes[6], bytes[7]];
    if service_id_hash != SERVICE_ID_HASH {
        return Err("service_id_hash entspricht nicht NearbySharing".into());
    }
    let endpoint_id = String::from_utf8_lossy(id_bytes).into_owned();
    Ok(WifiLanServiceName {
        version,
        pcp,
        endpoint_id,
        service_id_hash,
    })
}

/// Splits an mDNS fullname at its first `.`: compares the service suffix
/// case-insensitively and decodes the case-sensitive Base64url instance label.
pub fn parse_mdns_fullname(fullname: &str) -> Result<WifiLanServiceName, String> {
    let (instance, suffix) = fullname
        .split_once('.')
        .ok_or_else(|| "mDNS-Fullname ohne Dienstsuffix".to_string())?;
    let expected = MDNS_SERVICE_TYPE.trim_end_matches('.');
    let observed = suffix.trim_end_matches('.');
    if !observed.eq_ignore_ascii_case(expected) {
        return Err(format!("Fremder mDNS-Diensttyp `{suffix}`"));
    }
    decode_mdns_instance_name(instance)
}

impl EndpointInfo {
    pub fn new_visible(device_name: &str, device_type: QsDeviceType) -> Result<Self, String> {
        let mut salt = [0u8; 2];
        let mut encrypted_metadata_key = [0u8; 14];
        getrandom::getrandom(&mut salt)
            .map_err(|e| format!("Zufallsquelle (Salt) fehlgeschlagen: {e}"))?;
        getrandom::getrandom(&mut encrypted_metadata_key)
            .map_err(|e| format!("Zufallsquelle (Metadata-Key) fehlgeschlagen: {e}"))?;
        let trimmed = device_name.trim();
        let fallback = if trimmed.is_empty() {
            "Smart Explorer"
        } else {
            trimmed
        };
        let (safe_name, _) = truncate_utf8_bytes(fallback, MAX_DEVICE_NAME_BYTES);
        let safe_name = if safe_name.is_empty() {
            "Smart Explorer"
        } else {
            safe_name
        };
        Ok(Self {
            version: 0,
            visible: true,
            device_type,
            salt,
            encrypted_metadata_key,
            device_name: Some(safe_name.to_string()),
            vendor_id: None,
            qr_data: None,
        })
    }

    pub fn encode_bytes(&self) -> Vec<u8> {
        let name_bytes = self
            .device_name
            .as_deref()
            .filter(|_| self.visible)
            .map(|n| truncate_utf8_bytes(n, MAX_DEVICE_NAME_BYTES).0.as_bytes());
        let has_name = name_bytes.is_some_and(|b| !b.is_empty());
        let visibility_bit: u8 = if has_name { 0 } else { 1 };
        let first = ((self.version & 0x07) << 5)
            | (visibility_bit << 4)
            | ((self.device_type.as_u8() & 0x07) << 1);

        let mut out = Vec::with_capacity(
            MIN_ENDPOINT_INFO_LEN + name_bytes.map_or(0, |b| 1 + b.len()),
        );
        out.push(first);
        out.extend_from_slice(&self.salt);
        out.extend_from_slice(&self.encrypted_metadata_key);
        if let Some(bytes) = name_bytes.filter(|b| !b.is_empty()) {
            out.push(bytes.len() as u8);
            out.extend_from_slice(bytes);
        }
        out
    }

    pub fn encode_txt_n(&self) -> String {
        URL_SAFE_NO_PAD.encode(self.encode_bytes())
    }

    pub fn decode_bytes(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < MIN_ENDPOINT_INFO_LEN || bytes.len() > MAX_ENDPOINT_INFO_LEN {
            return Err(format!("EndpointInfo-Länge ungültig ({} Bytes)", bytes.len()));
        }
        let first = bytes[0];
        let version = (first >> 5) & 0x07;
        if version > MAX_SUPPORTED_ADV_VERSION {
            return Err(format!("Nicht unterstützte EndpointInfo-Version {version}"));
        }
        let has_device_name = ((first >> 4) & 0x01) == 0;
        let device_type = QsDeviceType::from_u8((first >> 1) & 0x07);
        let salt = [bytes[1], bytes[2]];
        let mut encrypted_metadata_key = [0u8; 14];
        encrypted_metadata_key.copy_from_slice(&bytes[3..17]);

        let mut pos = 17usize;
        let device_name = if has_device_name {
            let name_len = *bytes
                .get(pos)
                .ok_or_else(|| "EndpointInfo ohne Namenslänge".to_string())?
                as usize;
            pos += 1;
            if name_len == 0 || pos + name_len > bytes.len() {
                return Err("EndpointInfo-Gerätename abgeschnitten oder leer".into());
            }
            let name = std::str::from_utf8(&bytes[pos..pos + name_len])
                .map_err(|_| "EndpointInfo-Gerätename ist kein gültiges UTF-8".to_string())?
                .to_string();
            pos += name_len;
            Some(name)
        } else {
            None
        };

        let mut vendor_id = None;
        let mut qr_data = None;
        while pos < bytes.len() {
            if bytes.len() - pos < 2 {
                break;
            }
            let tlv_type = bytes[pos];
            let tlv_len = bytes[pos + 1] as usize;
            pos += 2;
            if pos + tlv_len > bytes.len() {
                break;
            }
            let val = &bytes[pos..pos + tlv_len];
            match tlv_type {
                TLV_QR_CODE => qr_data = Some(val.to_vec()),
                TLV_VENDOR_ID if tlv_len == 1 => vendor_id = Some(val[0]),
                _ => {}
            }
            pos += tlv_len;
        }

        Ok(Self {
            version,
            visible: has_device_name,
            device_type,
            salt,
            encrypted_metadata_key,
            device_name,
            vendor_id,
            qr_data,
        })
    }

    pub fn decode_txt_n(txt: &str) -> Result<Self, String> {
        let raw = decode_base64url_lenient(txt)?;
        Self::decode_bytes(&raw)
    }
}

/// 5-byte BLE Fast Initiation Service Data payload for UUID `0xFE2C`.
pub fn ble_service_data(mode: QsBleMode) -> [u8; 5] {
    let fast_init_type: u8 = match mode {
        QsBleMode::Notify => 0,
        QsBleMode::Silent => 1,
    };
    let meta = (fast_init_type & 0x07) << 2;
    [0xFC, 0x12, 0x8E, meta, 0x42]
}

/// 7-byte WinRT AD section payload for `DataType = 0x16` (16-bit UUID LE + 5B service data).
pub fn ble_windows_ad_section(mode: QsBleMode) -> [u8; 7] {
    let sd = ble_service_data(mode);
    [0x2C, 0xFE, sd[0], sd[1], sd[2], sd[3], sd[4]]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quickshare_mdns_service_name_and_case_handling() {
        let id = "Ab19";
        let instance = encode_mdns_instance_name(id).unwrap();
        assert_eq!(instance.len(), 14);
        let full_lower = format!("{instance}._fc9f5ed42c8a._tcp.local.");
        let parsed = parse_mdns_fullname(&full_lower).unwrap();
        assert_eq!(parsed.version, 1);
        assert_eq!(parsed.pcp, 3);
        assert_eq!(parsed.endpoint_id, id);
        assert_eq!(parsed.service_id_hash, SERVICE_ID_HASH);

        // Wrong service hash rejected
        let mut wrong = URL_SAFE_NO_PAD.decode(instance.as_bytes()).unwrap();
        wrong[5] = 0x00;
        assert!(decode_mdns_instance_name(&URL_SAFE_NO_PAD.encode(wrong)).is_err());

        // Generated endpoint IDs are valid 4-char ASCII alphanumeric
        let gen = generate_endpoint_id().unwrap();
        assert_eq!(gen.len(), 4);
        assert!(gen.bytes().all(|b| b.is_ascii_alphanumeric()));
    }

    #[test]
    fn quickshare_endpoint_info_v0_v1_tlvs_truncation_and_ble_payload() {
        let long_name = "Ü".repeat(80); // 160 bytes UTF-8
        let info = EndpointInfo::new_visible(&long_name, QsDeviceType::Laptop).unwrap();
        let raw = info.encode_bytes();
        assert!(raw.len() <= MAX_ENDPOINT_INFO_LEN);
        assert_eq!(raw[0], 0b000_0_011_0);
        let decoded = EndpointInfo::decode_txt_n(&info.encode_txt_n()).unwrap();
        assert_eq!(decoded.device_type, QsDeviceType::Laptop);
        assert!(decoded.visible);
        assert!(decoded.device_name.as_deref().unwrap().len() <= MAX_DEVICE_NAME_BYTES);

        // v1 advertisement + hidden contacts mode + QR + Vendor + unknown TLV
        let mut v1 = vec![(1u8 << 5) | (1u8 << 4) | (1u8 << 1)]; // v1, hidden, Phone
        v1.extend_from_slice(&[0x12, 0x34]); // salt
        v1.extend_from_slice(&[0x56; 14]); // encrypted_metadata_key
        v1.extend_from_slice(&[1, 3, 0xAA, 0xBB, 0xCC]); // QR TLV
        v1.extend_from_slice(&[2, 1, 1]); // Vendor ID TLV
        v1.extend_from_slice(&[99, 2, 0x01, 0x02]); // Unknown future TLV
        let dec_v1 = EndpointInfo::decode_bytes(&v1).unwrap();
        assert_eq!(dec_v1.version, 1);
        assert!(!dec_v1.visible);
        assert_eq!(dec_v1.device_type, QsDeviceType::Phone);
        assert_eq!(dec_v1.device_name, None);
        assert_eq!(dec_v1.qr_data.as_deref(), Some(&[0xAA, 0xBB, 0xCC][..]));
        assert_eq!(dec_v1.vendor_id, Some(1));

        // Version 2 rejected
        let mut v2 = v1.clone();
        v2[0] = 2u8 << 5;
        assert!(EndpointInfo::decode_bytes(&v2).is_err());

        // BLE Fast Initiation payloads
        assert_eq!(ble_service_data(QsBleMode::Notify), [0xFC, 0x12, 0x8E, 0x00, 0x42]);
        assert_eq!(ble_service_data(QsBleMode::Silent), [0xFC, 0x12, 0x8E, 0x04, 0x42]);
        assert_eq!(
            ble_windows_ad_section(QsBleMode::Silent),
            [0x2C, 0xFE, 0xFC, 0x12, 0x8E, 0x04, 0x42]
        );
    }
}
