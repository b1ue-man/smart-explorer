//! What se keeps about places inside vaults, and where vault cleartext
//! appears on this device (vault plan C4, VLT-M6):
//!
//! - K13/K14: favourites, recent places and folder sort settings inside a
//!   vault are stored globally only as the vault root `vault://<site-id>/`;
//!   the places inside are sealed with the purpose key `local-store` in
//!   `<AD>/vaults/<site-id>.local` and come back only while the vault is
//!   unlocked. A place that cannot be sealed now (vault locked, no worker)
//!   is never written in cleartext; the sealed list stored before stays.
//! - K09/K11/K21: the folders and drive roots where vault drives appear,
//!   published by the drive layer, and the fixed Linux folder of vault
//!   drives (`$XDG_RUNTIME_DIR/smart-explorer/Tresore`, S2 C2) as a whole.
//! - K20: the site of an opened vault backend by its state identity.
use std::collections::HashMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::vault::core::klartext_policy::{root_place, root_site, split_place};
use crate::vault::core::locator::{is_site_id, vault_location};
use crate::vault::core::sealed::SealPurpose;

use super::registry_store::{RegistryStore, VAULTS_DIR};
use super::session::{hosts_register, register};

#[path = "local_store_mounts.rs"]
mod mounts;
pub(in crate::vault::os) use mounts::{daemon_vault_mount_roots, vault_mount_in};
pub use mounts::{
    note_vault_backend, publish_vault_mount, seal_log_fields, shows_vault, vault_mount_of,
    vault_mount_roots, vault_site_of, withdraw_vault_mount, VaultPlaces,
};

/// Read limit of one `<site-id>.local`.
const MAX_LOCAL_BYTES: u64 = 16 * 1024 * 1024;

/// Seals and unseals texts of a site's purpose key.
pub trait SiteSealing: Send + Sync {
    fn seal(&self, site: &str, purpose: SealPurpose, items: &[&str])
        -> Result<Vec<String>, String>;
    fn unseal(
        &self,
        site: &str,
        purpose: SealPurpose,
        items: &[String],
    ) -> Result<Vec<String>, String>;
}

/// The register of this process when it holds the keys (worker, Android
/// app), else the worker over IPC (`Vault::Seal`, `Vault::Unseal`).
pub struct ProcessSealing;

fn wire(purpose: SealPurpose) -> Result<crate::daemon::SealPurposeWire, String> {
    match purpose {
        SealPurpose::LocalStore => Ok(crate::daemon::SealPurposeWire::LocalStore),
        SealPurpose::LogFields => Ok(crate::daemon::SealPurposeWire::LogFields),
        SealPurpose::TransferJob => Ok(crate::daemon::SealPurposeWire::TransferJob),
        SealPurpose::TransferAlias => Ok(crate::daemon::SealPurposeWire::TransferAlias),
        SealPurpose::SpoolWrap => Err("spool-wrap versiegelt keine Texte".into()),
    }
}

impl SiteSealing for ProcessSealing {
    fn seal(
        &self,
        site: &str,
        purpose: SealPurpose,
        items: &[&str],
    ) -> Result<Vec<String>, String> {
        if hosts_register() {
            return register()
                .seal_texts(site, purpose, items)
                .map_err(|error| error.to_string());
        }
        crate::daemon::seal_vault_items(site, wire(purpose)?, items).map_err(|error| error.message)
    }

    fn unseal(
        &self,
        site: &str,
        purpose: SealPurpose,
        items: &[String],
    ) -> Result<Vec<String>, String> {
        if hosts_register() {
            return register()
                .unseal_texts(site, purpose, items)
                .map(|texts| texts.iter().map(|text| text.as_str().to_string()).collect())
                .map_err(|error| error.to_string());
        }
        crate::daemon::unseal_vault_items(site, wire(purpose)?, items)
            .map(|texts| texts.iter().map(|text| text.expose().to_string()).collect())
            .map_err(|error| error.message)
    }
}

/// A list of places kept per vault.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceList {
    Favorites,
    Recent,
}

