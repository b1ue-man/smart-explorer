//! Signed project files (plan C1 „Signierte Projektdateien“): every file a
//! device leaves for another below `.se-project/` carries project ID,
//! sender, kind, recipient, sequence number, issue time, payload and an
//! Ed25519 signature over
//! `smart-explorer/project-file/v1\0<kind>\0<recipient>\0<canonical JSON>`
//! (the canonical JSON is the envelope without `signature`, object keys
//! sorted, no spaces). The keys themselves live in `os/shared/signed_io`.
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::Value;

use super::files::{FileKind, EVERYONE};

/// Domain label of the signed bytes.
pub const SIGN_DOMAIN: &str = "smart-explorer/project-file/v1";

/// A signed project file as stored.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SignedFile {
    pub project_id: String,
    /// Share identity of the writer.
    pub sender: String,
    pub kind: FileKind,
    /// Share identity of the reader, or `*`.
    pub recipient: String,
    pub seq: i64,
    pub issued_ms: i64,
    pub payload: Value,
    /// Base64 Ed25519 signature (`share::iroh_signature`).
    #[serde(default)]
    pub signature: String,
}

impl SignedFile {
    /// An unsigned file; sign with [`SignedFile::signing_bytes`].
    pub fn new<T: Serialize>(
        project_id: &str,
        sender: &str,
        kind: FileKind,
        recipient: &str,
        seq: i64,
        issued_ms: i64,
        payload: &T,
    ) -> Result<Self, String> {
        let recipient = if kind.for_everyone() {
            EVERYONE
        } else {
            recipient
        };
        Ok(Self {
            project_id: project_id.to_owned(),
            sender: sender.to_owned(),
            kind,
            recipient: recipient.to_owned(),
            seq,
            issued_ms,
            payload: serde_json::to_value(payload)
                .map_err(|error| format!("Projektdatei nicht darstellbar: {error}"))?,
            signature: String::new(),
        })
    }

    /// The bytes the signature covers.
    pub fn signing_bytes(&self) -> Result<Vec<u8>, String> {
        let mut value = serde_json::to_value(self)
            .map_err(|error| format!("Projektdatei nicht darstellbar: {error}"))?;
        if let Value::Object(map) = &mut value {
            map.remove("signature");
        }
        let mut bytes = Vec::new();
        bytes.extend_from_slice(SIGN_DOMAIN.as_bytes());
        bytes.push(0);
        bytes.extend_from_slice(self.kind.name().as_bytes());
        bytes.push(0);
        bytes.extend_from_slice(self.recipient.as_bytes());
        bytes.push(0);
        write_canonical(&value, &mut bytes);
        Ok(bytes)
    }

    /// The payload as `T`.
    pub fn payload<T: DeserializeOwned>(&self) -> Result<T, String> {
        serde_json::from_value(self.payload.clone())
            .map_err(|error| format!("Inhalt unlesbar: {error}"))
    }

    /// Checks everything but the signature against what the reader
    /// expects at this place (C1): kind, project, sender and recipient.
    pub fn check_place(
        &self,
        project_id: &str,
        kind: FileKind,
        sender: &str,
        reader: &str,
    ) -> Result<(), String> {
        if self.kind != kind {
            return Err(format!(
                "Dateiart {} statt {}",
                self.kind.name(),
                kind.name()
            ));
        }
        if self.project_id != project_id {
            return Err("anderes Projekt".into());
        }
        if self.sender != sender {
            return Err("anderer Absender".into());
        }
        let expected = if kind.for_everyone() {
            EVERYONE
        } else {
            reader
        };
        if self.recipient != expected {
            return Err("anderer Empfänger".into());
        }
        Ok(())
    }
}

/// Writes `value` as JSON with sorted object keys and no spaces.
pub fn write_canonical(value: &Value, out: &mut Vec<u8>) {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            out.push(b'{');
            for (index, key) in keys.iter().enumerate() {
                if index > 0 {
                    out.push(b',');
                }
                write_canonical(&Value::String((*key).clone()), out);
                out.push(b':');
                write_canonical(&map[*key], out);
            }
            out.push(b'}');
        }
        Value::Array(items) => {
            out.push(b'[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(b',');
                }
                write_canonical(item, out);
            }
            out.push(b']');
        }
        // Strings, numbers, booleans and null have one JSON form each.
        other => out.extend_from_slice(other.to_string().as_bytes()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::core::files::MemberFile;

    fn member_file() -> SignedFile {
        SignedFile::new(
            "0123456789abcdef0123456789abcdef",
            "dev-x",
            FileKind::Member,
            "dev-hub",
            7,
            1_000,
            &MemberFile {
                label: "Laptop".into(),
                se_version: "0.5.221".into(),
            },
        )
        .unwrap()
    }

    #[test]
    fn project_signed_bytes_bind_domain_kind_and_recipient_independent_of_field_order() {
        let file = member_file();
        let bytes = file.signing_bytes().unwrap();
        let prefix = b"smart-explorer/project-file/v1\0member\0dev-hub\0";
        assert!(bytes.starts_with(prefix));
        let json = std::str::from_utf8(&bytes[prefix.len()..]).unwrap();
        assert!(!json.contains("signature"));
        assert!(
            json.starts_with("{\"issued_ms\":1000,\"kind\":\"member\""),
            "{json}"
        );

        // The same content read back from a file with another field order
        // signs to the same bytes.
        let reordered: SignedFile = serde_json::from_str(
            r#"{"signature":"x","payload":{"se_version":"0.5.221","label":"Laptop"},"seq":7,
                "recipient":"dev-hub","issued_ms":1000,"kind":"member","sender":"dev-x",
                "project_id":"0123456789abcdef0123456789abcdef"}"#,
        )
        .unwrap();
        assert_eq!(reordered.signing_bytes().unwrap(), bytes);

        // A file every device reads is addressed to `*`.
        let project = SignedFile::new("p", "hub", FileKind::Project, "dev-x", 1, 1, &1).unwrap();
        assert_eq!(project.recipient, "*");
        assert!(project
            .signing_bytes()
            .unwrap()
            .starts_with(b"smart-explorer/project-file/v1\0project\0*\0"));
    }

    #[test]
    fn project_signed_file_checks_kind_project_sender_and_recipient() {
        let file = member_file();
        let project = "0123456789abcdef0123456789abcdef";
        assert!(file
            .check_place(project, FileKind::Member, "dev-x", "dev-hub")
            .is_ok());
        assert!(file
            .check_place(project, FileKind::MemberState, "dev-x", "dev-hub")
            .is_err());
        assert!(file
            .check_place(
                "ffffffffffffffffffffffffffffffff",
                FileKind::Member,
                "dev-x",
                "dev-hub"
            )
            .is_err());
        assert!(file
            .check_place(project, FileKind::Member, "dev-y", "dev-hub")
            .is_err());
        assert!(file
            .check_place(project, FileKind::Member, "dev-x", "dev-z")
            .is_err());
    }
}
