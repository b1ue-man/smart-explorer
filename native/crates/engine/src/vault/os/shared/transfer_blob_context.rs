//! Scope and live-session authority for persisted transfer names.
use super::local_store::{daemon_vault_mount_roots, vault_mount_in};
use super::{hosts_register, mount_policy, register, vault_mount_roots, RegistryStore};
use crate::transfer::ports::RecordContext;
use crate::vault::{vault_locked, RootBinding, VaultLocator, VaultStoreLocator};
use std::{
    cell::OnceCell,
    collections::BTreeSet,
    io,
    path::{Path, PathBuf},
};

/// The vault scope of persisted transfer names as callers hold it: the
/// opaque `transfer::RecordContext` (D13: the transfer layer keeps it without
/// naming `vault`), carrying a `BlobScope`. A context with any other content
/// is refused by every function here.
pub type TransferBlobContext = RecordContext;

/// Never serialized and only redacted in Debug: bindings may contain names.
#[derive(Clone)]
pub(super) struct BlobScope {
    pub(super) bindings: Vec<RootBinding>,
    records: Vec<String>,
    epochs: Vec<u64>,
}
impl std::fmt::Debug for BlobScope {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("TransferBlobContext(..)")
    }
}

/// The scope inside `context`; refused when the vault did not create it.
pub(super) fn scope_of(context: &TransferBlobContext) -> io::Result<&BlobScope> {
    context.scope::<BlobScope>().ok_or_else(invalid)
}

pub fn transfer_blob_context(locations: &[&str]) -> io::Result<Option<TransferBlobContext>> {
    let drives = VaultDrives::default();
    let mut named = BTreeSet::new();
    for location in locations {
        let site = if let Ok(locator) = VaultLocator::parse(location) {
            Some(locator.site)
        } else if let Ok(locator) = VaultStoreLocator::parse(location) {
            Some(locator.site)
        } else if crate::vault::is_vault_locator(location) {
            return Err(invalid());
        } else if !location.contains("://") {
            drives.site_of(Path::new(location))?
        } else {
            None
        };
        named.extend(site);
    }
    let mut sites = Vec::with_capacity(named.len());
    for site in named {
        let record = RegistryStore::open_default()
            .resolve(&site)
            .map_err(|_| invalid())?;
        sites.push(record.id);
    }
    sites.sort();
    sites.dedup();
    if sites.is_empty() {
        return Ok(None);
    }
    context_for_sites(&sites).map(|scope| Some(RecordContext::new(scope)))
}

pub(super) fn context_for_sites(sites: &[String]) -> io::Result<BlobScope> {
    if sites.is_empty() || sites.windows(2).any(|pair| pair[0] >= pair[1]) {
        return Err(invalid());
    }
    let mut context = BlobScope {
        bindings: Vec::new(),
        records: Vec::new(),
        epochs: Vec::new(),
    };
    for site in sites {
        if !crate::vault::is_site_id(site) {
            return Err(invalid());
        }
        let epoch = session_epoch(site)?;
        let record = RegistryStore::open_default()
            .resolve(site)
            .map_err(|_| invalid())?;
        let binding = mount_policy(site).map_err(|_| invalid())?.binding;
        if binding.site != record.id
            || binding.vault != record.vault_id
            || binding.location != record.location
        {
            return Err(invalid());
        }
        context.bindings.push(binding);
        context.records.push(record.serialize());
        context.epochs.push(epoch);
    }
    validate_records(&context)?;
    Ok(context)
}

/// Local-only cache guard: no provider resolution and no IPC. Outside the
/// register host there is no synchronous local proof, so hide cached names.
/// Consumers must clear plaintext on Err, and also on register lock events.
/// Full open validates current provider/account/root identity separately.
pub fn check_transfer_blob_context(context: &TransferBlobContext) -> io::Result<()> {
    let context = scope_of(context)?;
    validate_records(context)?;
    for (binding, expected) in context.bindings.iter().zip(&context.epochs) {
        if !hosts_register() {
            return Err(vault_locked(&binding.site));
        }
        let (session, epoch) = register()
            .session(&binding.site)
            .ok_or_else(|| vault_locked(&binding.site))?;
        if epoch != *expected || session.config().jti != binding.vault {
            return Err(vault_locked(&binding.site));
        }
    }
    Ok(())
}

