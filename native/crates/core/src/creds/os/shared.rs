//! Credential + saved-connection store for remote backends.
//!
//! Two parts, deliberately separated:
//!  * **Secrets** (passwords / key passphrases) → the platform credential
//!    backend. Windows uses Credential Manager; Linux and Android use bounded,
//!    owner-protected files sealed with a protected data key, so headless
//!    sessions do not depend on D-Bus (`key_protector.rs`).
//!  * **Connection metadata** (protocol / host / port / user / auth kind / key
//!    path / root / label — NO secret) → a plain TSV file in appdata, so the
//!    saved-connection list survives restarts.
#![allow(dead_code)] // staged: consumed by the connect-UI step.

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use super::core::{parse, serialize, SavedConnection};
use super::{secure_store, transaction};

#[path = "secret_init.rs"]
mod secret_init;
pub use secret_init::{get_or_init_secret_untracked, set_secret_if_absent_untracked};

static STORE_WRITE_LOCK: Mutex<()> = Mutex::new(());
const MAX_CONNECTION_BYTES: u64 = 1024 * 1024;
const STORE_LOCK_FILE: &str = "connections.lock";

struct StoreWriteGuard {
    _process_guard: MutexGuard<'static, ()>,
    _file_guard: File,
}

fn app_data_dir() -> PathBuf {
    crate::support_dirs::app_data_dir()
}

fn connections_path() -> PathBuf {
    app_data_dir().join("connections.txt")
}

// ── secrets (platform credential backend) ───────────────────────────────────

/// Atomically persist metadata in a credential record without announcing a new
/// usable credential. Write-once accounts (`replace:journal:key`) are guarded
/// against concurrent first-time initialization overwrites (`R1-1-001`).
/// Callers must use `set_secret` for changed grants, tokens, client binding,
/// disconnects and successful authentication evidence.
pub fn set_secret_untracked(account: &str, secret: &str) -> Result<(), String> {
    if secret_init::is_write_once_account(account) {
        return secret_init::set_secret_if_absent_untracked(account, secret).map(|_| ());
    }
    secure_store::set_secret(account, secret)
}

pub fn set_secret(account: &str, secret: &str) -> Result<(), String> {
    secure_store::set_secret(account, secret)?;
    mark_credentials_changed();
    Ok(())
}

fn set_secret_outcome(account: &str, secret: &str) -> Result<transaction::CommitOutcome, String> {
    let outcome = secure_store::set_secret_outcome(account, secret)?;
    mark_credentials_changed();
    Ok(outcome)
}

fn credentials_revision_path() -> PathBuf {
    app_data_dir().join("creds-revision")
}

/// Records that a credential was stored (new login, new password, rotated
/// token). Sync jobs that wait for the user after a login failure retry
/// once when this is newer than their failed attempt. Best effort: the
/// credential itself is already stored.
fn mark_credentials_changed() {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0);
    let _ = std::fs::write(credentials_revision_path(), now.to_string());
}

/// Unix seconds of the last credential change this installation recorded.
pub fn credentials_revision() -> Option<i64> {
    std::fs::read_to_string(credentials_revision_path())
        .ok()
        .and_then(|text| text.trim().parse().ok())
}

pub fn get_secret_checked(account: &str) -> Result<Option<String>, String> {
    secure_store::get_secret(account)
}

/// Compatibility helper for read paths that already treat a missing or
/// inaccessible credential as unavailable. Mutating flows use the checked API.
pub fn get_secret(account: &str) -> Option<String> {
    get_secret_checked(account).ok().flatten()
}

pub fn delete_secret_checked(account: &str) -> Result<(), String> {
    secure_store::delete_secret(account)
}

fn delete_secret_outcome(account: &str) -> Result<transaction::CommitOutcome, String> {
    secure_store::delete_secret_outcome(account)
}

/// Compatibility helper for non-critical cleanup. Removal and disconnect
/// flows use `delete_secret_checked` so they cannot report false success.
pub fn delete_secret(account: &str) {
    let _ = delete_secret_checked(account);
}

