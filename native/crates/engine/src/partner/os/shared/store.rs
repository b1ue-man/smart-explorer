//! The counterparts on this device (plan C3): one
//! `<sync-data>/partner-setups/<k>/<job-id>.json` (`PartnerRecord`) per
//! setup another device coordinates, `<k>` = 16 hex characters of SHA-256
//! of the coordinator's device ID from the Share principal. The folder lies
//! outside `sync/jobs/`, so `syncjobs::load` never reads a counterpart and
//! no service runs one (V6 „nicht beide seiten gegeneinander kämpfen“).
//!
//! Changes run under a process mutex and a file lock (`store.lock`); every
//! file is replaced atomically (`write_private_atomic`). A coordinator only
//! reaches the records below its own key (C4 „Rechteprüfung“).
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use sha2::{Digest, Sha256};

use crate::partner::core::types::{DeviceRef, PartnerAnnouncement, PartnerRecord};

/// Folder of the counterparts below the sync data folder.
pub const PARTNER_DIR: &str = "partner-setups";
const LOCK_FILE: &str = "store.lock";
const RECORD_SUFFIX: &str = ".json";
/// One record (C3: `ignore`, `keep` and `fixed` travel completely).
pub const MAX_RECORD_BYTES: u64 = 2 * 1024 * 1024;
/// Records and bytes of one coordinator (UA-04).
pub const MAX_PER_COORDINATOR: usize = 512;
pub const MAX_BYTES_PER_COORDINATOR: u64 = 64 * 1024 * 1024;
/// Records and bytes of all coordinators together (UA-04).
pub const MAX_RECORDS: usize = 2048;
pub const MAX_BYTES: u64 = 256 * 1024 * 1024;
/// „Hier entfernen“ without a relation or after this long without a state
/// from the coordinator (UA-08).
pub const STALE_AFTER_MS: i64 = 14 * 24 * 60 * 60 * 1000;
/// Longest job ID (`syncjobs` `MAX_ID_LEN`).
const MAX_JOB_ID_LEN: usize = 128;

static WRITE_LOCK: Mutex<()> = Mutex::new(());

/// The limits of the store (C3, UA-04).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub record_bytes: u64,
    pub per_coordinator: usize,
    pub bytes_per_coordinator: u64,
    pub records: usize,
    pub bytes: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            record_bytes: MAX_RECORD_BYTES,
            per_coordinator: MAX_PER_COORDINATOR,
            bytes_per_coordinator: MAX_BYTES_PER_COORDINATOR,
            records: MAX_RECORDS,
            bytes: MAX_BYTES,
        }
    }
}

/// The counterparts in one folder.
#[derive(Clone, Debug)]
pub struct PartnerStore {
    root: PathBuf,
    limits: Limits,
}

/// One state a coordinator sends for one setup (C4 `PartnerUpdate`); the
/// host adds what only it knows (physical place, digest, its own name for
/// the coordinator).
pub struct Update<'a> {
    pub coordinator: &'a DeviceRef,
    pub job_id: &'a str,
    pub epoch: &'a str,
    pub seq: u64,
    /// `None` = the setup is gone or its side no longer points here.
    pub announced: Option<PartnerAnnouncement>,
    pub own_physical: Option<String>,
    pub own_digest: Option<String>,
    pub now_ms: i64,
}

/// What an update did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Applied {
    Stored,
    Removed,
    /// Same epoch and a sequence number not above the stored one: an older
    /// or repeated state, nothing changed (UA-01).
    Ignored,
}

/// Why an update was refused; nothing was written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    RecordTooLarge,
    CoordinatorRecords,
    CoordinatorBytes,
    TotalRecords,
    TotalBytes,
    /// A value of the request is no valid name (`job_id`, `epoch`, device).
    Invalid(&'static str),
    /// Reading or writing failed; the reason is for the log only.
    Io(String),
}

