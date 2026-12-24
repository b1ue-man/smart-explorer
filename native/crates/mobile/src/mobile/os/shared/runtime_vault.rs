//! Vault-site resolution and in-memory cleartext eviction across runtime
//! registries on vault lock (`R2-4-003`).
use super::Runtime;
use crate::mobile::location::Loc;

pub(super) fn purge_vault_site(rt: &Runtime, site: &str) {
    if site.is_empty() {
        return;
    }
    let vault_prefix = crate::vault::vault_location(site, "")
        .trim_end_matches('/')
        .to_string();
    rt.drop_backends(&|key| key == vault_prefix || key.starts_with(&format!("{vault_prefix}/")));
    let mut task_ids = rt.inner.scans.purge_vault_site(site);
    task_ids.extend(rt.inner.content.purge_vault_site(site));
    rt.inner.texts.purge_vault_site(site);
    task_ids.extend(crate::mobile::domains::purge_domain_vault_site(site));
    if !task_ids.is_empty() {
        rt.inner.hub.with(|state| {
            for id in &task_ids {
                state.tasks.cancel(id);
            }
        });
    }
}

/// Canonical vault site ID of `loc` (`None` for non-vault locations).
pub(crate) fn canonical_vault_site(loc: &Loc) -> Option<String> {
    if !loc.is_vault() {
        return None;
    }
    let raw = loc.prefix.split_once("://").map(|(_, site)| site)?;
    if crate::vault::is_site_id(raw) {
        return Some(raw.to_string());
    }
    Some(
        crate::vault::RegistryStore::open_default()
            .resolve(raw)
            .map(|record| record.id)
            .unwrap_or_else(|_| raw.to_string()),
    )
}

pub(crate) fn location_matches_vault_site(
    stored_site: Option<&str>,
    loc: Option<&Loc>,
    site: &str,
) -> bool {
    if stored_site == Some(site) {
        return true;
    }
    loc.filter(|l| l.is_vault())
        .and_then(|l| l.prefix.split_once("://").map(|(_, raw)| raw))
        .is_some_and(|raw| raw == site)
}
