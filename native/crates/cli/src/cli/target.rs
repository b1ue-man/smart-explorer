use crate::creds::{Protocol, SavedConnection};
use crate::share::OperationOrigin;
use crate::vfs::BackendHandle;

#[path = "target_vault.rs"]
mod vault_keys;
use vault_keys::vault_backend_keys;

pub(crate) struct Target {
    pub(crate) backend: BackendHandle,
    pub(crate) path: String,
    /// Stable identity of the filesystem namespace behind this target. CLI
    /// source/destination arguments are resolved independently, so Arc identity
    /// alone cannot tell that two handles address the same saved remote.
    namespace_key: String,
    /// Rename requires matching credentials, not just a shared namespace.
    rename_key: String,
    /// True when the resolved path is the root of a filesystem namespace or a
    /// saved connection's configured root. Destructive commands must require
    /// an explicit preserve-root override for these targets.
    preserved_root: bool,
    /// The path in this device's own project folder for a project target
    /// (plan 2026-12-08-project-sync C2, B2-03): set for the transparent
    /// view and for `project://` paths without `@<another device>`; the
    /// MCP mask guard checks it like a local target.
    pub(crate) local_path: Option<String>,
    #[allow(dead_code)]
    pub(crate) net: Option<crate::net::NetConnection>,
}

impl Target {
    /// An unknown reopen identity never obtains a server-side rename capability.
    pub(crate) fn rebind(
        backend: BackendHandle,
        path: String,
        expected: &crate::transfer::StoredEndpoint,
    ) -> Result<Self, String> {
        let actual = crate::transfer::StoredEndpoint {
            local: backend.is_local(),
            namespace: backend.namespace_identity(),
            state: backend.state_identity(),
        };
        if &actual != expected {
            return Err(
                "Wiederaufnahmeverbindung entspricht nicht dem gespeicherten Auftrag".into(),
            );
        }
        Ok(Self {
            backend,
            path,
            namespace_key: actual.namespace,
            rename_key: format!("recovery-unverified:{}", crate::transfer::new_job_id()),
            preserved_root: true,
            local_path: None,
            net: None,
        })
    }

    pub(crate) fn rebind_native(
        root: &str,
        path: String,
        expected: &crate::transfer::StoredEndpoint,
    ) -> Result<Self, String> {
        let backend: BackendHandle = std::sync::Arc::new(crate::vfs::LocalBackend::new(root));
        let mut target = Self::rebind(backend, path, expected)?;
        // This constructor, rather than a schema heuristic, proves a plain
        // native LocalBackend. Its paths share the native filesystem API.
        target.rename_key = "recovered-native-local".to_string();
        Ok(target)
    }

    pub(crate) fn same_namespace(&self, other: &Self) -> bool {
        self.namespace_key == other.namespace_key
    }

    pub(crate) fn can_rename_with(&self, other: &Self) -> bool {
        self.rename_key == other.rename_key
    }

    /// Filesystem and connection roots, and local mount points
    /// (`/media/<user>/<STICK>`, U5): `se rm` protects them as
    /// `rm --preserve-root=all` does, until `--no-preserve-root`.
    pub(crate) fn is_preserved_root(&self) -> bool {
        self.preserved_root
            || (self.namespace_key == "local"
                && self.backend.is_local()
                && super::os::is_mount_point(&self.path))
    }

    /// The same connection at another path (a link resolved). Borrows the
    /// connection: the original target must outlive the returned one.
    pub(super) fn at_path(&self, path: String) -> Self {
        Self {
            backend: self.backend.clone(),
            path,
            namespace_key: self.namespace_key.clone(),
            rename_key: self.rename_key.clone(),
            preserved_root: false,
            local_path: None,
            net: None,
        }
    }

    #[cfg(test)]
    pub(crate) fn with_backend_key(
        backend: BackendHandle,
        path: String,
        backend_key: impl Into<String>,
    ) -> Self {
        let backend_key = backend_key.into();
        Self::with_backend_keys(backend, path, backend_key.clone(), backend_key)
    }