/// Human-readable backend identity for diagnostics. This intentionally says
/// nothing about individual accounts and never reads secret material.
pub fn secret_store_description() -> &'static str {
    secure_store::description()
}

/// Protector of the data key and plaintext records still waiting for the
/// port (Linux, Android); `None` where the OS store encrypts (Windows).
pub fn secret_store_status() -> Option<Result<String, String>> {
    secure_store::status()
}

/// Seals plaintext records of earlier versions (Linux, Android) without
/// reading any secret, so nothing stays in plaintext when no process ever
/// reads a credential. Called at worker start, app start and by `se doctor`;
/// a failure leaves every record as it was and is retried at the next
/// access. Windows: nothing to port.
pub fn port_secret_store() -> Result<(), String> {
    secure_store::port_store()
}

/// Android: the data key the app unwrapped from the Android Keystore. Must be
/// installed before the first credential access of the process. Windows has no
/// host data key because Credential Manager protects secrets directly.
pub fn install_host_data_key(bytes: &[u8]) -> Result<(), String> {
    secure_store::install_host_data_key(bytes)
}

/// Verify that the selected backend can be opened without creating a secret.
pub fn probe_secret_store() -> Result<(), String> {
    secure_store::get_secret("smart-explorer:credential-store-probe")
        .map(|_| ())
        .map_err(|error| format!("Anmeldeinformationsspeicher pruefen: {error}"))
}

// ── connection metadata (TSV file) ──────────────────────────────────────────

fn load_connections_from(path: &Path) -> Vec<SavedConnection> {
    match read_connections_file(path) {
        Ok(s) => s.lines().filter_map(parse).collect(),
        Err(_) => Vec::new(),
    }
}

fn load_connections_for_update(path: &Path) -> std::io::Result<Vec<SavedConnection>> {
    let body = match read_connections_file(path) {
        Ok(body) => body,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    body.lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty())
        .map(|(index, line)| {
            parse(line).ok_or_else(|| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!("Ungültige gespeicherte Verbindung in Zeile {}", index + 1),
                )
            })
        })
        .collect()
}

fn read_connections_file(path: &Path) -> std::io::Result<String> {
    let mut file = crate::support_dirs::open_private_file(path)?;
    let metadata = file.metadata()?;
    if !metadata.file_type().is_file() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "connection metadata is not a regular file",
        ));
    }
    if metadata.len() > MAX_CONNECTION_BYTES {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "connection metadata exceeds its 1 MiB limit",
        ));
    }
    let capacity = usize::try_from(metadata.len()).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "connection metadata length does not fit this platform",
        )
    })?;
    let mut bytes = Vec::with_capacity(capacity);
    Read::by_ref(&mut file)
        .take(MAX_CONNECTION_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_CONNECTION_BYTES {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "connection metadata exceeds its 1 MiB limit",
        ));
    }
    String::from_utf8(bytes).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "connection metadata is not valid UTF-8",
        )
    })
}

fn save_connections_to(path: &Path, conns: &[SavedConnection]) -> std::io::Result<()> {
    match save_connections_to_with_sync(path, conns, crate::creds::private_storage::sync_directory)?
    {
        transaction::CommitOutcome::Confirmed => Ok(()),
        transaction::CommitOutcome::CommittedDurabilityUnconfirmed(message) => {
            Err(std::io::Error::other(message))
        }
    }
}

fn save_connections_to_outcome(
    path: &Path,
    conns: &[SavedConnection],
) -> Result<transaction::CommitOutcome, std::io::Error> {
    save_connections_to_with_sync(path, conns, crate::creds::private_storage::sync_directory)
}

