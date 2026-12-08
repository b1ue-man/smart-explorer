//! What every project action of this device works with (plan D
//! „Engine-Vertrag“): the project list, this device's keys, its accepted
//! direct contacts and its name. Production loads them from the Share
//! identity and profiles ([`Env::load`]); tests build them from temporary
//! folders and test identities ([`Env::new`]).
use std::sync::Arc;

use super::share_keys::{ContactKey, ShareKeys};
use super::signed_io::ProjectKeys;
use super::store::ProjectStore;
use crate::project::core::types::ProjectRecord;
use crate::syncjobs::Runner;
use crate::vfs::{BackendHandle, LocalBackend};

/// The project context of this device.
#[derive(Clone)]
pub struct Env {
    pub store: ProjectStore,
    pub keys: Arc<dyn ProjectKeys>,
    pub contacts: Vec<ContactKey>,
    /// This device's display name (Share device name).
    pub device_label: String,
    /// Who runs the hub's `submit` and `resolve` pairs (C5 „Läuferkennung“):
    /// `Cli` for CLI and MCP, `Desktop`/`Android` for the windows (Tor 2
    /// R4-N-05).
    pub runner: Runner,
}

impl Env {
    /// The default project list with the Share identity and contacts.
    pub fn load() -> Result<Self, String> {
        let keys = ShareKeys::load()?;
        let contacts = keys.contacts().to_vec();
        let device_label = keys.device_name().to_owned();
        Ok(Self {
            store: ProjectStore::open_default(),
            keys: Arc::new(keys),
            contacts,
            device_label,
            runner: Runner::Cli,
        })
    }

    pub fn new(
        store: ProjectStore,
        keys: Arc<dyn ProjectKeys>,
        contacts: Vec<ContactKey>,
        device_label: impl Into<String>,
    ) -> Self {
        Self {
            store,
            keys,
            contacts,
            device_label: device_label.into(),
            runner: Runner::Cli,
        }
    }

    /// This context with the runner of the calling surface.
    pub fn with_runner(mut self, runner: Runner) -> Self {
        self.runner = runner;
        self
    }

    pub fn own_id(&self) -> &str {
        self.keys.own_id()
    }

    /// The accepted direct contacts with `device_id`.
    pub fn contacts_of(&self, device_id: &str) -> Vec<&ContactKey> {
        self.contacts
            .iter()
            .filter(|contact| contact.device_id == device_id)
            .collect()
    }

    /// The contact with this contact ID.
    pub fn contact(&self, contact_id: &str) -> Option<&ContactKey> {
        self.contacts
            .iter()
            .find(|contact| contact.contact_id == contact_id)
    }

    /// The project named `project` (name, ID or unique ID prefix).
    pub fn find(&self, project: &str) -> Result<ProjectRecord, String> {
        self.store.find(project)
    }
}

/// Milliseconds since the Unix epoch.
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

/// This device's own project folder as a backend; paths below it are the
/// folder joined with a relative path (`shared_files::join`).
pub fn own_backend(record: &ProjectRecord) -> BackendHandle {
    Arc::new(LocalBackend::new(&record.root))
}

/// Another device's folder at `location` (`share://direct/…`, or a local
/// path in tests): its backend and root path, resolved like a sync
/// endpoint. Opens no connection by itself; the first file request does.
pub fn open_location(location: &str) -> Result<(BackendHandle, String), String> {
    crate::connect::resolve_endpoint(location)
}