    #[cfg(test)]
    pub(crate) fn with_backend_key_preserved_root(
        backend: BackendHandle,
        path: String,
        backend_key: impl Into<String>,
    ) -> Self {
        let mut target = Self::with_backend_key(backend, path, backend_key);
        target.preserved_root = true;
        target
    }

    pub(crate) fn with_backend_keys(
        backend: BackendHandle,
        path: String,
        namespace_key: impl Into<String>,
        rename_key: impl Into<String>,
    ) -> Self {
        Self {
            backend,
            path,
            namespace_key: namespace_key.into(),
            rename_key: rename_key.into(),
            preserved_root: false,
            local_path: None,
            net: None,
        }
    }
}

/// Opens a saved URL connection (SFTP, FTP, FTPS, WebDAV, SMB) for a path.
pub(super) type OpenSaved<'a> =
    &'a dyn Fn(&SavedConnection, &str) -> Result<(BackendHandle, String), String>;

/// Which view of a local path a target opens (plan 2026-12-08-project-sync
/// C2 „Transparenz je Befehl“).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Access {
    /// The path itself: a local path stays on this device's folder.
    Plain,
    /// Metadata and single-file reads (`se ls`, `se stat`, `se cat`; MCP
    /// `list`, `stat`, `read`): a local path inside a registered project
    /// folder opens the project view; without a project it stays local.
    View,
}

/// The target `spec` for operations of `origin`: `User` for a command a
/// person waits on (`ls`, `stat`, ...), `Job` for the copy engine (E4).
pub(crate) fn resolve(spec: &str, origin: OperationOrigin) -> Result<Target, String> {
    resolve_with(spec, None, origin, Access::Plain)
}

/// [`resolve`] for `se ls`, `se stat` and `se cat` ([`Access::View`]).
pub(crate) fn resolve_view(spec: &str, origin: OperationOrigin) -> Result<Target, String> {
    resolve_with(spec, None, origin, Access::View)
}

/// [`resolve`] for a long-running caller that reuses one login per saved URL
/// connection (`open`). Windows UNC shares, Share peers, Google Drive and
/// local paths resolve exactly as in [`resolve`]. `project://` opens the
/// project view; with [`Access::View`] a local path inside a registered
/// project folder does as well.
pub(super) fn resolve_with(
    spec: &str,
    open: Option<OpenSaved<'_>>,
    origin: OperationOrigin,
    access: Access,
) -> Result<Target, String> {
    if let Some((conn, path)) = saved_shorthand(spec)? {
        let preserved_root = same_normalized_path(&path, &conn.root);
        let (backend, opened, net) = match open {
            Some(open) if conn.protocol != Protocol::Share => {
                let (backend, opened) = open(&conn, &path)?;
                (backend, opened, None)
            }
            _ => open_connection_at(&conn, &path)?,
        };
        return Ok(Target {
            backend,
            path: opened,
            namespace_key: saved_namespace_key(&conn),
            rename_key: saved_rename_key(&conn),
            preserved_root,
            local_path: None,
            net,
        });
    }
    if !spec.contains("://") {
        check_literal(spec)?;
    }
    let normalized = normalize_local(spec);
    if let Some(target) = project_target(&normalized, access)? {
        return Ok(target);
    }
    let (namespace_key, rename_key) = endpoint_backend_keys(&normalized);
    let saved = crate::connect::saved_and_path(&normalized);
    let saved_configured_root = saved
        .as_ref()
        .map(|(connection, _)| connection.root.clone());
    let (backend, path) = match (open, saved) {
        (Some(open), Some((connection, path)))
            if connection.protocol.is_url() && crate::connect::is_remote_url(&normalized) =>
        {
            open(&connection, &path)?
        }
        _ => super::host_key_prompt::with_host_key_prompt(|| {
            crate::connect::resolve_endpoint_for(&normalized, origin)
        })?,
    };
    let preserved_root = is_endpoint_namespace_root(&normalized, &path)
        || saved_configured_root
            .as_deref()
            .is_some_and(|root| same_normalized_path(&path, root));
    Ok(Target {
        backend,
        path,
        namespace_key,
        rename_key,
        preserved_root,
        local_path: None,
        net: None,
    })
}

