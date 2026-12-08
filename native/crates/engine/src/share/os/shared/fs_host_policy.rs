//! Share authorization over host facts and held directory objects.
//!
//! Z-H2: what does not change per request is resolved once. The private
//! roots (app data, cache) and their canonical forms are process constants;
//! the unlocked vault drives (E11, plan 2026-11-07: an unlocked vault is
//! never shared, a locked vault container stays an ordinary folder) come and
//! go and are read again for every policy and every handle check;
//! a directory whose ancestor walk proved it outside every private root is
//! remembered by its canonical path *and* physical identity for
//! `VERIFIED_FOR`, so the next request into the same folder pays one
//! `stat` instead of an open and a walk to the volume root. The canonical
//! resolution of every target and its containment in the export root still
//! run per request; a directory that was replaced (other identity), moved
//! (other canonical path) or not seen for `VERIFIED_FOR` is walked again.
use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, Instant},
};

use crate::local_access::DirectoryHandle;
use crate::project::Change;

use super::{
    export_config::ExportAccess,
    fs_guard_hold::Hold,
    fs_host_destructive, fs_local_paths, fs_path_adapter,
    fs_policy::{normalized, private_path, system_write, within},
};
#[cfg(windows)]
#[path = "../windows/vault_identity.rs"]
mod vault_identity;

#[derive(Clone)]
pub(super) struct TargetPolicy {
    pub(super) access: ExportAccess,
    pub(super) allow_system_writes: bool,
    pub(super) local: bool,
    private_roots: Arc<Vec<String>>,
    physical_root: Option<PathBuf>,
}

impl TargetPolicy {
    pub(super) fn new(access: ExportAccess, allow_system_writes: bool, local: bool) -> Self {
        let private_roots = if local {
            with_vault_forms(&private_root_forms())
        } else {
            private_root_forms()
        };
        Self {
            access,
            allow_system_writes,
            local,
            private_roots,
            physical_root: None,
        }
    }

    pub(super) fn with_root(mut self, root: &str) -> Self {
        if self.local {
            self.physical_root = Some(fs_local_paths::to_os_path(root));
        }
        self
    }

    fn app_private(&self, path: &str) -> bool {
        let path = normalized(path);
        self.private_roots.iter().any(|root| within(&path, root))
    }

    pub(super) fn visible(&self, path: &str, link: bool) -> bool {
        if private_path(path) || (self.local && self.app_private(path)) {
            return false;
        }
        !link || self.read(path).is_ok()
    }

    pub(super) fn read(&self, path: &str) -> io::Result<()> {
        if private_path(path) {
            return Err(denied());
        }
        if self.local {
            if self.app_private(path) {
                return Err(denied());
            }
            if let Some(effective) = effective(path) {
                if self
                    .physical_root
                    .as_ref()
                    .is_some_and(|root| !fs_path_adapter::policy_contains(root, &effective))
                {
                    return Err(denied());
                }
                if self.app_private(&effective.to_string_lossy())
                    || private_path(&effective.to_string_lossy())
                {
                    return Err(denied());
                }
                let mut directory = effective.as_path();
                while !directory.is_dir() {
                    directory = directory.parent().ok_or_else(denied)?;
                }
                ensure_directory_allowed(directory)?;
            }
        }
        Ok(())
    }

    pub(super) fn destructive(&self, path: &str) -> io::Result<Hold> {
        self.destructive_observed(path, &|| Ok(()))
    }

    /// `destructive`, reporting every entry the protection walk below a
    /// local folder visits to `visit` (a count, a cancel check); its error
    /// ends the walk. Non-local targets have no walk. Project Sync's gate
    /// checks the path as a tree (a folder that contains a work folder).
    pub(super) fn destructive_observed(
        &self,
        path: &str,
        visit: &dyn Fn() -> io::Result<()>,
    ) -> io::Result<Hold> {
        let hold = self.checked(path, Change::Tree)?;
        if self.local {
            let effective = effective(path)
                .map(|path| path.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.to_owned());
            let candidate = normalized(&effective);
            if self
                .private_roots
                .iter()
                .any(|root| within(root, &candidate))
            {
                return Err(denied());
            }
            if Path::new(path).is_dir() {
                fs_host_destructive::check(self, path, visit)?;
            }
        }
        Ok(hold)
    }

    /// The checks of a write, then for a local export Project Sync's gate
    /// (plan C4 „Schutz im Share-Host“): the holder keeps the touched
    /// projects' host locks shared until it drops.
    pub(super) fn write(&self, path: &str) -> io::Result<Hold> {
        self.checked(path, Change::Entry)
    }

