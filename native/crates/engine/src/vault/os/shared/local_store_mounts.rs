//! Active vault mount roots and opened vault backends across processes
//! (`R2-2-002`, vault plan K09/K11/K20/K21).
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};

use crate::vault::core::klartext_policy::within;
use crate::vault::core::sealed::SealPurpose;
use crate::vfs::{Backend, Scheme};

use super::super::session::hosts_register;
use super::{ProcessSealing, SiteSealing};

fn mounts() -> &'static Mutex<Vec<(String, PathBuf)>> {
    static MOUNTS: OnceLock<Mutex<Vec<(String, PathBuf)>>> = OnceLock::new();
    MOUNTS.get_or_init(Default::default)
}

/// A vault drive of `site` appeared at `path` (folder or drive root).
pub fn publish_vault_mount(site: &str, path: &Path) {
    let mut known = mounts().lock().unwrap_or_else(PoisonError::into_inner);
    if !known
        .iter()
        .any(|(known_site, known_path)| known_site == site && known_path == path)
    {
        known.push((site.to_string(), path.to_path_buf()));
    }
}

/// The vault drive of `site` at `path` ended.
pub fn withdraw_vault_mount(site: &str, path: &Path) {
    mounts()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .retain(|(known_site, known_path)| !(known_site == site && known_path == path));
}

pub(in crate::vault::os) fn daemon_vault_mount_roots(
    snapshots: &[crate::mount::MountSnapshot],
) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    for mount in snapshots {
        let crate::mount::MountSource::Vault { site_id } = &mount.config.source else {
            continue;
        };
        let root = match &mount.status {
            crate::mount::MountStatus::MountedAt { path } => path.clone(),
            crate::mount::MountStatus::Mounted { drive }
            | crate::mount::MountStatus::Conflict { drive, .. } => {
                PathBuf::from(format!("{}:\\", drive.get()))
            }
            _ => continue,
        };
        if !out
            .iter()
            .any(|(known_site, known_root)| known_site == site_id && known_root == &root)
        {
            out.push((site_id.clone(), root));
        }
    }
    out
}

/// Every place where vault cleartext appears as files: published vault
/// drives in this process, active vault mounts of a running background worker
/// (queried without starting a stopped worker), and the Linux folder of all
/// vault drives (`$XDG_RUNTIME_DIR/smart-explorer/Tresore`).
pub fn vault_mount_roots() -> Vec<(Option<String>, PathBuf)> {
    let mut roots: Vec<(Option<String>, PathBuf)> = mounts()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .map(|(site, path)| (Some(site.clone()), path.clone()))
        .collect();
    if !hosts_register() {
        if let Ok(Some(snapshots)) = crate::daemon::list_mounts_if_running() {
            for (site, root) in daemon_vault_mount_roots(&snapshots) {
                let candidate = (Some(site), root);
                if !roots.contains(&candidate) {
                    roots.push(candidate);
                }
            }
        }
    }
    if let Some(runtime) = std::env::var_os("XDG_RUNTIME_DIR").filter(|dir| !dir.is_empty()) {
        roots.push((
            None,
            PathBuf::from(runtime)
                .join("smart-explorer")
                .join("Tresore"),
        ));
    }
    roots
}

/// `Some(site)` when `path` lies in a vault drive (`Some(None)`: a vault
/// drive whose site is not known here).
pub fn vault_mount_of(path: &Path) -> Option<Option<String>> {
    vault_mount_in(&vault_mount_roots(), path)
}

/// `vault_mount_of` against one reading of `vault_mount_roots`, for callers
/// that look at many paths: outside the worker a reading asks it over IPC.
pub(in crate::vault::os) fn vault_mount_in(
    roots: &[(Option<String>, PathBuf)],
    path: &Path,
) -> Option<Option<String>> {
    roots
        .iter()
        .filter(|(_, root)| within(path, root))
        .max_by_key(|(site, _)| site.is_some())
        .map(|(site, _)| site.clone())
}

/// Whether a path or location shows vault cleartext: a `vault://` or
/// `vault-store://` location, or a path in a vault drive (K11, K12).
pub fn shows_vault(path: &str) -> bool {
    VaultPlaces::now().shows_vault(path)
}

/// The vault drives of one moment, for checking many paths (a folder index
/// of up to a million paths reads them once).
pub struct VaultPlaces {
    roots: Vec<PathBuf>,
}

impl VaultPlaces {
    pub fn now() -> Self {
        Self {
            roots: vault_mount_roots()
                .into_iter()
                .map(|(_, root)| root)
                .collect(),
        }
    }

    /// `shows_vault` against this reading.
    pub fn shows_vault(&self, path: &str) -> bool {
        crate::vault::core::locator::is_vault_locator(path)
            || self.roots.iter().any(|root| within(Path::new(path), root))
    }

    /// `shows_vault` for an OS path without requiring UTF-8 conversion first.
    pub fn shows_vault_path(&self, path: &Path) -> bool {
        path.to_str()
            .is_some_and(crate::vault::core::locator::is_vault_locator)
            || self.roots.iter().any(|root| within(path, root))
    }
}

fn backends() -> &'static Mutex<HashMap<String, String>> {
    static BACKENDS: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    BACKENDS.get_or_init(Default::default)
}

/// Remembers the site of an opened vault backend (K20: transfer logs seal
/// their fields with its key).
pub fn note_vault_backend(backend: &dyn Backend, site: &str) {
    if backend.scheme() == Scheme::Vault {
        backends()
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(backend.state_identity(), site.to_string());
    }
}

/// `Some(site)` for a vault backend opened here, `Some(None)` for a vault
/// backend of unknown site, `None` for every other backend.
pub fn vault_site_of(backend: &dyn Backend) -> Option<Option<String>> {
    if backend.scheme() != Scheme::Vault {
        return None;
    }
    Some(
        backends()
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&backend.state_identity())
            .cloned(),
    )
}

/// Seals log fields of `site` (K20, K21) in this process or the worker.
pub fn seal_log_fields(site: &str, items: &[&str]) -> Result<Vec<String>, String> {
    ProcessSealing.seal(site, SealPurpose::LogFields, items)
}
