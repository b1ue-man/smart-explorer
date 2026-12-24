//! Pure coordination for changes spanning secure storage and metadata.

/// Outcome of a single storage mutation, distinguishing pre-commit failure
/// (`Err`) from a mutation whose namespace change already took effect while a
/// subsequent directory-durability `fsync` failed (`CommittedDurabilityUnconfirmed`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CommitOutcome {
    Confirmed,
    CommittedDurabilityUnconfirmed(String),
}

/// Apply a secure-store mutation and then commit its matching metadata.
///
/// The caller supplies a rollback built from a previously captured snapshot.
/// Only an actual pre-commit metadata failure (`Err`) rolls the credential
/// change back: if the metadata file was already replaced in the namespace and
/// only the post-commit directory `fsync` failed, rolling back the secret would
/// desynchronize connection metadata and stored credentials (`R1-1-007`).
/// Likewise, if the secret mutation already took effect in the namespace with
/// an unconfirmed directory `fsync`, metadata is still committed so both stores
/// remain consistent, and the unconfirmed durability is reported honestly.
pub(super) fn commit_secret_and_metadata(
    action: &str,
    mutate_secret: impl FnOnce() -> Result<CommitOutcome, String>,
    commit_metadata: impl FnOnce() -> Result<CommitOutcome, String>,
    rollback_secret: impl FnOnce() -> Result<CommitOutcome, String>,
) -> Result<(), String> {
    let secret_outcome = mutate_secret().map_err(|error| {
        format!("{action}: Anmeldeinformationen konnten nicht geändert werden: {error}")
    })?;
    match (secret_outcome, commit_metadata()) {
        (CommitOutcome::Confirmed, Ok(CommitOutcome::Confirmed)) => Ok(()),
        (
            CommitOutcome::Confirmed,
            Ok(CommitOutcome::CommittedDurabilityUnconfirmed(meta_sync_error)),
        ) => Err(format!(
            "{action}: Änderung übernommen, aber Verzeichnis-Synchronisation der Metadaten nicht bestätigt: {meta_sync_error}"
        )),
        (
            CommitOutcome::CommittedDurabilityUnconfirmed(secret_sync_error),
            Ok(CommitOutcome::Confirmed),
        ) => Err(format!(
            "{action}: Änderung übernommen, aber Verzeichnis-Synchronisation der Anmeldeinformationen nicht bestätigt: {secret_sync_error}"
        )),
        (
            CommitOutcome::CommittedDurabilityUnconfirmed(secret_sync_error),
            Ok(CommitOutcome::CommittedDurabilityUnconfirmed(meta_sync_error)),
        ) => Err(format!(
            "{action}: Änderung übernommen, aber Verzeichnis-Synchronisation nicht bestätigt: Anmeldeinformationen ({secret_sync_error}); Metadaten ({meta_sync_error})"
        )),
        (_, Err(commit_error)) => rollback_error(action, commit_error, rollback_secret),
    }
}

