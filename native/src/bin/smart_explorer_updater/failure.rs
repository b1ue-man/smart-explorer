//! A failed update: its report and the restart of the restored version.
use super::logging::record_failure;

#[derive(Debug)]
pub(crate) struct ApplyFailure {
    pub(super) message: String,
    pub(super) recovery: Option<RecoveryLaunch>,
}

#[derive(Debug)]
pub(super) struct RecoveryLaunch {
    pub(super) executable: std::path::PathBuf,
    pub(super) sha256: String,
    /// The restored app's start: a window (`--update-rollback`), or for a
    /// background update its daemon and desktop shell without a window.
    pub(super) args: &'static [&'static str],
}

impl ApplyFailure {
    pub(super) fn with_recovery(
        message: String,
        executable: &std::path::Path,
        sha256: &str,
    ) -> Self {
        Self::with_recovery_args(message, executable, sha256, &["--update-rollback"])
    }
    pub(super) fn with_recovery_args(
        message: String,
        executable: &std::path::Path,
        sha256: &str,
        args: &'static [&'static str],
    ) -> Self {
        Self {
            message,
            recovery: Some(RecoveryLaunch {
                executable: executable.to_path_buf(),
                sha256: sha256.to_string(),
                args,
            }),
        }
    }
}

impl From<String> for ApplyFailure {
    fn from(message: String) -> Self {
        Self {
            message,
            recovery: None,
        }
    }
}

pub(super) fn handle_failure_with(
    path: &std::path::Path,
    failure: &ApplyFailure,
    launch: impl FnOnce(&RecoveryLaunch) -> std::io::Result<()>,
) {
    let report_error = record_failure(path, &failure.message).err();
    if let Some(recovery) = &failure.recovery {
        if let Err(launch_error) = launch(recovery) {
            let message = format!(
                "{}; Wiederhergestellte Version {} konnte nicht gestartet werden: {launch_error}{}",
                failure.message,
                recovery.executable.display(),
                report_error
                    .as_deref()
                    .map(|error| format!(
                        "; vorheriger Fehlerstatus konnte nicht geschrieben werden: {error}"
                    ))
                    .unwrap_or_default()
            );
            let _ = record_failure(path, &message);
        }
    }
}