/// `<site-id>.local`: sealed paths inside the vault.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Stored {
    #[serde(default)]
    favorites: Vec<String>,
    #[serde(default)]
    recent: Vec<String>,
    #[serde(default)]
    dir_sort: Vec<(String, bool)>,
}

/// The sealed place lists of the vault sites.
pub struct LocalStore {
    dir: PathBuf,
}

impl LocalStore {
    /// `<AD>/vaults`.
    pub fn open_default() -> Self {
        Self::at(crate::support_dirs::app_data_dir().join(VAULTS_DIR))
    }

    pub fn at(dir: PathBuf) -> Self {
        Self { dir }
    }

    pub fn path(&self, site: &str) -> PathBuf {
        self.dir.join(format!("{site}.local"))
    }

    fn read(&self, site: &str) -> Stored {
        crate::support_dirs::read_private_text(&self.path(site), MAX_LOCAL_BYTES)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    fn write(&self, site: &str, stored: &Stored) -> Result<(), String> {
        let text = serde_json::to_string(stored).map_err(|error| error.to_string())?;
        crate::support_dirs::write_private_atomic(&self.path(site), text.as_bytes())
            .map_err(|error| format!("Tresor-Ortsdaten schreiben: {error}"))
    }

    /// The places of `list` inside `site` (cleartext paths, `/` = root).
    pub fn places(
        &self,
        sealing: &dyn SiteSealing,
        site: &str,
        list: PlaceList,
    ) -> Result<Vec<String>, String> {
        if !is_site_id(site) {
            return Err("Tresorort-ID erwartet".into());
        }
        let stored = self.read(site);
        let sealed = match list {
            PlaceList::Favorites => &stored.favorites,
            PlaceList::Recent => &stored.recent,
        };
        if sealed.is_empty() {
            return Ok(Vec::new());
        }
        sealing.unseal(site, SealPurpose::LocalStore, sealed)
    }

    /// Replaces the places of `list` inside `site`; nothing is written when
    /// they cannot be sealed.
    pub fn set_places(
        &self,
        sealing: &dyn SiteSealing,
        site: &str,
        list: PlaceList,
        places: &[String],
    ) -> Result<(), String> {
        if !is_site_id(site) {
            return Err("Tresorort-ID erwartet".into());
        }
        let items: Vec<&str> = places.iter().map(String::as_str).collect();
        let sealed = sealing.seal(site, SealPurpose::LocalStore, &items)?;
        let mut stored = self.read(site);
        match list {
            PlaceList::Favorites => stored.favorites = sealed,
            PlaceList::Recent => stored.recent = sealed,
        }
        self.write(site, &stored)
    }

    /// The folder sort settings inside `site`.
    pub fn dir_sort(
        &self,
        sealing: &dyn SiteSealing,
        site: &str,
    ) -> Result<Vec<(String, bool)>, String> {
        let stored = self.read(site);
        let sealed: Vec<String> = stored
            .dir_sort
            .iter()
            .map(|(path, _)| path.clone())
            .collect();
        if sealed.is_empty() {
            return Ok(Vec::new());
        }
        let paths = sealing.unseal(site, SealPurpose::LocalStore, &sealed)?;
        Ok(paths
            .into_iter()
            .zip(stored.dir_sort.iter().map(|(_, first)| *first))
            .collect())
    }

    fn set_dir_sort(
        &self,
        sealing: &dyn SiteSealing,
        site: &str,
        entries: &[(String, bool)],
    ) -> Result<(), String> {
        let items: Vec<&str> = entries.iter().map(|(path, _)| path.as_str()).collect();
        let sealed = sealing.seal(site, SealPurpose::LocalStore, &items)?;
        let mut stored = self.read(site);
        stored.dir_sort = sealed
            .into_iter()
            .zip(entries.iter().map(|(_, first)| *first))
            .collect();
        self.write(site, &stored)
    }

    /// Sites with a `.local` file.
    fn sites(&self) -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        entries
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                name.strip_suffix(".local")
                    .filter(|site| is_site_id(site))
                    .map(str::to_string)
            })
            .collect()
    }
}