fn rollback_error(
    action: &str,
    error: String,
    rollback_secret: impl FnOnce() -> Result<CommitOutcome, String>,
) -> Result<(), String> {
    match rollback_secret() {
        Ok(CommitOutcome::Confirmed) => Err(format!(
            "{action}: Metadaten konnten nicht gespeichert werden: {error}; vorheriger Zustand wiederhergestellt"
        )),
        Ok(CommitOutcome::CommittedDurabilityUnconfirmed(sync_error)) => Err(format!(
            "{action}: Metadaten konnten nicht gespeichert werden: {error}; vorheriger Zustand wiederhergestellt (Verzeichnis-Synchronisation nicht bestätigt: {sync_error})"
        )),
        Err(rollback_error) => Err(format!(
            "{action}: Metadaten konnten nicht gespeichert werden: {error}; Wiederherstellung der Anmeldeinformationen fehlgeschlagen: {rollback_error}"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn secret_failure_skips_metadata_and_rollback() {
        let metadata_called = Cell::new(false);
        let rollback_called = Cell::new(false);

        let error = commit_secret_and_metadata(
            "Speichern",
            || Err("store locked".into()),
            || {
                metadata_called.set(true);
                Ok(CommitOutcome::Confirmed)
            },
            || {
                rollback_called.set(true);
                Ok(CommitOutcome::Confirmed)
            },
        )
        .unwrap_err();

        assert!(!metadata_called.get());
        assert!(!rollback_called.get());
        assert!(error.contains("store locked"));
    }

    #[test]
    fn metadata_failure_rolls_back_secret() {
        let secret = Cell::new("old");

        let error = commit_secret_and_metadata(
            "Speichern",
            || {
                secret.set("new");
                Ok(CommitOutcome::Confirmed)
            },
            || Err("disk full".into()),
            || {
                secret.set("old");
                Ok(CommitOutcome::Confirmed)
            },
        )
        .unwrap_err();

        assert_eq!(secret.get(), "old");
        assert!(error.contains("disk full"));
        assert!(error.contains("wiederhergestellt"));
    }

    #[test]
    fn rollback_failure_reports_partial_state() {
        let error = commit_secret_and_metadata(
            "Entfernen",
            || Ok(CommitOutcome::Confirmed),
            || Err("read-only file".into()),
            || Err("credential store locked".into()),
        )
        .unwrap_err();

        assert!(error.contains("read-only file"));
        assert!(error.contains("Wiederherstellung"));
        assert!(error.contains("credential store locked"));
    }

    #[test]
    fn post_commit_directory_sync_failure_keeps_secret_and_metadata_aligned() {
        // Case 1 (save): metadata already replaced, only directory fsync fails ->
        // new secret MUST NOT be rolled back and error must not claim rollback.
        let secret = Cell::new("old");
        let metadata = Cell::new("old");
        let rollback_called = Cell::new(false);
        let error = commit_secret_and_metadata(
            "Verbindung speichern",
            || {
                secret.set("new");
                Ok(CommitOutcome::Confirmed)
            },
            || {
                metadata.set("new");
                Ok(CommitOutcome::CommittedDurabilityUnconfirmed(
                    "dir fsync EINVAL".into(),
                ))
            },
            || {
                rollback_called.set(true);
                secret.set("old");
                Ok(CommitOutcome::Confirmed)
            },
        )
        .unwrap_err();
        assert!(!rollback_called.get());
        assert_eq!(secret.get(), "new");
        assert_eq!(metadata.get(), "new");
        assert!(error.contains("dir fsync EINVAL"), "{error}");
        assert!(!error.contains("wiederhergestellt"), "{error}");

        // Case 2 (remove): secret already deleted, its directory fsync fails ->
        // metadata removal STILL proceeds so deleted secret and removed metadata match.
        let secret = Cell::new(Some("secret"));
        let metadata_has_conn = Cell::new(true);
        let error = commit_secret_and_metadata(
            "Verbindung entfernen",
            || {
                secret.set(None);
                Ok(CommitOutcome::CommittedDurabilityUnconfirmed(
                    "secret dir sync EIO".into(),
                ))
            },
            || {
                metadata_has_conn.set(false);
                Ok(CommitOutcome::Confirmed)
            },
            || {
                secret.set(Some("secret"));
                Ok(CommitOutcome::Confirmed)
            },
        )
        .unwrap_err();
        assert_eq!(secret.get(), None);
        assert!(!metadata_has_conn.get());
        assert!(error.contains("secret dir sync EIO"), "{error}");
        assert!(!error.contains("wiederhergestellt"), "{error}");

        // Case 3: secret committed with unconfirmed sync, then metadata fails
        // BEFORE replace -> rollback MUST run to keep both on the old state.
        let secret = Cell::new("old");
        let error = commit_secret_and_metadata(
            "Verbindung speichern",
            || {
                secret.set("new");
                Ok(CommitOutcome::CommittedDurabilityUnconfirmed(
                    "secret dir sync EIO".into(),
                ))
            },
            || Err("ENOSPC on stage".into()),
            || {
                secret.set("old");
                Ok(CommitOutcome::Confirmed)
            },
        )
        .unwrap_err();
        assert_eq!(secret.get(), "old");
        assert!(error.contains("ENOSPC on stage"), "{error}");
        assert!(error.contains("wiederhergestellt"), "{error}");
    }
}
