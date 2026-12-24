//! Windows Credential Manager adapter.

use std::borrow::Cow;

use keyring::{Entry, Error};

// The daemon and the shell mutex use the same debug-only parser, so every
// test-facing Windows resource name enforces one namespace contract without
// release code.
#[cfg(debug_assertions)]
use crate::windows_test_namespace as test_namespace;

const KEYRING_SERVICE: &str = "smart_explorer";
#[cfg(debug_assertions)]
const TEST_SERVICE_SEPARATOR: &str = ".test.";

pub(super) fn description() -> &'static str {
    "Windows Credential Manager"
}

/// Credential Manager encrypts with DPAPI itself; there is nothing to port.
pub(super) fn status() -> Option<Result<String, String>> {
    None
}

/// Nothing to port: no earlier version stored plaintext outside the
/// Credential Manager.
pub(super) fn port_store() -> Result<(), String> {
    Ok(())
}

/// Windows has no host data key: the Credential Manager protects the secrets.
pub(super) fn install_host_data_key(_bytes: &[u8]) -> Result<(), String> {
    Ok(())
}

fn entry(account: &str) -> Result<Entry, String> {
    let service = keyring_service_name()?;
    Entry::new(service.as_ref(), account)
        .map_err(|error| format!("Windows-Anmeldeinformationsverwaltung öffnen: {error}"))
}

#[cfg(not(debug_assertions))]
fn keyring_service_name() -> Result<Cow<'static, str>, String> {
    Ok(Cow::Borrowed(KEYRING_SERVICE))
}

#[cfg(debug_assertions)]
fn keyring_service_name() -> Result<Cow<'static, str>, String> {
    let namespace = test_namespace::from_env()?;
    keyring_service_name_for(namespace.as_deref()).map(Cow::Owned)
}

#[cfg(debug_assertions)]
fn keyring_service_name_for(namespace: Option<&str>) -> Result<String, String> {
    test_namespace::qualify(KEYRING_SERVICE, TEST_SERVICE_SEPARATOR, namespace)
}

pub(super) fn set_secret(account: &str, secret: &str) -> Result<(), String> {
    entry(account)?
        .set_password(secret)
        .map_err(|error| format!("Anmeldeinformation speichern: {error}"))
}

pub(super) fn set_secret_outcome(
    account: &str,
    secret: &str,
) -> Result<crate::creds::transaction::CommitOutcome, String> {
    set_secret(account, secret).map(|()| crate::creds::transaction::CommitOutcome::Confirmed)
}

/// Caller (`secret_init`) holds both the in-process mutex and the private file
/// lock `secrets-init.lock`, serializing first-time creation across processes.
pub(super) fn set_secret_if_absent(account: &str, secret: &str) -> Result<bool, String> {
    if account.is_empty() {
        return Err("Anmeldeinformation speichern: Konto darf nicht leer sein".into());
    }
    if matches!(get_secret(account)?, Some(existing) if !existing.is_empty()) {
        return Ok(false);
    }
    set_secret(account, secret)?;
    Ok(true)
}

pub(super) fn get_secret(account: &str) -> Result<Option<String>, String> {
    match entry(account)?.get_password() {
        Ok(secret) => Ok(Some(secret)),
        Err(Error::NoEntry) => Ok(None),
        Err(error) => Err(format!("Anmeldeinformation lesen: {error}")),
    }
}

pub(super) fn delete_secret(account: &str) -> Result<(), String> {
    match entry(account)?.delete_credential() {
        Ok(()) | Err(Error::NoEntry) => Ok(()),
        Err(error) => Err(format!("Anmeldeinformation löschen: {error}")),
    }
}

pub(super) fn delete_secret_outcome(
    account: &str,
) -> Result<crate::creds::transaction::CommitOutcome, String> {
    delete_secret(account).map(|()| crate::creds::transaction::CommitOutcome::Confirmed)
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::keyring_service_name_for;

    #[test]
    fn credential_service_names_are_exact_and_isolated() {
        assert_eq!(keyring_service_name_for(None).unwrap(), "smart_explorer");
        assert_eq!(
            keyring_service_name_for(Some("device_A1")).unwrap(),
            "smart_explorer.test.device_A1"
        );
    }
}