/// The project view for a `project://` locator, or with [`Access::View`]
/// for a local path inside a registered project folder; `None` otherwise.
/// One project is one namespace of its own; its root is preserved.
fn project_target(spec: &str, access: Access) -> Result<Option<Target>, String> {
    let view = if crate::project::is_project_locator(spec) {
        crate::project::view_at(spec)?
    } else if access == Access::View {
        let Ok(Some(local)) = crate::connect::local_endpoint_path(spec) else {
            return Ok(None);
        };
        match crate::project::view_for_local(&local) {
            Some(view) => view,
            None => return Ok(None),
        }
    } else {
        return Ok(None);
    };
    let key = view.backend.state_identity();
    Ok(Some(Target {
        preserved_root: view.path.trim_matches('/').is_empty(),
        backend: view.backend,
        path: view.path,
        namespace_key: key.clone(),
        rename_key: key,
        local_path: view.local_path,
        net: None,
    }))
}

fn saved_namespace_key(c: &SavedConnection) -> String {
    if c.protocol == Protocol::Share {
        // UNC targets are all in the host filesystem namespace. Keeping this
        // aligned with raw local/UNC paths also catches aliasing between a saved
        // share and its direct UNC spelling.
        "local".to_string()
    } else {
        // The configured root is a starting path, not a separate filesystem.
        // Excluding it makes two saved entries for the same remote account
        // compare as one namespace, which is required for alias-safe checks.
        format!(
            "remote:{}://{}@{}:{}",
            c.protocol.as_str(),
            c.user,
            c.host.to_lowercase(),
            c.port
        )
    }
}

fn saved_rename_key(c: &SavedConnection) -> String {
    if c.protocol == Protocol::Share {
        "local".to_string()
    } else {
        format!("saved:{}", c.account())
    }
}

fn endpoint_backend_keys(spec: &str) -> (String, String) {
    if let Some((peer, path)) = crate::share::PeerOpenTarget::from_endpoint(spec) {
        let namespace_key = format!("peer:{}", peer.endpoint_prefix());
        let scope = peer_rename_scope(&path).unwrap_or_else(|| format!("virtual:{path}"));
        let rename_key = format!("{namespace_key}:mount:{scope}");
        return (namespace_key, rename_key);
    }
    if spec.starts_with("gdrive://") {
        return ("gdrive".to_string(), "gdrive".to_string());
    }
    if let Some(keys) = vault_backend_keys(spec) {
        return keys;
    }
    if let Some((saved, _)) = crate::connect::saved_and_path(spec) {
        return (saved_namespace_key(&saved), saved_rename_key(&saved));
    }
    ("local".to_string(), "local".to_string())
}

fn peer_rename_scope(path: &str) -> Option<String> {
    let mut parts = path
        .trim_matches('/')
        .split('/')
        .filter(|part| !part.is_empty());
    let first = parts.next()?;
    if first == "Verbindungen" {
        return parts.next().map(|second| format!("{first}/{second}"));
    }
    Some(first.to_string())
}

fn open_connection_at(
    c: &SavedConnection,
    path: &str,
) -> Result<(BackendHandle, String, Option<crate::net::NetConnection>), String> {
    if c.protocol == Protocol::Share {
        let secret = crate::creds::get_secret_checked(&c.account())
            .map_err(|error| format!("saved credential read failed: {error}"))?;
        let net = crate::net::NetConnection::connect(
            &c.root,
            non_empty(&c.user).as_deref(),
            secret.as_deref(),
        )
        .map_err(|e| e.to_string())?;
        // `saved_shorthand` already resolved the suffix below `c.root`.
        // Joining the root again would produce `//server/share/server/share`.
        let path = normalize_local(path);
        return Ok((
            std::sync::Arc::new(crate::vfs::LocalBackend::new(&path)),
            path,
            Some(net),
        ));
    }
    let (backend, opened) =
        super::host_key_prompt::with_host_key_prompt(|| crate::connect::open_saved_at(c, path))?;
    Ok((backend, opened, None))
}

pub(crate) fn saved_shorthand(spec: &str) -> Result<Option<(SavedConnection, String)>, String> {
    let Some(rest) = spec.strip_prefix('@') else {
        return Ok(None);
    };
    let conns = crate::creds::load_connections_checked()?;
    saved_shorthand_from(rest, spec, conns)
}

