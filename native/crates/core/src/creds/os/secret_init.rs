//! Cross-thread and cross-process atomic first-time secret initialization
//! (`R1-1-001`). Serializes concurrent initializers on Linux, Android and
//! Windows so write-once keys such as `replace:journal:key` never overwrite a
//! key another thread or process just created.
use std::fs::File;
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use crate::creds::secure_store;

static SECRET_INIT_LOCK: Mutex<()> = Mutex::new(());
const SECRET_INIT_LOCK_FILE: &str = "secrets-init.lock";
const WRITE_ONCE_ACCOUNTS: [&str; 1] = ["replace:journal:key"];

struct SecretInitGuard {
    _process_guard: MutexGuard<'static, ()>,
    _file_guard: File,
}

pub(super) fn is_write_once_account(account: &str) -> bool {
    WRITE_ONCE_ACCOUNTS.contains(&account)
}

fn acquire_init_guard(directory: &Path) -> Result<SecretInitGuard, String> {
    let process_guard = match SECRET_INIT_LOCK.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    crate::support_dirs::ensure_private_dir(directory)
        .map_err(|error| format!("Geheimnisspeicher-Initialisierung sperren: {error}"))?;
    let lock_path = directory.join(SECRET_INIT_LOCK_FILE);
    let file_guard = crate::support_dirs::open_private_lock(&lock_path)
        .map_err(|error| format!("Geheimnisspeicher-Initialisierung sperren: {error}"))?;
    file_guard
        .lock()
        .map_err(|error| format!("Geheimnisspeicher-Initialisierung sperren: {error}"))?;
    Ok(SecretInitGuard {
        _process_guard: process_guard,
        _file_guard: file_guard,
    })
}

/// Atomically stores `secret` for `account` without bumping `creds-revision`
/// only when no non-empty value exists yet. Returns `Ok(true)` when created
/// and `Ok(false)` when an existing secret was preserved.
pub fn set_secret_if_absent_untracked(account: &str, secret: &str) -> Result<bool, String> {
    let directory = crate::support_dirs::app_data_dir();
    let _guard = acquire_init_guard(&directory)?;
    secure_store::set_secret_if_absent(account, secret)
}

/// Returns the existing secret of `account` or atomically initializes and
/// persists one under an in-process and cross-process lock, returning the
/// winning stored secret without bumping `creds-revision`.
pub fn get_or_init_secret_untracked(
    account: &str,
    init: impl FnOnce() -> Result<String, String>,
) -> Result<String, String> {
    if let Some(existing) = secure_store::get_secret(account)? {
        if !existing.is_empty() {
            return Ok(existing);
        }
    }
    let directory = crate::support_dirs::app_data_dir();
    let _guard = acquire_init_guard(&directory)?;
    get_or_init_with_locked_backend(
        init,
        || secure_store::get_secret(account),
        |candidate| secure_store::set_secret_if_absent(account, candidate),
    )
}

fn get_or_init_with_locked_backend(
    init: impl FnOnce() -> Result<String, String>,
    mut read: impl FnMut() -> Result<Option<String>, String>,
    mut write_if_absent: impl FnMut(&str) -> Result<bool, String>,
) -> Result<String, String> {
    if let Some(existing) = read()? {
        if !existing.is_empty() {
            return Ok(existing);
        }
    }
    let candidate = init()?;
    if candidate.is_empty() {
        return Err("Initialisiertes Geheimnis darf nicht leer sein".into());
    }
    write_if_absent(&candidate)?;
    match read()? {
        Some(stored) if !stored.is_empty() => Ok(stored),
        _ => Err("Geheimnis nach Erstinitialisierung nicht lesbar".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Barrier};

    #[test]
    fn concurrent_initializers_under_lock_agree_on_first_stored_secret() {
        let dir = tempfile::tempdir().unwrap();
        let store: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
        let barrier = Arc::new(Barrier::new(8));
        let mut handles = Vec::new();
        for worker in 0..8usize {
            let dir_path = dir.path().to_path_buf();
            let store = store.clone();
            let barrier = barrier.clone();
            handles.push(std::thread::spawn(move || {
                // Simulate the exact `read -> set_untracked -> read` sequence of
                // `ReplaceJournal::default_key` alongside `get_or_init` callers.
                barrier.wait();
                let candidate = format!("journal-key-{worker:02}");
                if worker % 2 == 0 {
                    let first_read = store.lock().unwrap().clone();
                    if first_read.is_none() {
                        let _guard = acquire_init_guard(&dir_path).unwrap();
                        let mut slot = store.lock().unwrap();
                        if slot.is_none() {
                            *slot = Some(candidate);
                        }
                    }
                    store.lock().unwrap().clone().unwrap()
                } else {
                    let _guard = acquire_init_guard(&dir_path).unwrap();
                    get_or_init_with_locked_backend(
                        || Ok(candidate),
                        || Ok(store.lock().unwrap().clone()),
                        |value| {
                            let mut slot = store.lock().unwrap();
                            if slot.is_some() {
                                Ok(false)
                            } else {
                                *slot = Some(value.to_owned());
                                Ok(true)
                            }
                        },
                    )
                    .unwrap()
                }
            }));
        }
        let observed: Vec<String> = handles.into_iter().map(|h| h.join().unwrap()).collect();
        let winner = &observed[0];
        for key in &observed {
            assert_eq!(key, winner);
        }
        assert!(dir.path().join(SECRET_INIT_LOCK_FILE).is_file());
    }
}