fn save_connections_to_with_sync(
    path: &Path,
    conns: &[SavedConnection],
    sync_dir: impl FnOnce(&Path) -> std::io::Result<()>,
) -> Result<transaction::CommitOutcome, std::io::Error> {
    let body: String = conns.iter().map(serialize).collect::<Vec<_>>().join("\n");
    if body.len() as u64 > MAX_CONNECTION_BYTES {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "connection metadata exceeds its 1 MiB limit",
        ));
    }
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    crate::support_dirs::ensure_private_dir(parent)?;
    match crate::support_dirs::write_private_atomic_with_sync(path, body.as_bytes(), sync_dir) {
        Ok(()) => Ok(transaction::CommitOutcome::Confirmed),
        Err(crate::support_dirs::AtomicWriteError::CommittedDurabilityUnconfirmed(error)) => Ok(
            transaction::CommitOutcome::CommittedDurabilityUnconfirmed(error.to_string()),
        ),
        Err(crate::support_dirs::AtomicWriteError::NotCommitted(error)) => Err(error),
    }
}

fn store_write_guard() -> std::io::Result<StoreWriteGuard> {
    let process_guard = match STORE_WRITE_LOCK.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    let directory = app_data_dir();
    crate::support_dirs::ensure_private_dir(&directory)?;
    let path = directory.join(STORE_LOCK_FILE);
    if let Ok(metadata) = std::fs::symlink_metadata(&path) {
        if !metadata.file_type().is_file() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "connection transaction lock is not a regular file",
            ));
        }
    }
    let file_guard = crate::support_dirs::open_private_lock(&path)?;
    file_guard.lock()?;
    Ok(StoreWriteGuard {
        _process_guard: process_guard,
        _file_guard: file_guard,
    })
}

fn restore_secret_outcome(
    account: &str,
    previous: Option<&str>,
) -> Result<transaction::CommitOutcome, String> {
    match previous {
        Some(secret) => set_secret_outcome(account, secret),
        None => delete_secret_outcome(account),
    }
}

pub fn load_connections() -> Vec<SavedConnection> {
    load_connections_from(&connections_path())
}

/// Strict connection metadata load for CLI/automation paths. Unlike the
/// compatibility helper above, corruption and I/O failures remain visible.
pub fn load_connections_checked() -> Result<Vec<SavedConnection>, String> {
    load_connections_for_update(&connections_path())
        .map_err(|error| format!("Verbindungsmetadaten lesen: {error}"))
}

/// Add or replace (by account) a saved connection.
pub fn save_connection(c: &SavedConnection) -> std::io::Result<()> {
    let _guard = store_write_guard()?;
    let path = connections_path();
    let mut conns = load_connections_for_update(&path)?;
    let acc = c.account();
    conns.retain(|x| x.account() != acc);
    conns.push(c.clone());
    save_connections_to(&path, &conns)
}

/// Add or replace connection metadata together with its optional secret.
/// A metadata failure restores the previous credential before returning.
pub fn save_connection_with_secret(
    c: &SavedConnection,
    secret: Option<&str>,
) -> Result<(), String> {
    let _guard =
        store_write_guard().map_err(|error| format!("Verbindungsspeicher sperren: {error}"))?;
    let path = connections_path();
    let mut conns = load_connections_for_update(&path)
        .map_err(|error| format!("Verbindungsmetadaten lesen: {error}"))?;
    let account = c.account();
    conns.retain(|item| item.account() != account);
    conns.push(c.clone());

    let Some(secret) = secret.filter(|secret| !secret.is_empty()) else {
        return save_connections_to(&path, &conns)
            .map_err(|error| format!("Verbindungsmetadaten speichern: {error}"));
    };
    let previous = get_secret_checked(&account)
        .map_err(|error| format!("Vorherige Anmeldeinformation lesen: {error}"))?;

    transaction::commit_secret_and_metadata(
        "Verbindung speichern",
        || set_secret_outcome(&account, secret),
        || {
            save_connections_to_outcome(&path, &conns)
                .map_err(|error| format!("Verbindungsmetadaten speichern: {error}"))
        },
        || restore_secret_outcome(&account, previous.as_deref()),
    )
}

/// Move a saved connection to the most-recent position (end of the file) so
/// the sidebar can show the freshest connections first and overflow the rest.
/// No-op if the account isn't saved.
pub fn touch_connection(account: &str) -> std::io::Result<()> {
    let _guard = store_write_guard()?;
    touch_connection_in(&connections_path(), account)
}

