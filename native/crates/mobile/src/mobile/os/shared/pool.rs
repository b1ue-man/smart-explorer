//! One live backend per connection, reused across calls like a desktop tab
//! keeps its `RemoteState`. Remote backends are wrapped in `CachingBackend`
//! (the desktop browsing cache); local paths share one `LocalBackend`.
//! A vault (`vault://`) is pooled per site without the browsing cache, so no
//! cleartext listing outlives a lock, and is reopened once its session is
//! locked (the next unlock brings a new session).
//! A project view (`project://`) is pooled per project as written, behind
//! the browsing cache like the desktop tab; `project.*` changes drop it.
use super::error::ApiError;
use super::location::{Loc, LocKind};
use super::runtime::lock;
use crate::vfs::{BackendHandle, CachingBackend, LocalBackend};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime};

/// Browsed archives kept open; the least recently used one goes first.
const MAX_POOLED_ZIPS: usize = 4;

struct Pooled {
    backend: BackendHandle,
    /// Archive size and modification time a `ZipBackend` was opened with.
    zip_stamp: Option<(u64, Option<SystemTime>)>,
    /// The session of a vault backend: stale once it is locked.
    vault: Option<Arc<crate::vault::VaultSession>>,
    last_used: Instant,
}

impl Pooled {
    fn stale(&self) -> bool {
        self.vault
            .as_ref()
            .is_some_and(|session| session.is_locked())
    }
}

pub(crate) struct BackendPool {
    local: BackendHandle,
    entries: Mutex<HashMap<String, Pooled>>,
}

enum Plan {
    Saved(crate::creds::SavedConnection, String),
    GDrive(String),
    Share(crate::share::PeerOpenTarget, String),
    Zip(String, String),
    /// Site as written, cleartext path.
    Vault(String, String),
    /// Project as written (name or ID), view path.
    Project(String, String),
}

impl BackendPool {
    pub(crate) fn new() -> Self {
        Self {
            local: Arc::new(LocalBackend::new("/")),
            entries: Mutex::new(HashMap::new()),
        }
    }

    pub(crate) fn resolve(&self, loc: &Loc) -> Result<(BackendHandle, String), ApiError> {
        let (key, plan) = match self.plan(loc)? {
            Some(planned) => planned,
            None => return Ok((self.local.clone(), loc.path.clone())),
        };
        let zip_stamp = match &plan {
            Plan::Zip(archive, _) => match archive_stamp(archive) {
                Ok(stamp) => Some(stamp),
                Err(error) => {
                    // A deleted or replaced archive releases its backend.
                    lock(&self.entries).remove(&key);
                    return Err(error);
                }
            },
            _ => None,
        };
        if let Some(pooled) = lock(&self.entries).get_mut(&key) {
            if pooled.zip_stamp == zip_stamp && !pooled.stale() {
                pooled.last_used = Instant::now();
                return Ok((pooled.backend.clone(), plan.path().to_string()));
            }
        }
        // Connect without holding the pool lock; a concurrent winner is kept.
        let (backend, path, vault) = open(plan)?;
        let mut entries = lock(&self.entries);
        if zip_stamp.is_some() && !entries.contains_key(&key) {
            make_room_for_zip(&mut entries);
        }
        let pooled = entries
            .entry(key)
            .and_modify(|pooled| {
                if pooled.zip_stamp != zip_stamp || pooled.stale() {
                    pooled.backend = backend.clone();
                    pooled.zip_stamp = zip_stamp;
                    pooled.vault = vault.clone();
                }
                pooled.last_used = Instant::now();
            })
            .or_insert_with(|| Pooled {
                backend: backend.clone(),
                zip_stamp,
                vault,
                last_used: Instant::now(),
            });
        Ok((pooled.backend.clone(), path))
    }

    /// Forgets the connection of `loc`; the next call reconnects.
    pub(crate) fn evict(&self, loc: &Loc) {
        if let Ok(Some((key, _))) = self.plan(loc) {
            lock(&self.entries).remove(&key);
        }
    }

    pub(crate) fn retain(&self, keep: impl Fn(&str) -> bool) {
        lock(&self.entries).retain(|key, _| keep(key));
    }

    /// The pool key and how to open the backend; `None` for local paths.
    fn plan(&self, loc: &Loc) -> Result<Option<(String, Plan)>, ApiError> {
        let location = loc.location();
        Ok(Some(match loc.kind {
            LocKind::Local => return Ok(None),
            LocKind::Trash => {
                return Err(ApiError::unsupported("Der Papierkorb ist kein Dateiort"))
            }
            LocKind::Sftp | LocKind::Ftp | LocKind::Ftps | LocKind::Webdav | LocKind::Smb => {
                let (connection, path) =
                    crate::connect::saved_and_path(&location).ok_or_else(|| {
                        ApiError::not_found(
                            "Keine gespeicherte Verbindung für diese Remote-Adresse gefunden",
                        )
                    })?;
                (connection.account(), Plan::Saved(connection, path))
            }
            LocKind::GDrive => ("gdrive://".to_string(), Plan::GDrive(loc.path.clone())),
            LocKind::Share => {
                let (target, path) = crate::share::PeerOpenTarget::from_endpoint(&location)
                    .ok_or_else(|| ApiError::invalid("Ungültige Share-Adresse"))?;
                (target.endpoint_prefix(), Plan::Share(target, path))
            }
            LocKind::Zip => {
                let archive = loc
                    .zip_archive()
                    .ok_or_else(|| ApiError::invalid("Ungültiger ZIP-Ort"))?
                    .to_string();
                (
                    format!("zip://{archive}"),
                    Plan::Zip(archive, loc.path.clone()),
                )
            }
            LocKind::Vault => {
                let site = loc
                    .prefix
                    .split_once("://")
                    .map(|(_, site)| site.to_string())
                    .ok_or_else(|| ApiError::invalid("Ungültiger Tresorort"))?;
                // Keyed by the site ID; other spellings are resolved once.
                let id = if crate::vault::is_site_id(&site) {
                    site.clone()
                } else {
                    crate::vault::RegistryStore::open_default()
                        .resolve(&site)
                        .map_err(ApiError::not_found)?
                        .id
                };
                (
                    crate::vault::vault_location(&id, "")
                        .trim_end_matches('/')
                        .to_string(),
                    Plan::Vault(id, loc.path.clone()),
                )
            }
            LocKind::Project => {
                let project = loc
                    .prefix
                    .split_once("://")
                    .map(|(_, project)| project.to_string())
                    .ok_or_else(|| ApiError::invalid("Ungültiger Projektort"))?;
                (loc.prefix.clone(), Plan::Project(project, loc.path.clone()))
            }
        }))
    }
}