/// The site ID behind `site` as written (ID, ID prefix or label).
fn site_id(site: &str) -> Option<String> {
    if is_site_id(site) {
        return Some(site.to_string());
    }
    RegistryStore::open_default()
        .resolve(site)
        .ok()
        .map(|record| record.id)
}

/// The global form of `places` (K13, K14): a place inside a vault becomes
/// the vault root (once, where its first place stood); the places inside
/// are stored sealed per site.
pub fn store_places(
    store: &LocalStore,
    sealing: &dyn SiteSealing,
    list: PlaceList,
    places: &[String],
) -> Vec<String> {
    let mut global: Vec<String> = Vec::with_capacity(places.len());
    let mut inside: Vec<(String, Vec<String>)> = Vec::new();
    for place in places {
        let Some((written, path)) = split_place(place) else {
            // Every other place stays exactly as it was.
            global.push(place.clone());
            continue;
        };
        let Some(site) = site_id(&written) else {
            let root = root_place(&written);
            if !global.contains(&root) {
                global.push(root);
            }
            continue;
        };
        let root = root_place(&site);
        if !global.contains(&root) {
            global.push(root);
        }
        match inside.iter_mut().find(|(known, _)| *known == site) {
            Some((_, paths)) if !paths.contains(&path) => paths.push(path),
            Some(_) => {}
            None => inside.push((site, vec![path])),
        }
    }
    for (site, paths) in inside {
        // A vault that cannot seal now keeps its stored list.
        let _ = store.set_places(sealing, &site, list, &paths);
    }
    global
}

/// The places for display: each vault root of `global` is replaced by the
/// places stored inside it while the vault is unlocked; locked, it stays.
pub fn expand_places(
    store: &LocalStore,
    sealing: &dyn SiteSealing,
    list: PlaceList,
    global: &[String],
) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(global.len());
    for place in global {
        if split_place(place).is_none() {
            out.push(place.clone());
            continue;
        }
        let inside = root_site(place).and_then(|site| {
            store
                .places(sealing, &site, list)
                .ok()
                .filter(|paths| !paths.is_empty())
                .map(|paths| (site, paths))
        });
        let expanded = match inside {
            Some((site, paths)) => paths
                .iter()
                .map(|path| vault_location(&site, path))
                .collect(),
            None => vec![place.clone()],
        };
        for place in expanded {
            if !out.contains(&place) {
                out.push(place);
            }
        }
    }
    out
}

/// The global folder sort settings: keys inside a vault are stored sealed
/// per site, vault roots and every other key stay.
pub fn store_dir_sort(
    store: &LocalStore,
    sealing: &dyn SiteSealing,
    map: &HashMap<String, bool>,
) -> HashMap<String, bool> {
    let mut global = HashMap::new();
    let mut inside: HashMap<String, Vec<(String, bool)>> = HashMap::new();
    for (key, first) in map {
        match split_place(key).and_then(|(written, path)| Some((site_id(&written)?, path))) {
            Some((site, path)) if path != "/" => {
                inside.entry(site).or_default().push((path, *first))
            }
            Some((site, _)) => {
                global.insert(root_place(&site), *first);
            }
            None if split_place(key).is_some() => {}
            None => {
                global.insert(key.clone(), *first);
            }
        }
    }
    for (site, mut entries) in inside {
        entries.sort();
        let _ = store.set_dir_sort(sealing, &site, &entries);
    }
    global
}

/// `global` plus the sort settings inside every vault that unseals now.
pub fn expand_dir_sort(
    store: &LocalStore,
    sealing: &dyn SiteSealing,
    global: HashMap<String, bool>,
) -> HashMap<String, bool> {
    let mut map = global;
    for site in store.sites() {
        if let Ok(entries) = store.dir_sort(sealing, &site) {
            for (path, first) in entries {
                map.insert(vault_location(&site, &path), first);
            }
        }
    }
    map
}

#[cfg(test)]
#[path = "local_store_tests.rs"]
mod tests;