/// Persisting an already captured job must remain possible during provider
/// outage. This checks only local records and session epochs; it never rebinds.
pub fn check_transfer_blob_context_live(context: &TransferBlobContext) -> io::Result<()> {
    validate_context(scope_of(context)?)
}
/// `check_transfer_blob_context_live` on the scope itself.
pub(super) fn validate_context(context: &BlobScope) -> io::Result<()> {
    validate_records(context)?;
    for (binding, expected) in context.bindings.iter().zip(&context.epochs) {
        if hosts_register() {
            let (session, _) = register()
                .session(&binding.site)
                .ok_or_else(|| vault_locked(&binding.site))?;
            if session.config().jti != binding.vault {
                return Err(vault_locked(&binding.site));
            }
        }
        if session_epoch(&binding.site)? != *expected {
            return Err(vault_locked(&binding.site));
        }
    }
    Ok(())
}
fn validate_records(context: &BlobScope) -> io::Result<()> {
    for (binding, expected) in context.bindings.iter().zip(&context.records) {
        let record = RegistryStore::open_default()
            .resolve(&binding.site)
            .map_err(|_| invalid())?;
        if record.serialize() != *expected {
            return Err(invalid());
        }
    }
    Ok(())
}
fn session_epoch(site: &str) -> io::Result<u64> {
    if hosts_register() {
        return register()
            .session(site)
            .map(|(_, epoch)| epoch)
            .ok_or_else(|| vault_locked(site));
    }
    let status = crate::daemon::vault_status()
        .map_err(|_| vault_locked(site))?
        .ok_or_else(|| vault_locked(site))?;
    status
        .sites
        .iter()
        .find(|entry| entry.site == site && entry.state == "unlocked")
        .and_then(|entry| entry.epoch)
        .ok_or_else(|| vault_locked(site))
}

/// The vault drives while one scope is built, read at most once however many
/// local paths the scope names. A reading outside the register's process asks
/// the worker over IPC; one reading per path held up a transfer of many
/// single files before its first byte (2026-12-30).
#[derive(Default)]
struct VaultDrives {
    known: OnceCell<Vec<(Option<String>, PathBuf)>>,
    worker: OnceCell<Vec<(String, PathBuf)>>,
}

impl VaultDrives {
    /// The site whose drive holds `path`; refused when it cannot be told.
    fn site_of(&self, path: &Path) -> io::Result<Option<String>> {
        let known = vault_mount_in(self.known.get_or_init(vault_mount_roots), path);
        if let Some(Some(site)) = known {
            return Ok(Some(site));
        }
        let mut candidates: Vec<&String> = self
            .worker()?
            .iter()
            .filter(|(_, root)| crate::vault::core::klartext_policy::within(path, root))
            .map(|(site, _)| site)
            .collect();
        candidates.sort();
        candidates.dedup();
        match candidates.as_slice() {
            [] if known.is_none() => Ok(None),
            [site] => Ok(Some((*site).clone())),
            _ => Err(invalid()),
        }
    }

    /// Desktop clients need the worker's active mappings too. Do not start a
    /// worker merely to classify an ordinary local transfer. A process that
    /// hosts the register itself (the worker, the Android app) already knows
    /// its mappings; asking a worker IPC there fails on Android (no drive
    /// mounts) and refused every local transfer target.
    fn worker(&self) -> io::Result<&[(String, PathBuf)]> {
        if let Some(roots) = self.worker.get() {
            return Ok(roots);
        }
        let running = !hosts_register()
            && crate::daemon::vault_status()
                .map_err(|_| invalid())?
                .is_some();
        let roots = if running {
            let mounts = crate::daemon::list_mounts_if_running()
                .map_err(|_| invalid())?
                .unwrap_or_default();
            daemon_vault_mount_roots(&mounts)
        } else {
            Vec::new()
        };
        Ok(self.worker.get_or_init(|| roots))
    }
}

pub(super) fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "Tresorbindung der Transfermetadaten ist nicht bestätigt",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_file_paths_share_one_reading_of_the_vault_drives() {
        let site = |digit: &str| digit.repeat(32);
        let root = |name: &str| std::env::temp_dir().join(format!("se-drives-{name}"));
        // Both readings are there already: a path that asked again would see
        // the real drives of this process, which hold none of these folders.
        let drives = VaultDrives::default();
        drives
            .known
            .set(vec![(Some(site("a")), root("a")), (None, root("unknown"))])
            .unwrap();
        drives
            .worker
            .set(vec![
                (site("b"), root("b")),
                (site("c"), root("both")),
                (site("d"), root("both")),
            ])
            .unwrap();
        for index in 0..3 {
            let file = format!("IMG_{index}.JPG");
            let of = |name: &str| drives.site_of(&root(name).join(&file));
            assert_eq!(of("a").unwrap(), Some(site("a")));
            assert_eq!(of("b").unwrap(), Some(site("b")));
            assert_eq!(of("plain").unwrap(), None);
            // A vault drive of unknown or ambiguous site is refused.
            assert!(of("unknown").is_err());
            assert!(of("both").is_err());
        }
    }
}