impl Plan {
    fn path(&self) -> &str {
        match self {
            Plan::Saved(_, path)
            | Plan::GDrive(path)
            | Plan::Share(_, path)
            | Plan::Zip(_, path)
            | Plan::Vault(_, path)
            | Plan::Project(_, path) => path,
        }
    }
}

/// The backend of a plan, its path and, for a vault, its session.
type Opened = (
    BackendHandle,
    String,
    Option<Arc<crate::vault::VaultSession>>,
);

fn open(plan: Plan) -> Result<Opened, ApiError> {
    let (backend, path) = match plan {
        Plan::Saved(connection, path) => {
            let (backend, _) =
                crate::connect::open_saved_at(&connection, &path).map_err(connect_error)?;
            (backend, path)
        }
        Plan::GDrive(path) => {
            let (backend, _) = crate::connect::open_gdrive(&path).map_err(ApiError::connection)?;
            (backend, path)
        }
        Plan::Share(target, path) => {
            // Z-A1: the embedded worker's own Share host in this process,
            // without the loopback proxy back into the same process; jobs
            // still record the proxy's identity. Before the embedded worker
            // serves, through the worker as before. The app's file views
            // browse with this handle: metadata presence of a person (E4);
            // its jobs and background runs take a handle of their own
            // (`daemon::job_handle`, `TransferWorker::job_sides`).
            let origin = crate::share::OperationOrigin::User;
            let (_, backend, _) = match crate::daemon::open_share_in_process(&target, origin) {
                Some(opened) => opened,
                None => crate::daemon::open_share_backend_for(target, origin),
            }
            .map_err(ApiError::connection)?;
            (backend, path)
        }
        Plan::Project(project, path) => {
            // The view opens the other devices' folders itself on the first
            // request (engine `project::open_view`); its root is `/`.
            let (backend, _) = crate::project::open_view(&project).map_err(ApiError::not_found)?;
            (backend, path)
        }
        Plan::Zip(archive, path) => {
            let backend = crate::zipfs::ZipBackend::open(&archive)
                .map_err(|error| ApiError::from(error).context("ZIP öffnen"))?;
            // The archive map is already in memory; no browsing cache needed.
            return Ok((Arc::new(backend), path, None));
        }
        Plan::Vault(site, path) => {
            // No browsing cache: a cached listing would outlive the lock.
            let opened = crate::vault::open_vault_backend(&site, &path).map_err(vault_error)?;
            return Ok((opened.backend, opened.path, Some(opened.session)));
        }
    };
    let backend: BackendHandle = if backend.is_local() {
        backend
    } else {
        Arc::new(CachingBackend::new(backend))
    };
    Ok((backend, path, None))
}

/// A vault that did not open: locked (`vault_locked`, C7.5), not entered,
/// or its storage location failed.
fn vault_error(error: crate::vault::VaultOpenError) -> ApiError {
    match error.code() {
        Some(code) => ApiError::new(code, error.to_string()),
        None => match error {
            crate::vault::VaultOpenError::Unknown(message) => ApiError::not_found(message),
            other => connect_error(other.to_string()),
        },
    }
}

/// A failed connect: a missing SMB share is `not_found` (named in the
/// message), sign-in failures `auth`, everything else `network`.
pub(crate) fn connect_error(message: String) -> ApiError {
    if crate::sftp::unknown_host_key(&message).is_some() {
        // The app asks the person and confirms with `conn.trustHostKey`.
        ApiError::new("host_key_unknown", message)
    } else if crate::smb::names_missing_share(&message) {
        ApiError::not_found(message)
    } else {
        ApiError::connection(message)
    }
}

/// Closes the least recently used archives until a new one fits below
/// `MAX_POOLED_ZIPS`. Remote connections are never touched; running tasks
/// keep their own handle.
fn make_room_for_zip(entries: &mut HashMap<String, Pooled>) {
    let mut zips: Vec<(Instant, String)> = entries
        .iter()
        .filter(|(_, pooled)| pooled.zip_stamp.is_some())
        .map(|(key, pooled)| (pooled.last_used, key.clone()))
        .collect();
    zips.sort();
    let excess = (zips.len() + 1).saturating_sub(MAX_POOLED_ZIPS);
    for (_, key) in zips.into_iter().take(excess) {
        entries.remove(&key);
    }
}

fn archive_stamp(archive: &str) -> Result<(u64, Option<SystemTime>), ApiError> {
    let metadata =
        std::fs::metadata(archive).map_err(|error| ApiError::from(error).context("ZIP lesen"))?;
    if !metadata.is_file() {
        return Err(ApiError::invalid("Das ZIP-Archiv ist keine Datei"));
    }
    Ok((metadata.len(), metadata.modified().ok()))
}

#[cfg(test)]
#[path = "pool_origin_tests.rs"]
mod origin_tests;
