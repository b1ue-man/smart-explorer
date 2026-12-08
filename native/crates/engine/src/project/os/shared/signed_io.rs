//! Signing and checking project files with the Share keys (plan C1
//! „Signierte Projektdateien“): the writer signs with its Share key
//! (`ShareIdentity.iroh_secret`, `share::iroh_signature`); the reader checks
//! with the key of its accepted direct contact for the sender
//! (`DirectContact.remote_public_key`, `share::verify_iroh_signature`), the
//! expected kind at the place, project, sender, recipient and sequence
//! number. Keys come through [`ProjectKeys`], so tests use their own keys.
use serde::{de::DeserializeOwned, Serialize};

use crate::project::core::files::FileKind;
use crate::project::core::signed::SignedFile;

/// The keys this device signs and checks with.
pub trait ProjectKeys: Send + Sync {
    /// This device's Share identity.
    fn own_id(&self) -> &str;
    /// This device's public key (to check files it wrote itself).
    fn own_public_key(&self) -> &str;
    /// Signs `bytes` (base64 Ed25519).
    fn sign(&self, bytes: &[u8]) -> String;
    /// The public key of the accepted direct contact with `device_id`.
    fn public_key(&self, device_id: &str) -> Option<String>;
    /// The keys of every accepted direct contact with `device_id` (a device
    /// paired again keeps its ID with a new key, Tor 2 R1-B-08).
    fn public_keys(&self, device_id: &str) -> Vec<String> {
        self.public_key(device_id).into_iter().collect()
    }
}

/// A file of `kind` from this device for `recipient`, signed.
pub fn seal<T: Serialize>(
    keys: &dyn ProjectKeys,
    project_id: &str,
    kind: FileKind,
    recipient: &str,
    seq: i64,
    now_ms: i64,
    payload: &T,
) -> Result<SignedFile, String> {
    let mut file = SignedFile::new(
        project_id,
        keys.own_id(),
        kind,
        recipient,
        seq,
        now_ms,
        payload,
    )?;
    file.signature = keys.sign(&file.signing_bytes()?);
    Ok(file)
}

/// Checks `file` as a file of `kind` from `sender` in project `project_id`
/// for this device and returns its payload; the reason when it fails.
pub fn open<T: DeserializeOwned>(
    keys: &dyn ProjectKeys,
    file: &SignedFile,
    project_id: &str,
    kind: FileKind,
    sender: &str,
) -> Result<T, String> {
    file.check_place(project_id, kind, sender, keys.own_id())?;
    let candidates = if sender == keys.own_id() {
        vec![keys.own_public_key().to_owned()]
    } else {
        keys.public_keys(sender)
    };
    if candidates.is_empty() {
        return Err(format!(
            "kein angenommener Direktkontakt für Gerät {sender}"
        ));
    }
    // Any accepted contact of the sender may have signed it.
    let bytes = file.signing_bytes()?;
    if !candidates
        .iter()
        .any(|key| crate::share::verify_iroh_signature(key, &bytes, &file.signature))
    {
        return Err("Signatur ungültig".into());
    }
    file.payload()
}

/// Keys from a fixed secret and a table of contacts (tests, and callers
/// that already hold the identity).
pub struct StaticKeys {
    pub id: String,
    pub secret: iroh::SecretKey,
    public: String,
    pub contacts: Vec<(String, String)>,
}

impl StaticKeys {
    pub fn new(id: &str, secret: iroh::SecretKey, contacts: Vec<(String, String)>) -> Self {
        let public = secret.public().to_string();
        Self {
            id: id.to_owned(),
            secret,
            public,
            contacts,
        }
    }

    pub fn public(&self) -> &str {
        &self.public
    }
}

impl ProjectKeys for StaticKeys {
    fn own_id(&self) -> &str {
        &self.id
    }

    fn own_public_key(&self) -> &str {
        &self.public
    }

    fn sign(&self, bytes: &[u8]) -> String {
        crate::share::iroh_signature(&self.secret, bytes)
    }

    fn public_key(&self, device_id: &str) -> Option<String> {
        self.contacts
            .iter()
            .find(|(id, _)| id == device_id)
            .map(|(_, key)| key.clone())
    }

    fn public_keys(&self, device_id: &str) -> Vec<String> {
        self.contacts
            .iter()
            .filter(|(id, _)| id == device_id)
            .map(|(_, key)| key.clone())
            .collect()
    }
}

/// Test keys: a hub and a member that know each other, and a stranger.
#[cfg(any(test, feature = "test-support"))]
pub fn test_keys() -> (StaticKeys, StaticKeys, StaticKeys) {
    let secret = |seed: u8| iroh::SecretKey::from_bytes(&[seed; 32]);
    let (hub_secret, member_secret, stranger_secret) = (secret(1), secret(2), secret(3));
    let hub_public = hub_secret.public().to_string();
    let member_public = member_secret.public().to_string();
    let hub = StaticKeys::new(
        "dev-hub",
        hub_secret,
        vec![("dev-x".into(), member_public.clone())],
    );
    let member = StaticKeys::new("dev-x", member_secret, vec![("dev-hub".into(), hub_public)]);
    let stranger = StaticKeys::new(
        "dev-x",
        stranger_secret,
        vec![("dev-hub".into(), member_public)],
    );
    (hub, member, stranger)
}

#[cfg(test)]
#[path = "signed_io_tests.rs"]
mod tests;