fn saved_shorthand_from(
    rest: &str,
    spec: &str,
    conns: Vec<SavedConnection>,
) -> Result<Option<(SavedConnection, String)>, String> {
    let mut matches: Vec<(SavedConnection, String, usize)> = Vec::new();
    for c in conns {
        for key in [c.display(), c.account()] {
            let prefix = format!("{key}:");
            if rest.starts_with(&prefix) {
                let suffix = &rest[prefix.len()..];
                matches.push((c.clone(), join_under(&c.root, suffix)?, prefix.len()));
            }
        }
    }
    matches.sort_by_key(|(_, _, len)| std::cmp::Reverse(*len));
    let Some((_, _, longest)) = matches.first().cloned() else {
        return Err(format!("unknown saved connection shorthand: {spec}"));
    };
    matches.retain(|(_, _, len)| *len == longest);
    matches.dedup_by(|a, b| a.0.account() == b.0.account());
    if matches.len() > 1 {
        let candidates = matches
            .iter()
            .map(|(c, _, _)| c.account())
            .collect::<Vec<_>>()
            .join(", ");
        return Err(format!("saved connection label is ambiguous: {candidates}"));
    }
    Ok(matches.pop().map(|(c, p, _)| (c, p)))
}

pub(super) fn join_under(root: &str, suffix: &str) -> Result<String, String> {
    if (!root.is_empty() && root.trim().is_empty())
        || (!suffix.is_empty() && suffix.trim().is_empty())
    {
        return Err("a saved connection path must not be blank".into());
    }
    let root = norm_root(root);
    let suffix = suffix.replace('\\', "/");
    let suffix = suffix.trim_start_matches('/');
    if suffix
        .split('/')
        .any(|component| matches!(component, "." | ".."))
    {
        return Err("saved connection shorthand cannot contain '.' or '..' components".into());
    }
    if suffix.as_bytes().contains(&0) {
        return Err("saved connection shorthand cannot contain a NUL byte".into());
    }
    if suffix.is_empty() {
        Ok(root)
    } else {
        Ok(format!("{}/{}", root.trim_end_matches('/'), suffix))
    }
}

fn same_normalized_path(left: &str, right: &str) -> bool {
    norm_root(left) == norm_root(right)
}

fn is_endpoint_namespace_root(spec: &str, path: &str) -> bool {
    if crate::share::PeerOpenTarget::from_endpoint(spec).is_some() {
        return is_slash_root(path);
    }
    if spec.starts_with("gdrive://") {
        return path.is_empty() || is_slash_root(path);
    }
    is_local_namespace_root(path)
}

fn is_local_namespace_root(path: &str) -> bool {
    let path = normalize_local(path);
    if is_slash_root(&path) {
        return true;
    }
    let trimmed = path.trim_end_matches('/');
    if is_exact_drive_root(trimmed) {
        return true;
    }
    if super::ops::is_verbatim_root(trimmed) {
        return true;
    }
    if let Some(rest) = trimmed.strip_prefix("//") {
        let components = rest.split('/').filter(|part| !part.is_empty()).count();
        return components <= 2;
    }
    false
}

fn is_slash_root(path: &str) -> bool {
    path.starts_with('/') && path.chars().all(|ch| ch == '/')
}

fn is_exact_drive_root(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

fn norm_root(root: &str) -> String {
    let root = root.replace('\\', "/");
    if root.is_empty() {
        "/".to_string()
    } else if root.starts_with('/') || is_drive_root(&root) {
        let root = root.trim_end_matches('/');
        if root.is_empty() {
            "/".to_string()
        } else {
            root.to_string()
        }
    } else {
        format!("/{root}")
    }
}

fn is_drive_root(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':'
}

#[path = "literal_path.rs"]
mod literal_path;
pub(super) use literal_path::check_literal;

fn normalize_local(spec: &str) -> String {
    spec.replace('\\', "/")
}

fn non_empty(s: &str) -> Option<String> {
    let s = s.trim();
    (!s.is_empty()).then(|| s.to_string())
}

#[cfg(test)]
#[path = "target_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "target_root_tests.rs"]
mod root_tests;
