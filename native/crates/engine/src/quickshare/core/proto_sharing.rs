//! Clean-room Protobuf codecs for `wire_format.proto` (Quick Share application frames).

use super::proto_wire::{Decoder, Encoder, WireError};

pub const SHARING_VERSION_V1: i32 = 1;

pub const SHARING_FRAME_INTRODUCTION: i32 = 1;
pub const SHARING_FRAME_RESPONSE: i32 = 2;
pub const SHARING_FRAME_PAIRED_KEY_ENCRYPTION: i32 = 3;
pub const SHARING_FRAME_PAIRED_KEY_RESULT: i32 = 4;
pub const SHARING_FRAME_CERTIFICATE_INFO: i32 = 5;
pub const SHARING_FRAME_CANCEL: i32 = 6;

pub const RESP_UNKNOWN: i32 = 0;
pub const RESP_ACCEPT: i32 = 1;
pub const RESP_REJECT: i32 = 2;
pub const RESP_NOT_ENOUGH_SPACE: i32 = 3;
pub const RESP_UNSUPPORTED_ATTACHMENT_TYPE: i32 = 4;
pub const RESP_TIMED_OUT: i32 = 5;

pub const PAIRED_RESULT_UNKNOWN: i32 = 0;
pub const PAIRED_RESULT_SUCCESS: i32 = 1;
pub const PAIRED_RESULT_FAIL: i32 = 2;
pub const PAIRED_RESULT_UNABLE: i32 = 3;
pub const PAIRED_RESULT_SHOULD_PROVISION: i32 = 4;

pub const SHARING_OS_UNKNOWN: i32 = 0;
pub const SHARING_OS_ANDROID: i32 = 1;
pub const SHARING_OS_CHROME_OS: i32 = 2;
pub const SHARING_OS_IOS: i32 = 3;
pub const SHARING_OS_WINDOWS: i32 = 4;
pub const SHARING_OS_MACOS: i32 = 5;

pub const FILE_TYPE_UNKNOWN: i32 = 0;
pub const FILE_TYPE_IMAGE: i32 = 1;
pub const FILE_TYPE_VIDEO: i32 = 2;
pub const FILE_TYPE_ANDROID_APP: i32 = 3;
pub const FILE_TYPE_AUDIO: i32 = 4;
pub const FILE_TYPE_DOCUMENT: i32 = 5;
pub const FILE_TYPE_CONTACT_CARD: i32 = 6;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileMetadata {
    pub name: String,
    pub file_type: i32,
    pub payload_id: i64,
    pub size: i64,
    pub mime_type: String,
    pub id: i64,
    pub parent_folder: Option<String>,
}

impl FileMetadata {
    pub fn encode(&self) -> Vec<u8> {
        let mut enc = Encoder::new();
        enc.string(1, &self.name);
        enc.int32(2, self.file_type);
        enc.int64(3, self.payload_id);
        enc.int64(4, self.size);
        if !self.mime_type.is_empty() {
            enc.string(5, &self.mime_type);
        }
        enc.int64(6, self.id);
        if let Some(folder) = &self.parent_folder {
            enc.string(7, folder);
        }
        enc.finish()
    }

