//! Reopen the same filesystem location for GUI jobs and the background daemon.
use std::sync::Arc;

use crate::connect::location::{saved_location, EndpointSpec};
use crate::vfs::BackendHandle;

/// Opens `endpoint` for the job engine (sync, compare, scheduled jobs): a
/// Share device opened here sets no metadata presence (E4, 2026-11-14).
pub fn resolve_endpoint(endpoint: &str) -> Result<(BackendHandle, String), String> {
    resolve_endpoint_for(endpoint, crate::share::OperationOrigin::Job)
}

/// [`resolve_endpoint`] for operations of `origin`; `User` (a person waits,
/// such as `se ls`) lets a Share device's transfers yield to them.
pub fn resolve_endpoint_for(
    endpoint: &str,
    origin: crate::share::OperationOrigin,
) -> Result<(BackendHandle, String), String> {
    #[cfg(test)]
    if let Some(fixture) =
        crate::daemon::sync_reliability_task_old_jobs_tests::resolve_fixture(endpoint)
    {
        return fixture;
    }
    match EndpointSpec::parse(endpoint)? {
        EndpointSpec::Local(path) => {
            if crate::net::is_unc(&path) {
                let connections = crate::creds::load_connections_checked()?;
                if let Some(connection) = connections
                    .iter()
                    .filter(|connection| {
                        !connection.protocol.is_url()
                            && unc_is_same_or_below(&path, &connection.root)
                    })
                    .max_by_key(|connection| connection.root.len())
                {
                    return super::connector::open_saved_at(connection, &path);
                }
            }
            Ok((Arc::new(crate::vfs::LocalBackend::new(&path)), path))
        }
        EndpointSpec::Drive(path) => super::connector::open_gdrive(&path),
        EndpointSpec::Peer(target, path) => {
            let (_, backend, _) = crate::daemon::open_share_backend_for(target, origin)?;
            Ok((backend, path))
        }
        EndpointSpec::Saved(endpoint) => {
            let connections = crate::creds::load_connections_checked()?;
            let (connection, path) = saved_location(&connections, &endpoint).ok_or_else(|| {
                "Keine gespeicherte Verbindung für diese Remote-Adresse gefunden — bitte zuerst verbinden".to_string()
            })?;
            super::connector::open_saved_at(connection, &path)
        }
        // The cleartext view of an entered vault site; locked without an
        // unlocked session (`vault_locked`). Never a local path.
        EndpointSpec::Vault { site, path } => crate::vault::open_vault_location(&site, &path),
        // The vault's own storage location, without a wrapper (C2.3).
        EndpointSpec::VaultStore { site } => crate::vault::resolve_vault_store(&site),
        // The merged view of a project (plan 2026-12-08-project-sync C2):
        // this device's folder plus the other devices' folders over Share,
        // which it opens itself. Never a local path.
        EndpointSpec::Project { project, path } => {
            let (backend, root) = crate::project::open_view(&project)?;
            Ok((backend, view_join(&root, &path)))
        }
    }
}

/// `path` (starting with `/`) below the view root `root`.
fn view_join(root: &str, path: &str) -> String {
    let root = root.trim_end_matches('/');
    if root.is_empty() {
        path.to_string()
    } else {
        format!("{root}{path}")
    }
}

fn unc_is_same_or_below(candidate: &str, root: &str) -> bool {
    let candidate = candidate
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase();
    let root = root
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase();
    candidate == root
        || candidate
            .strip_prefix(&root)
            .is_some_and(|rest| rest.starts_with('\\'))
}

#[cfg(test)]
mod tests {
    use super::unc_is_same_or_below;

    #[test]
    fn unc_saved_root_matching_respects_share_boundary() {
        assert!(unc_is_same_or_below(
            r"\\server\share\folder",
            r"\\SERVER\share"
        ));
        assert!(unc_is_same_or_below(
            "//server/share/folder",
            r"\\server\share\"
        ));
        assert!(!unc_is_same_or_below(
            r"\\server\share-two\folder",
            r"\\server\share"
        ));
    }
}
