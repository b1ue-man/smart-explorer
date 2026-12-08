//! The production keys of Project Sync (plan C1): this device's Share
//! identity signs (`ShareIdentity.iroh_secret`), the accepted direct
//! contacts check (`DirectContact.remote_public_key`), and the same
//! contacts open the folders of other members
//! (`share://direct/<contact>/<export>/<path>`, C1 „Orte der anderen
//! Mitglieder“). Rooms are no relation of a project (C1).
use super::signed_io::ProjectKeys;
use crate::share::{DirectAccessState, ShareIdentity, ShareProfiles};

/// One accepted direct contact as Project Sync uses it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContactKey {
    /// The contact's ID on this device (part of `share://direct/<id>/…`).
    pub contact_id: String,
    pub display_name: String,
    /// The other device's Share identity.
    pub device_id: String,
    /// The other device's public key (base32 Iroh key).
    pub public_key: String,
}

/// This device's keys and its accepted direct contacts.
pub struct ShareKeys {
    id: String,
    name: String,
    secret: iroh::SecretKey,
    public: String,
    contacts: Vec<ContactKey>,
}

impl ShareKeys {
    /// Loads the Share identity and the accepted direct contacts with a
    /// known device ID and key.
    pub fn load() -> Result<Self, String> {
        let identity = ShareIdentity::load_or_create(String::new())?;
        let profiles = ShareProfiles::load_checked(None)?;
        let contacts = profiles
            .direct_contacts
            .iter()
            .filter(|contact| contact.access_state == DirectAccessState::Accepted)
            .filter_map(|contact| {
                Some(ContactKey {
                    contact_id: contact.id.clone(),
                    display_name: contact.display_name.clone(),
                    device_id: contact.remote_device_id.clone()?,
                    public_key: contact.remote_public_key.clone()?,
                })
            })
            .collect();
        Ok(Self::from_parts(identity, contacts))
    }

    pub fn from_parts(identity: ShareIdentity, contacts: Vec<ContactKey>) -> Self {
        Self {
            id: identity.device_id,
            name: identity.device_name,
            public: identity.public_key,
            secret: identity.iroh_secret,
            contacts,
        }
    }

    /// This device's name.
    pub fn device_name(&self) -> &str {
        &self.name
    }

    /// The accepted direct contacts of this device.
    pub fn contacts(&self) -> &[ContactKey] {
        &self.contacts
    }

    /// The accepted direct contacts with `device_id`. More than one is
    /// possible (a device paired again keeps its device ID with a new key):
    /// a signature of any of them counts (`public_keys`), and `status` warns
    /// with the names of all of them (`connection::duplicate_contacts`).
    pub fn contacts_of(&self, device_id: &str) -> Vec<&ContactKey> {
        self.contacts
            .iter()
            .filter(|contact| contact.device_id == device_id)
            .collect()
    }
}

impl ProjectKeys for ShareKeys {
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
            .find(|contact| contact.device_id == device_id)
            .map(|contact| contact.public_key.clone())
    }

    fn public_keys(&self, device_id: &str) -> Vec<String> {
        self.contacts_of(device_id)
            .into_iter()
            .map(|contact| contact.public_key.clone())
            .collect()
    }
}