impl Refusal {
    /// The text the coordinator shows at its setup (C3), `device` = this
    /// device's name.
    pub fn text(&self, device: &str) -> String {
        let limit = match self {
            Refusal::RecordTooLarge => "2 MiB je Gegenstück",
            Refusal::CoordinatorRecords => "512 Gegenstücke je Gerät",
            Refusal::CoordinatorBytes => "64 MiB je Gerät",
            Refusal::TotalRecords => "2048 Gegenstücke",
            Refusal::TotalBytes => "256 MiB",
            Refusal::Invalid(what) => {
                return format!("Gegenstück abgelehnt: ungültige Angabe ({what})")
            }
            Refusal::Io(_) => {
                return format!("Gegenstück abgelehnt: {device} konnte es nicht speichern")
            }
        };
        format!("Gegenstück abgelehnt: {device} hat die Grenze für Gegenstücke erreicht ({limit})")
    }
}

/// What `load` found: the records and the files that could not be read,
/// as (path, reason). A broken file never hides the others.
#[derive(Debug, Default)]
pub struct PartnerLoad {
    pub records: Vec<PartnerRecord>,
    pub broken: Vec<(String, String)>,
}

/// Holds the store's write lock.
pub struct StoreGuard {
    _file: std::fs::File,
    _process: MutexGuard<'static, ()>,
}