    pub fn decode_with(mut dec: Decoder<'_>) -> Result<Self, WireError> {
        let mut out = Self {
            mime_type: "application/octet-stream".into(),
            ..Self::default()
        };
        while let Some((field, value)) = dec.next_field()? {
            match field {
                1 => out.name = value.as_str()?.to_string(),
                2 => out.file_type = value.as_i32()?,
                3 => out.payload_id = value.as_i64()?,
                4 => out.size = value.as_i64()?,
                5 => out.mime_type = value.as_str()?.to_string(),
                6 => out.id = value.as_i64()?,
                7 => out.parent_folder = Some(value.as_str()?.to_string()),
                _ => {}
            }
        }
        Ok(out)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TextMetadata {
    pub text_title: String,
    pub text_type: i32,
    pub payload_id: i64,
    pub size: i64,
    pub id: i64,
    pub is_sensitive_text: bool,
}

impl TextMetadata {
    pub fn encode(&self) -> Vec<u8> {
        let mut enc = Encoder::new();
        enc.string(2, &self.text_title);
        enc.int32(3, self.text_type);
        enc.int64(4, self.payload_id);
        enc.int64(5, self.size);
        enc.int64(6, self.id);
        if self.is_sensitive_text {
            enc.bool(7, true);
        }
        enc.finish()
    }

    pub fn decode_with(mut dec: Decoder<'_>) -> Result<Self, WireError> {
        let mut out = Self::default();
        while let Some((field, value)) = dec.next_field()? {
            match field {
                2 => out.text_title = value.as_str()?.to_string(),
                3 => out.text_type = value.as_i32()?,
                4 => out.payload_id = value.as_i64()?,
                5 => out.size = value.as_i64()?,
                6 => out.id = value.as_i64()?,
                7 => out.is_sensitive_text = value.as_bool()?,
                _ => {}
            }
        }
        Ok(out)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WifiCredentialsMetadata {
    pub ssid: String,
    pub security_type: i32,
    pub payload_id: i64,
    pub id: i64,
}

impl WifiCredentialsMetadata {
    pub fn encode(&self) -> Vec<u8> {
        let mut enc = Encoder::new();
        enc.string(2, &self.ssid);
        enc.int32(3, self.security_type);
        enc.int64(4, self.payload_id);
        enc.int64(5, self.id);
        enc.finish()
    }

    pub fn decode_with(mut dec: Decoder<'_>) -> Result<Self, WireError> {
        let mut out = Self::default();
        while let Some((field, value)) = dec.next_field()? {
            match field {
                2 => out.ssid = value.as_str()?.to_string(),
                3 => out.security_type = value.as_i32()?,
                4 => out.payload_id = value.as_i64()?,
                5 => out.id = value.as_i64()?,
                _ => {}
            }
        }
        Ok(out)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IntroductionFrame {
    pub file_metadata: Vec<FileMetadata>,
    pub text_metadata: Vec<TextMetadata>,
    pub wifi_credentials_metadata: Vec<WifiCredentialsMetadata>,
    pub unsupported_app_count: usize,
    pub unsupported_stream_count: usize,
    pub start_transfer: bool,
}

impl IntroductionFrame {
    pub fn encode(&self) -> Vec<u8> {
        let mut enc = Encoder::new();
        for f in &self.file_metadata {
            enc.message(1, &f.encode());
        }
        for t in &self.text_metadata {
            enc.message(2, &t.encode());
        }
        for w in &self.wifi_credentials_metadata {
            enc.message(4, &w.encode());
        }
        if self.start_transfer {
            enc.bool(6, true);
        }
        enc.finish()
    }

    pub fn decode_with(mut dec: Decoder<'_>) -> Result<Self, WireError> {
        let mut out = Self::default();
        while let Some((field, value)) = dec.next_field()? {
            match field {
                1 => out
                    .file_metadata
                    .push(FileMetadata::decode_with(dec.nested(value.as_bytes()?)?)?),
                2 => out
                    .text_metadata
                    .push(TextMetadata::decode_with(dec.nested(value.as_bytes()?)?)?),
                4 => out.wifi_credentials_metadata.push(
                    WifiCredentialsMetadata::decode_with(dec.nested(value.as_bytes()?)?)?,
                ),
                5 => {
                    let _ = value.as_bytes()?;
                    out.unsupported_app_count += 1;
                }
                6 => out.start_transfer = value.as_bool()?,
                7 => {
                    let _ = value.as_bytes()?;
                    out.unsupported_stream_count += 1;
                }
                _ => {}
            }
        }
        Ok(out)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SharingConnectionResponseFrame {
    pub status: i32,
}

impl SharingConnectionResponseFrame {
    pub fn encode(&self) -> Vec<u8> {
        let mut enc = Encoder::new();
        enc.int32(1, self.status);
        enc.finish()
    }

    pub fn decode_with(mut dec: Decoder<'_>) -> Result<Self, WireError> {
        let mut out = Self::default();
        while let Some((field, value)) = dec.next_field()? {
            if field == 1 {
                out.status = value.as_i32()?;
            }
        }
        Ok(out)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PairedKeyEncryptionFrame {
    pub signed_data: Vec<u8>,
    pub secret_id_hash: Vec<u8>,
    pub optional_signed_data: Option<Vec<u8>>,
}

impl PairedKeyEncryptionFrame {
    pub fn encode(&self) -> Vec<u8> {
        let mut enc = Encoder::new();
        enc.bytes(1, &self.signed_data);
        enc.bytes(2, &self.secret_id_hash);
        if let Some(opt) = &self.optional_signed_data {
            enc.bytes(3, opt);
        }
        enc.finish()
    }

    pub fn decode_with(mut dec: Decoder<'_>) -> Result<Self, WireError> {
        let mut out = Self::default();
        while let Some((field, value)) = dec.next_field()? {
            match field {
                1 => out.signed_data = value.as_bytes()?.to_vec(),
                2 => out.secret_id_hash = value.as_bytes()?.to_vec(),
                3 => out.optional_signed_data = Some(value.as_bytes()?.to_vec()),
                _ => {}
            }
        }
        Ok(out)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PairedKeyResultFrame {
    pub status: i32,
    pub os_type: Option<i32>,
}

impl PairedKeyResultFrame {
    pub fn encode(&self) -> Vec<u8> {
        let mut enc = Encoder::new();
        enc.int32(1, self.status);
        if let Some(os) = self.os_type {
            enc.int32(2, os);
        }
        enc.finish()
    }

    pub fn decode_with(mut dec: Decoder<'_>) -> Result<Self, WireError> {
        let mut out = Self::default();
        while let Some((field, value)) = dec.next_field()? {
            match field {
                1 => out.status = value.as_i32()?,
                2 => out.os_type = Some(value.as_i32()?),
                _ => {}
            }
        }
        Ok(out)
    }
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct WifiCredentials {
    pub password: String,
    pub hidden_ssid: bool,
}

impl std::fmt::Debug for WifiCredentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WifiCredentials")
            .field("password", &"<redacted>")
            .field("hidden_ssid", &self.hidden_ssid)
            .finish()
    }
}

impl WifiCredentials {
    pub fn encode(&self) -> Vec<u8> {
        let mut enc = Encoder::new();
        enc.string(1, &self.password);
        if self.hidden_ssid {
            enc.bool(2, true);
        }
        enc.finish()
    }

    pub fn decode(data: &[u8]) -> Result<Self, WireError> {
        let mut dec = Decoder::new(data)?;
        let mut out = Self::default();
        while let Some((field, value)) = dec.next_field()? {
            match field {
                1 => out.password = value.as_str()?.to_string(),
                2 => out.hidden_ssid = value.as_bool()?,
                _ => {}
            }
        }
        Ok(out)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SharingFrame {
    Introduction(IntroductionFrame),
    Response(SharingConnectionResponseFrame),
    PairedKeyEncryption(PairedKeyEncryptionFrame),
    PairedKeyResult(PairedKeyResultFrame),
    Cancel,
    Unknown(i32),
}

impl SharingFrame {
    pub fn encode(&self) -> Vec<u8> {
        let mut v1 = Encoder::new();
        match self {
            Self::Introduction(f) => {
                v1.int32(1, SHARING_FRAME_INTRODUCTION);
                v1.message(2, &f.encode());
            }
            Self::Response(f) => {
                v1.int32(1, SHARING_FRAME_RESPONSE);
                v1.message(3, &f.encode());
            }
            Self::PairedKeyEncryption(f) => {
                v1.int32(1, SHARING_FRAME_PAIRED_KEY_ENCRYPTION);
                v1.message(4, &f.encode());
            }
            Self::PairedKeyResult(f) => {
                v1.int32(1, SHARING_FRAME_PAIRED_KEY_RESULT);
                v1.message(5, &f.encode());
            }
            Self::Cancel => v1.int32(1, SHARING_FRAME_CANCEL),
            Self::Unknown(t) => v1.int32(1, *t),
        }
        let mut outer = Encoder::new();
        outer.int32(1, SHARING_VERSION_V1);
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
        if version != SHARING_VERSION_V1 {
            return Err(WireError::InvalidValue("unsupported SharingFrame version"));
        }
        let mut v1 = outer.nested(v1_bytes.ok_or(WireError::MissingField("v1"))?)?;
        let mut frame_type = 0i32;
        let mut intro = None;
        let mut resp = None;
        let mut pke = None;
        let mut pkr = None;
        while let Some((field, value)) = v1.next_field()? {
            match field {
                1 => frame_type = value.as_i32()?,
                2 => intro = Some(IntroductionFrame::decode_with(v1.nested(value.as_bytes()?)?)?),
                3 => resp = Some(SharingConnectionResponseFrame::decode_with(v1.nested(value.as_bytes()?)?)?),
                4 => pke = Some(PairedKeyEncryptionFrame::decode_with(v1.nested(value.as_bytes()?)?)?),
                5 => pkr = Some(PairedKeyResultFrame::decode_with(v1.nested(value.as_bytes()?)?)?),
                _ => {}
            }
        }
        match frame_type {
            SHARING_FRAME_INTRODUCTION => Ok(Self::Introduction(intro.unwrap_or_default())),
            SHARING_FRAME_RESPONSE => Ok(Self::Response(resp.unwrap_or_default())),
            SHARING_FRAME_PAIRED_KEY_ENCRYPTION => {
                Ok(Self::PairedKeyEncryption(pke.unwrap_or_default()))
            }
            SHARING_FRAME_PAIRED_KEY_RESULT => Ok(Self::PairedKeyResult(pkr.unwrap_or_default())),
            SHARING_FRAME_CANCEL => Ok(Self::Cancel),
            other => Ok(Self::Unknown(other)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quickshare_proto_sharing_frame_roundtrip_and_wifi_redaction() {
        let intro = IntroductionFrame {
            file_metadata: vec![FileMetadata {
                name: "photo.jpg".into(),
                file_type: FILE_TYPE_IMAGE,
                payload_id: 101,
                size: 2048,
                mime_type: "image/jpeg".into(),
                id: 1,
                parent_folder: Some("Urlaub/Tag1".into()),
            }],
            text_metadata: vec![TextMetadata {
                text_title: "Link".into(),
                text_type: 2,
                payload_id: 102,
                size: 19,
                id: 2,
                is_sensitive_text: false,
            }],
            wifi_credentials_metadata: vec![WifiCredentialsMetadata {
                ssid: "Guest".into(),
                security_type: 2,
                payload_id: 103,
                id: 3,
            }],
            unsupported_app_count: 0,
            unsupported_stream_count: 0,
            start_transfer: false,
        };
        let frames = vec![
            SharingFrame::Introduction(intro),
            SharingFrame::Response(SharingConnectionResponseFrame { status: RESP_ACCEPT }),
            SharingFrame::PairedKeyEncryption(PairedKeyEncryptionFrame {
                signed_data: vec![0x11; 72],
                secret_id_hash: vec![0x22; 6],
                optional_signed_data: None,
            }),
            SharingFrame::PairedKeyResult(PairedKeyResultFrame {
                status: PAIRED_RESULT_UNABLE,
                os_type: Some(SHARING_OS_WINDOWS),
            }),
            SharingFrame::Cancel,
        ];
        for frame in frames {
            assert_eq!(SharingFrame::decode(&frame.encode()).unwrap(), frame);
        }

        let wifi = WifiCredentials {
            password: "TopSecretWifiPass".into(),
            hidden_ssid: true,
        };
        assert_eq!(WifiCredentials::decode(&wifi.encode()).unwrap(), wifi);
        assert!(!format!("{wifi:?}").contains("TopSecretWifiPass"));
    }
}