    fn checked(&self, path: &str, change: Change) -> io::Result<Hold> {
        self.write_ungated(path)?;
        if !self.local {
            return Ok(None);
        }
        gate(path, change)
    }

    /// The checks of a write without Project Sync's gate: capability
    /// queries report no reduction while a project is frozen (B7-02 (d)).
    pub(super) fn write_ungated(&self, path: &str) -> io::Result<()> {
        self.read(path)?;
        if !self.access.allows_write() {
            return Err(io::Error::new(
                io::ErrorKind::ReadOnlyFilesystem,
                "Freigabe ist nur lesbar",
            ));
        }
        if self.local && !self.allow_system_writes {
            if system_write(path) {
                return Err(denied());
            }
            if let Some(effective) = effective(path) {
                if system_write(&effective.to_string_lossy()) {
                    return Err(denied());
                }
            }
        }
        Ok(())
    }
}

/// Project Sync's gate for another device's `change` of the local `path`,
/// compared by its effective target (plan C4 „Schutz im Share-Host“); also
/// every block of a ranged upload (B7-02 (b)).
pub(super) fn gate(path: &str, change: Change) -> io::Result<Hold> {
    crate::project::host_gate::check_remote_change(path, effective(path).as_deref(), change)
}

/// The physical identity of the existing folder `path` (volume and file ID)
/// as text; `None` for a file or a path that cannot be read. Project Sync's
/// host gate compares folders by it (B7-03).
pub(crate) fn directory_key(path: &Path) -> Option<String> {
    fs_path_adapter::directory_identity(path).map(|identity| format!("{identity:?}"))
}

fn effective(path: &str) -> Option<PathBuf> {
    // New stages/files still need the effective target of an existing parent.
    let mut missing = Vec::new();
    let mut parent = Path::new(path);
    loop {
        if let Ok(mut resolved) = std::fs::canonicalize(parent) {
            for name in missing.into_iter().rev() {
                resolved.push(name);
            }
            return Some(resolved);
        }
        missing.push(parent.file_name()?.to_owned());
        parent = parent.parent()?;
    }
}

/// The app's private roots: process constants (the data home and the host
/// configuration are fixed for the life of the process).
fn private_roots() -> &'static [PathBuf] {
    static ROOTS: OnceLock<Vec<PathBuf>> = OnceLock::new();
    ROOTS.get_or_init(|| {
        let mut roots = vec![crate::support_dirs::app_data_dir()];
        if let Some(host) = crate::support_dirs::host() {
            roots.push(host.cache_dir.clone());
        }
        roots
    })
}

/// The normalized spellings of the private roots, as given and canonical.
/// Kept once every root resolved; a root that does not exist yet (no
/// canonical form) is asked again next time, as before.
fn private_root_forms() -> Arc<Vec<String>> {
    static FORMS: OnceLock<Arc<Vec<String>>> = OnceLock::new();
    if let Some(forms) = FORMS.get() {
        return forms.clone();
    }
    let mut complete = true;
    let forms: Vec<String> = private_roots()
        .iter()
        .flat_map(|root| {
            let mut forms = vec![normalized(&root.to_string_lossy())];
            match std::fs::canonicalize(root) {
                Ok(real) => forms.push(normalized(&real.to_string_lossy())),
                Err(_) => complete = false,
            }
            forms
        })
        .collect();
    let forms = Arc::new(forms);
    if complete {
        let _ = FORMS.set(forms.clone());
    }
    forms
}

/// The places where an unlocked vault drive shows cleartext now
/// (`crate::vault::vault_mount_roots`, read at every call: drives are
/// mounted and unmounted while the host runs). A locked vault container is
/// an ordinary encrypted folder and is not among them.
pub(in crate::share) fn vault_roots() -> Vec<PathBuf> {
    crate::vault::vault_mount_roots()
        .into_iter()
        .map(|(_, root)| root)
        .collect()
}

/// Whether `path` (a local host path, any spelling) lies in an unlocked
/// vault drive, compared as given and canonical like the private roots.
/// The spelling check comes first; where it does not decide, the identity of
/// the object decides (Windows, E35).
pub(in crate::share) fn in_vault_drive(path: &str) -> bool {
    let forms = with_vault_forms(&Arc::new(Vec::new()));
    if forms.is_empty() {
        return false;
    }
    let mut candidates = vec![normalized(path)];
    if let Some(effective) = effective(path) {
        candidates.push(normalized(&effective.to_string_lossy()));
    }
    candidates
        .iter()
        .any(|candidate| forms.iter().any(|root| within(candidate, root)))
        || identity_in_vault(Path::new(path))
}