/// The folder key of a coordinator: 16 hex characters of SHA-256 of its
/// device ID.
pub fn coordinator_key(device_id: &str) -> String {
    Sha256::digest(device_id.as_bytes())
        .iter()
        .take(8)
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// A job ID usable as a file name (`syncjobs` identity rule).
pub fn valid_job_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_JOB_ID_LEN
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn is_hex(text: &str, len: usize) -> bool {
    text.len() == len && text.bytes().all(|b| b.is_ascii_hexdigit())
}

/// An epoch of a coordinator: 128 bits in 32 hex characters (UA-01).
pub fn valid_epoch(epoch: &str) -> bool {
    is_hex(epoch, 32)
}

impl PartnerStore {
    /// Determine the winner here, never disclose another peer's identity
    /// or setup to a coordinator. Unknown places cannot be compared.
    pub(crate) fn winning_counterpart(&self, record: &PartnerRecord) -> Option<PartnerRecord> {
        let pair = |r: &PartnerRecord| {
            crate::partner::known_pair(r.own_digest.as_deref(), r.announced.other.digest.as_deref())
        };
        let want = pair(record)?;
        self.load()
            .records
            .into_iter()
            .filter(|r| {
                r.coordinator.device_id < record.coordinator.device_id
                    && pair(r).as_ref() == Some(&want)
            })
            .min_by(|a, b| {
                (&a.coordinator.device_id, &a.job_id).cmp(&(&b.coordinator.device_id, &b.job_id))
            })
    }

    /// `<sync-data>/partner-setups`.
    pub fn open_default() -> Self {
        Self::at(crate::support_dirs::sync_data_dir().join(PARTNER_DIR))
    }

    pub fn at(root: PathBuf) -> Self {
        Self {
            root,
            limits: Limits::default(),
        }
    }

    /// The same store with other limits (tests of the limit rules).
    #[cfg(any(test, feature = "test-support"))]
    pub fn with_limits(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }

    pub fn limits(&self) -> Limits {
        self.limits
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The folder of one coordinator.
    pub fn coordinator_dir(&self, device_id: &str) -> PathBuf {
        self.root.join(coordinator_key(device_id))
    }

    fn record_path(&self, device_id: &str, job_id: &str) -> PathBuf {
        self.coordinator_dir(device_id)
            .join(format!("{job_id}{RECORD_SUFFIX}"))
    }

    /// The outbox folder of one counterpart (`outbox`).
    pub fn outbox_dir(&self, device_id: &str, job_id: &str) -> PathBuf {
        self.coordinator_dir(device_id).join("outbox").join(job_id)
    }

    /// The kept results of one counterpart (`outbox`).
    pub fn results_path(&self, device_id: &str, job_id: &str) -> PathBuf {
        self.coordinator_dir(device_id)
            .join("results")
            .join(format!("{job_id}{RECORD_SUFFIX}"))
    }

    /// The write lock (process mutex plus file lock).
    pub fn lock(&self) -> io::Result<StoreGuard> {
        let process = WRITE_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
        crate::support_dirs::ensure_private_dir(&self.root)?;
        let file = crate::support_dirs::open_private_lock(&self.root.join(LOCK_FILE))?;
        file.lock()?;
        Ok(StoreGuard {
            _file: file,
            _process: process,
        })
    }

    /// Applies one state of a coordinator (C3, C4): a different epoch
    /// replaces the stored record whatever its sequence number, the same
    /// epoch only with a larger one; `None` removes record, outbox and
    /// results. Limits are checked before anything is written.
    pub fn apply(&self, update: Update<'_>) -> Result<Applied, Refusal> {
        let device_id = update.coordinator.device_id.as_str();
        if device_id.is_empty() || device_id.len() > 256 {
            return Err(Refusal::Invalid("Gerät"));
        }
        if !valid_job_id(update.job_id) {
            return Err(Refusal::Invalid("job_id"));
        }
        if !valid_epoch(update.epoch) {
            return Err(Refusal::Invalid("epoch"));
        }
        let _guard = self
            .lock()
            .map_err(|error| Refusal::Io(error.to_string()))?;
        let path = self.record_path(device_id, update.job_id);
        if let Some(stored) = read_record(&path).map_err(Refusal::Io)? {
            if stored.coordinator.device_id != device_id || stored.job_id != update.job_id {
                return Err(Refusal::Invalid("Gerät oder Setup"));
            }
            if stored.epoch == update.epoch && update.seq <= stored.seq {
                return Ok(Applied::Ignored);
            }
        }
        let Some(announced) = update.announced else {
            self.remove_all(device_id, update.job_id)
                .map_err(|error| Refusal::Io(error.to_string()))?;
            return Ok(Applied::Removed);
        };
        let record = PartnerRecord {
            coordinator: update.coordinator.clone(),
            job_id: update.job_id.to_string(),
            epoch: update.epoch.to_string(),
            seq: update.seq,
            received_ms: update.now_ms,
            own_physical: update.own_physical,
            own_digest: update.own_digest,
            announced,
        };
        let bytes = serde_json::to_vec(&record).map_err(|error| Refusal::Io(error.to_string()))?;
        let size = bytes.len() as u64;
        let limits = self.limits;
        if size > limits.record_bytes {
            return Err(Refusal::RecordTooLarge);
        }
        let usage = self.usage(&path, &coordinator_key(device_id));
        if usage.coordinator_records + 1 > limits.per_coordinator {
            return Err(Refusal::CoordinatorRecords);
        }
        if usage.coordinator_bytes + size > limits.bytes_per_coordinator {
            return Err(Refusal::CoordinatorBytes);
        }
        if usage.total_records + 1 > limits.records {
            return Err(Refusal::TotalRecords);
        }
        if usage.total_bytes + size > limits.bytes {
            return Err(Refusal::TotalBytes);
        }
        crate::support_dirs::write_private_atomic(&path, &bytes)
            .map_err(|error| Refusal::Io(error.to_string()))?;
        Ok(Applied::Stored)
    }

    /// Records and bytes stored now, without the file `except` (the record
    /// an update replaces).
    fn usage(&self, except: &Path, key: &str) -> Usage {
        let mut usage = Usage::default();
        for (dir_key, path, size) in self.record_files() {
            if path == except {
                continue;
            }
            usage.total_records += 1;
            usage.total_bytes += size;
            if dir_key == key {
                usage.coordinator_records += 1;
                usage.coordinator_bytes += size;
            }
        }
        usage
    }

    /// (folder key, path, size) of every record file.
    fn record_files(&self) -> Vec<(String, PathBuf, u64)> {
        let mut out = Vec::new();
        let Ok(dirs) = std::fs::read_dir(&self.root) else {
            return out;
        };
        for dir in dirs.flatten() {
            let key = dir.file_name().to_string_lossy().into_owned();
            if !is_hex(&key, 16) {
                continue;
            }
            let Ok(files) = std::fs::read_dir(dir.path()) else {
                continue;
            };
            for file in files.flatten() {
                let name = file.file_name().to_string_lossy().into_owned();
                let is_record = name.ends_with(RECORD_SUFFIX) && !name.starts_with('.');
                let Ok(meta) = file.metadata() else { continue };
                if is_record && meta.is_file() {
                    out.push((key.clone(), file.path(), meta.len()));
                }
            }
        }
        out.sort();
        out
    }

    /// Every counterpart on this device.
    pub fn load(&self) -> PartnerLoad {
        self.load_where(|_| true)
    }

    /// The counterparts of one coordinator (`PartnerWatch`, C4).
    pub fn load_for(&self, device_id: &str) -> PartnerLoad {
        let key = coordinator_key(device_id);
        let mut load = self.load_where(|dir_key| dir_key == key);
        load.records
            .retain(|record| record.coordinator.device_id == device_id);
        load
    }

    fn load_where(&self, wanted: impl Fn(&str) -> bool) -> PartnerLoad {
        let mut load = PartnerLoad::default();
        for (key, path, _) in self.record_files() {
            if !wanted(&key) {
                continue;
            }
            match read_record(&path) {
                Ok(Some(record)) if coordinator_key(&record.coordinator.device_id) == key => {
                    load.records.push(record)
                }
                Ok(Some(_)) => load.broken.push((
                    path.display().to_string(),
                    "liegt unter einem fremden Schlüssel".into(),
                )),
                Ok(None) => {}
                Err(error) => load.broken.push((path.display().to_string(), error)),
            }
        }
        load
    }

    /// The counterpart of `job_id` from coordinator `device_id`.
    pub fn get(&self, device_id: &str, job_id: &str) -> Result<Option<PartnerRecord>, String> {
        if !valid_job_id(job_id) {
            return Ok(None);
        }
        Ok(read_record(&self.record_path(device_id, job_id))?
            .filter(|record| record.coordinator.device_id == device_id && record.job_id == job_id))
    }

    /// „Hier entfernen“ (C9, UA-08): only when the coordinator has no
    /// relation to this device any more (`relation_exists` false) or sent no
    /// state for 14 days. The coordinator creates it again with its next
    /// state while the setup exists there.
    pub fn forget(
        &self,
        device_id: &str,
        job_id: &str,
        now_ms: i64,
        relation_exists: bool,
    ) -> Result<(), String> {
        let _guard = self.lock().map_err(|error| error.to_string())?;
        let Some(record) = self.get(device_id, job_id)? else {
            return Err(format!("Kein Gegenstück {job_id} gefunden"));
        };
        let stale = now_ms.saturating_sub(record.received_ms) >= STALE_AFTER_MS;
        if relation_exists && !stale {
            return Err(format!(
                "{} pflegt dieses Gegenstück noch – „Hier entfernen“ geht erst ohne Beziehung oder nach 14 Tagen ohne Stand",
                record.coordinator.label
            ));
        }
        self.remove_all(device_id, job_id)
            .map_err(|error| error.to_string())
    }

    /// Removes record, outbox and results of one counterpart; missing parts
    /// are no error.
    fn remove_all(&self, device_id: &str, job_id: &str) -> io::Result<()> {
        remove_if_present(&self.record_path(device_id, job_id))?;
        remove_if_present(&self.results_path(device_id, job_id))?;
        match std::fs::remove_dir_all(self.outbox_dir(device_id, job_id)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }
}

#[derive(Default)]
struct Usage {
    coordinator_records: usize,
    coordinator_bytes: u64,
    total_records: usize,
    total_bytes: u64,
}

fn remove_if_present(path: &Path) -> io::Result<()> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// One record; `Ok(None)` without a file.
fn read_record(path: &Path) -> Result<Option<PartnerRecord>, String> {
    let text = match crate::support_dirs::read_private_text(path, MAX_RECORD_BYTES) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.to_string()),
    };
    serde_json::from_str(&text)
        .map(Some)
        .map_err(|error| format!("unlesbar: {error}"))
}