fn touch_connection_in(path: &Path, account: &str) -> std::io::Result<()> {
    // MRU updates are mutations too: use the strict reader so a malformed or
    // temporarily unreadable store can never be rewritten as a partial list.
    let mut conns = load_connections_for_update(path)?;
    if let Some(pos) = conns.iter().position(|x| x.account() == account) {
        let c = conns.remove(pos);
        conns.push(c);
        save_connections_to(path, &conns)?;
    }
    Ok(())
}

/// Remove a saved connection by account and drop its stored secret.
pub fn remove_connection(account: &str) -> Result<(), String> {
    let _guard =
        store_write_guard().map_err(|error| format!("Verbindungsspeicher sperren: {error}"))?;
    let path = connections_path();
    let mut conns = load_connections_for_update(&path)
        .map_err(|error| format!("Verbindungsmetadaten lesen: {error}"))?;
    conns.retain(|x| x.account() != account);
    let previous = get_secret_checked(account)
        .map_err(|error| format!("Anmeldeinformation vor dem Entfernen lesen: {error}"))?;

    transaction::commit_secret_and_metadata(
        "Verbindung entfernen",
        || delete_secret_outcome(account),
        || {
            save_connections_to_outcome(&path, &conns)
                .map_err(|error| format!("Verbindungsmetadaten speichern: {error}"))
        },
        || restore_secret_outcome(account, previous.as_deref()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creds::{AuthKind, Protocol};

    fn sample_pw() -> SavedConnection {
        SavedConnection {
            protocol: Protocol::Sftp,
            host: "example.com".into(),
            port: 2222,
            user: "alice".into(),
            auth: AuthKind::Password,
            root: "/home/alice".into(),
            label: "Work box".into(),
            use_agent: false,
        }
    }

    #[test]
    fn sync_transparency_task_stored_credentials_advance_the_revision() {
        let before = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        mark_credentials_changed();
        assert!(credentials_revision().is_some_and(|at| at >= before));
    }

    #[test]
    fn file_save_load_roundtrip() {
        let directory = tempfile::tempdir().unwrap();
        let p = directory.path().join("connections.txt");
        let a = sample_pw();
        let mut b = sample_pw();
        b.host = "other".into();
        save_connections_to(&p, &[a.clone(), b.clone()]).unwrap();
        let loaded = load_connections_from(&p);
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[0].account(), a.account());
        assert_eq!(loaded[1].host, "other");
        std::fs::remove_file(&p).ok();
    }

    #[cfg(windows)]
    #[test]
    fn windows_secret_api_contract() {
        let acct = format!("smart_explorer_test_{}", std::process::id());
        set_secret(&acct, "s3cr3t").unwrap();
        assert_eq!(
            get_secret_checked(&acct).unwrap().as_deref(),
            Some("s3cr3t")
        );
        delete_secret_checked(&acct).unwrap();
        assert!(get_secret_checked(&acct).unwrap().is_none());
    }

    #[test]
    fn update_rejects_malformed_metadata_instead_of_overwriting_it() {
        // Rows: the strict reader of an update, and touch, which reads through
        // that same reader. Each rejects the malformed file with InvalidData
        // and leaves its bytes unchanged.
        let valid = serialize(&sample_pw());
        type Row = (&'static str, String, fn(&Path, &str) -> std::io::Result<()>);
        let cases: [Row; 2] = [
            (
                "update",
                "not-a-valid-connection".to_string(),
                |path: &Path, _: &str| load_connections_for_update(path).map(|_| ()),
            ),
            (
                "touch",
                format!("{valid}\nnot-a-valid-connection"),
                touch_connection_in,
            ),
        ];
        for (case, content, operation) in cases {
            let directory = tempfile::tempdir().expect(case);
            let p = directory.path().join("connections.txt");
            std::fs::write(&p, &content).expect(case);

            let error = operation(&p, &sample_pw().account()).expect_err(case);

            assert_eq!(error.kind(), std::io::ErrorKind::InvalidData, "{case}");
            assert_eq!(std::fs::read_to_string(&p).expect(case), content, "{case}");
        }
    }
}