/// Whether the object `path` names lies in an unlocked vault drive by identity
/// (volume and file ID of its nearest existing folder, E35). Platforms without
/// this check decide by the spelling check of `in_vault_drive` alone.
#[cfg(windows)]
pub(in crate::share) fn identity_in_vault(path: &Path) -> bool {
    vault_identity::in_vault_identity(path, &vault_roots())
}

#[cfg(not(windows))]
pub(in crate::share) fn identity_in_vault(_path: &Path) -> bool {
    false
}

/// `constant` plus the normalized spellings (as given and canonical) of the
/// vault drives mounted now.
fn with_vault_forms(constant: &Arc<Vec<String>>) -> Arc<Vec<String>> {
    let vaults = vault_roots();
    if vaults.is_empty() {
        return constant.clone();
    }
    let mut forms = constant.as_ref().clone();
    for root in vaults {
        forms.push(normalized(&root.to_string_lossy()));
        if let Ok(real) = std::fs::canonicalize(&root) {
            forms.push(normalized(&real.to_string_lossy()));
        }
    }
    Arc::new(forms)
}

pub(super) fn ensure_handle_allowed(handle: &DirectoryHandle) -> io::Result<()> {
    let mut roots = private_roots().to_vec();
    // Only drives this process can reach: one it cannot stat (another
    // user's FUSE mount, an ended drive) shows it nothing, and a failed
    // open must not turn every ordinary request into an error.
    roots.extend(
        vault_roots()
            .into_iter()
            .filter(|root| std::fs::metadata(root).is_ok()),
    );
    if handle.is_within_any(&roots)? {
        Err(denied())
    } else {
        Ok(())
    }
}

/// How long a directory proven outside every private root stays proven
/// while it keeps its canonical path and identity.
const VERIFIED_FOR: Duration = Duration::from_secs(5);
/// Directories remembered at most; older entries go first.
const VERIFIED_MAX: usize = 4096;

struct Verified {
    identity: fs_path_adapter::DirectoryIdentity,
    at: Instant,
}

fn verified() -> &'static Mutex<HashMap<PathBuf, Verified>> {
    static VERIFIED: OnceLock<Mutex<HashMap<PathBuf, Verified>>> = OnceLock::new();
    VERIFIED.get_or_init(|| Mutex::new(HashMap::new()))
}

/// `ensure_handle_allowed` for the existing canonical `directory`. The walk
/// is skipped only when the same path named the same physical directory
/// when it was last proven, less than `VERIFIED_FOR` ago; a directory whose
/// identity cannot be read is always walked.
fn ensure_directory_allowed(directory: &Path) -> io::Result<()> {
    let before = fs_path_adapter::directory_identity(directory);
    if let Some(identity) = before {
        if recently_verified(directory, identity) {
            return Ok(());
        }
    }
    ensure_handle_allowed(&DirectoryHandle::open_root(directory)?)?;
    // Only an object that kept its identity across the walk is remembered.
    if let Some(identity) = before {
        if fs_path_adapter::directory_identity(directory) == Some(identity) {
            remember_verified(directory, identity);
        }
    }
    Ok(())
}

fn recently_verified(directory: &Path, identity: fs_path_adapter::DirectoryIdentity) -> bool {
    // A poisoned table proves nothing: the walk runs.
    verified().lock().ok().is_some_and(|table| {
        table
            .get(directory)
            .is_some_and(|entry| entry.identity == identity && entry.at.elapsed() < VERIFIED_FOR)
    })
}

fn remember_verified(directory: &Path, identity: fs_path_adapter::DirectoryIdentity) {
    let Ok(mut table) = verified().lock() else {
        return;
    };
    if table.len() >= VERIFIED_MAX {
        table.retain(|_, entry| entry.at.elapsed() < VERIFIED_FOR);
        if table.len() >= VERIFIED_MAX {
            table.clear();
        }
    }
    table.insert(
        directory.to_path_buf(),
        Verified {
            identity,
            at: Instant::now(),
        },
    );
}

/// Forgets every proven directory (tests that rearrange folders).
#[cfg(any(test, feature = "test-support"))]
pub(super) fn forget_verified_directories() {
    if let Ok(mut table) = verified().lock() {
        table.clear();
    }
}

pub(super) fn denied() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "Pfad ist nicht freigegeben",
    )
}

#[cfg(test)]
#[path = "fs_vault_task_tests.rs"]
mod task_tests;
