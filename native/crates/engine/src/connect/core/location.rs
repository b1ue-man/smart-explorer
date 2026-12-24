//! Application locators keep their historical literal backend paths. In
//! particular, `%20` names are not decoded into spaces during a sync reopen.
use crate::creds::{Protocol, SavedConnection};

use super::endpoint::parse_remote_url;
// The pure overlap rules live in the storage layer (D13), shared with the
// sync root checks of `vfs` and `syncjobs`.
pub use crate::vfs::location_paths::paths_overlap;
use crate::vfs::location_paths::{path_key, paths_overlap_one_way};

/// Why a general sync refuses a project view as one of its sides.
pub use super::location_project::PROJECT_SIDE_REFUSED;
/// Why a general sync refuses a vault locator as one of its sides; the text
/// lives with the endpoint-rules port of the storage layer (D13), so its
/// stand-in in the lower layers' tests answers with the same words.
pub use crate::vfs::VAULT_SIDE_REFUSED;

pub enum EndpointSpec {
    Local(String),
    Saved(String),
    Drive(String),
    Peer(crate::share::PeerOpenTarget, String),
    /// `vault://<SITE>/<path>`: the cleartext view of an entered vault site
    /// (`<SITE>` as written: ID, ID prefix or label; the path literal).
    Vault {
        site: String,
        path: String,
    },
    /// `vault-store://<site-id>`: the encrypted storage of a vault site,
    /// resolved without a wrapper to the site's own location.
    VaultStore {
        site: String,
    },
    /// `project://<PROJECT>[/@<DEVICE>]/<path>`: the merged view of a
    /// project (plan 2026-12-08-project-sync C2; `location_project.rs`).
    /// `project` as written (name, ID or ID prefix); `path` is the view's
    /// path, starting with `/`, with the `@<DEVICE>` segment kept.
    Project {
        project: String,
        path: String,
    },
}

impl EndpointSpec {
    pub fn parse(endpoint: &str) -> Result<Self, String> {
        if endpoint.trim().is_empty() || endpoint.contains('\0') {
            return Err("Leerer oder ungültiger Pfad".into());
        }
        if endpoint.starts_with('/')
            || endpoint.starts_with('\\')
            || (endpoint.as_bytes().get(1) == Some(&b':')
                && endpoint.as_bytes()[0].is_ascii_alphabetic())
        {
            return Ok(Self::Local(stored_local_root(endpoint)));
        }
        let Some((scheme, rest)) = endpoint.split_once("://") else {
            if let Some((scheme, _)) = endpoint.split_once(':') {
                if !scheme.is_empty()
                    && scheme
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
                {
                    return Err(format!("Ungültige Remote-Adresse: {scheme} benötigt ://"));
                }
            }
            return Ok(Self::Local(stored_local_root(endpoint)));
        };
        // A colon within an absolute filesystem path is still a filename.
        if !scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        {
            return Ok(Self::Local(stored_local_root(endpoint)));
        }
        let scheme = scheme.to_ascii_lowercase();
        match scheme.as_str() {
            "gdrive" => Ok(Self::Drive(format!("/{}", rest.trim_start_matches('/')))),
            "share" => crate::share::PeerOpenTarget::from_endpoint(&format!("share://{rest}"))
                .map(|(target, path)| Self::Peer(target, path))
                .ok_or_else(|| "Ungültige Share-Adresse".into()),
            "sftp" | "ftp" | "ftps" | "webdav" | "smb" => {
                if rest.is_empty() {
                    return Err("Ungültige Remote-Adresse".into());
                }
                Ok(Self::Saved(format!("{scheme}://{rest}")))
            }
            crate::vault::VAULT_SCHEME => {
                crate::vault::VaultLocator::parse(endpoint).map(|locator| Self::Vault {
                    site: locator.site,
                    path: locator.path,
                })
            }
            crate::vault::VAULT_STORE_SCHEME => crate::vault::VaultStoreLocator::parse(endpoint)
                .map(|locator| Self::VaultStore { site: locator.site }),
            crate::project::PROJECT_SCHEME => super::location_project::parse(endpoint),
            _ => Err(format!("Nicht unterstütztes Pfadprotokoll: {scheme}")),
        }
    }
}

fn stored_local_root(path: &str) -> String {
    // Persisted baselines include the exact root string. Preserve old Windows
    // separators while comparing normalized copies only for overlap checks.
    if path.len() == 2 && path.as_bytes()[0].is_ascii_alphabetic() && path.ends_with(':') {
        format!("{path}/")
    } else {
        path.to_string()
    }
}

pub fn local_root(path: &str) -> String {
    let bytes = path.as_bytes();
    let drive = bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    let root = if drive || path.starts_with("\\\\") {
        path.replace('\\', "/")
    } else {
        path.to_string()
    };
    if drive && root.len() == 2 {
        format!("{root}/")
    } else {
        root
    }
}

/// Choose credentials within one authority by the most specific saved root.
/// Exact legacy prefixes also preserve usernames containing URL delimiters.
pub fn saved_location<'a>(
    connections: &'a [SavedConnection],
    endpoint: &str,
) -> Option<(&'a SavedConnection, String)> {
    let parsed = parse_remote_url(endpoint);
    connections
        .iter()
        .enumerate()
        .filter(|(_, connection)| connection.protocol.is_url())
        .filter_map(|(index, connection)| {
            let prefix = format!(
                "{}://{}@{}:{}",
                connection.protocol.as_str(),
                connection.user,
                connection.host,
                connection.port
            );
            let direct = endpoint
                .strip_prefix(&prefix)
                .filter(|path| path.is_empty() || path.starts_with('/'))
                .map(|path| {
                    if path.is_empty() {
                        "/".into()
                    } else {
                        path.to_string()
                    }
                });
            let path = direct.or_else(|| {
                let (protocol, user, host, port, path) = parsed.as_ref()?;
                (*protocol == connection.protocol
                    && *user == connection.user
                    && hosts_equal(host, &connection.host)
                    && *port == connection.port)
                    .then(|| path.clone())
            })?;
            let root = connection.root.trim_end_matches('/');
            let score = if paths_overlap_one_way(root, &path) {
                root.len() + 1
            } else {
                0
            };
            Some((connection, path, (score, std::cmp::Reverse(index))))
        })
        .max_by_key(|(_, _, score)| *score)
        .map(|(connection, path, _)| (connection, path))
}

pub(super) fn hosts_equal(a: &str, b: &str) -> bool {
    a.trim_matches(['[', ']'])
        .eq_ignore_ascii_case(b.trim_matches(['[', ']']))
}

/// Pure endpoint validation shared by the editor, persistence and daemon.
/// Vault locators are no side of a sync job, mirror or other general sync:
/// a cleartext view would put vault cleartext into sync state and copies
/// outside the vault (C2.7, K6); vault sync jobs check their own sides.
/// A project view (`project://`) is no side either: it merges several
/// devices' folders and reads the others over Share with a time limit
/// (plan 2026-12-08-project-sync C2, B-18); a project syncs through its
/// own setups.
pub fn validate_sync_endpoints(source: &str, target: &str) -> Result<(), String> {
    for side in [EndpointSpec::parse(source)?, EndpointSpec::parse(target)?] {
        if matches!(
            side,
            EndpointSpec::Vault { .. } | EndpointSpec::VaultStore { .. }
        ) {
            return Err(VAULT_SIDE_REFUSED.into());
        }
        if matches!(side, EndpointSpec::Project { .. }) {
            return Err(PROJECT_SIDE_REFUSED.into());
        }
    }
    let source = endpoint_key(source);
    let target = endpoint_key(target);
    if source.0 == target.0 && paths_overlap(&source.1, &target.1) {
        return Err("Quelle und Ziel müssen verschieden und dürfen nicht ineinander verschachtelt sein (distinct, non-nested endpoints).".into());
    }
    Ok(())
}

/// The endpoint rules of `vfs` and `syncjobs` (D13, `crate::ports`): the
/// same function, reached from the lower layers through their port.
struct SyncEndpoints;

impl crate::vfs::SyncEndpointRules for SyncEndpoints {
    fn validate(&self, source: &str, target: &str) -> Result<(), String> {
        validate_sync_endpoints(source, target)
    }
}

crate::provide_port!(
    smart_explorer_port_vfs_sync_endpoints: dyn crate::vfs::SyncEndpointRules = SyncEndpoints
);

fn endpoint_key(endpoint: &str) -> (String, String) {
    match EndpointSpec::parse(endpoint) {
        Ok(EndpointSpec::Local(path)) => {
            let path = local_root(&path);
            let windows = path.starts_with("//") || path.as_bytes().get(1) == Some(&b':');
            let path = if windows { path.to_lowercase() } else { path };
            ("local".into(), path_key(&path))
        }
        Ok(EndpointSpec::Drive(path)) => ("gdrive".into(), path_key(&path)),
        Ok(EndpointSpec::Vault { site, path }) => {
            (crate::vault::vault_location(&site, ""), path_key(&path))
        }
        Ok(EndpointSpec::VaultStore { site }) => {
            (crate::vault::vault_store_location(&site), String::new())
        }
        Ok(EndpointSpec::Project { project, path }) => {
            (super::location_project::key(&project), path_key(&path))
        }
        Ok(EndpointSpec::Peer(target, path)) => (target.endpoint_prefix(), path_key(&path)),
        Ok(EndpointSpec::Saved(url)) => {
            if let Some((proto, user, host, port, path)) = parse_remote_url(&url) {
                (
                    format!(
                        "{}://{}@{}:{}",
                        proto.as_str(),
                        user,
                        host.trim_matches(['[', ']']).to_ascii_lowercase(),
                        port
                    ),
                    path_key(&path),
                )
            } else {
                (url, String::new())
            }
        }
        Err(_) => (endpoint.into(), String::new()),
    }
}

pub(super) fn parse_host_port(hostport: &str, protocol: Protocol) -> Option<(String, u16)> {
    let (host, port) = if let Some(rest) = hostport.strip_prefix('[') {
        let (host, tail) = rest.split_once(']')?;
        host.parse::<std::net::Ipv6Addr>().ok()?;
        let port = if tail.is_empty() {
            protocol.default_port()
        } else {
            tail.strip_prefix(':')?.parse().ok()?
        };
        (host.to_string(), port)
    } else if hostport.matches(':').count() > 1 {
        // Accept historical unbracketed IPv6 + explicit port emitted by the picker.
        let (host, port) = hostport.rsplit_once(':')?;
        host.parse::<std::net::Ipv6Addr>().ok()?;
        (host.to_string(), port.parse().ok()?)
    } else if let Some((host, port)) = hostport.rsplit_once(':') {
        (host.to_string(), port.parse().ok()?)
    } else {
        (hostport.to_string(), protocol.default_port())
    };
    if host.is_empty() || host.contains([' ', '\\', '?', '#']) || port == 0 {
        None
    } else {
        Some((host, port))
    }
}

#[cfg(test)]
mod vault_locator_tests {
    use super::{validate_sync_endpoints, EndpointSpec, VAULT_SIDE_REFUSED};

    const SITE: &str = "0123456789abcdef0123456789abcdef";

    /// A compact, comparable form of a parse result.
    fn shape(endpoint: &str) -> String {
        match EndpointSpec::parse(endpoint) {
            Ok(EndpointSpec::Local(path)) => format!("local {path}"),
            Ok(EndpointSpec::Saved(url)) => format!("saved {url}"),
            Ok(EndpointSpec::Drive(path)) => format!("drive {path}"),
            Ok(EndpointSpec::Peer(target, path)) => {
                format!("peer {} {path}", target.endpoint_prefix())
            }
            Ok(EndpointSpec::Vault { site, path }) => format!("vault {site} {path}"),
            Ok(EndpointSpec::VaultStore { site }) => format!("vault-store {site}"),
            Ok(EndpointSpec::Project { project, path }) => format!("project {project} {path}"),
            Err(error) => format!("error {error}"),
        }
    }

    #[test]
    fn vault_task_existing_locators_unchanged() {
        // Every stored form of v0.5.182 parses exactly as before.
        let table = [
            ("/home/anna/Docs", "local /home/anna/Docs"),
            ("C:", "local C:/"),
            (r"C:\Users\anna", r"local C:\Users\anna"),
            (r"\\server\share\dir", r"local \\server\share\dir"),
            ("relative/dir", "local relative/dir"),
            ("x:y", "local x:y"),
            ("a b://x", "local a b://x"),
            ("ab:cd", "error Ungültige Remote-Adresse: ab benötigt ://"),
            (
                "sftp://anna@nas:22/srv/%20a",
                "saved sftp://anna@nas:22/srv/%20a",
            ),
            ("SFTP://anna@nas/srv", "saved sftp://anna@nas/srv"),
            ("ftp://h/x", "saved ftp://h/x"),
            ("ftps://h:990/x", "saved ftps://h:990/x"),
            (
                "webdav://anna@cloud:443/dav",
                "saved webdav://anna@cloud:443/dav",
            ),
            ("smb://anna@nas/daten", "saved smb://anna@nas/daten"),
            ("sftp://", "error Ungültige Remote-Adresse"),
            ("gdrive:///Docs", "drive /Docs"),
            ("gdrive://Docs", "drive /Docs"),
            (
                "share://direct/contact-a/Gate/Sub",
                "peer share://direct/contact-a /Gate/Sub",
            ),
            (
                "http://example.org/x",
                "error Nicht unterstütztes Pfadprotokoll: http",
            ),
            (
                "vaults://x",
                "error Nicht unterstütztes Pfadprotokoll: vaults",
            ),
            ("", "error Leerer oder ungültiger Pfad"),
            ("a\0b", "error Leerer oder ungültiger Pfad"),
            ("/", "local /"),
            ("/tmp/a%20 # ? ", "local /tmp/a%20 # ? "),
            (r"C:\Users\A", r"local C:\Users\A"),
            (r"\\server\share\Ü", r"local \\server\share\Ü"),
            (r"\\?\C:\data", r"local \\?\C:\data"),
            ("/tmp/sftp://literal", "local /tmp/sftp://literal"),
        ];
        for (endpoint, expected) in table {
            assert_eq!(shape(endpoint), expected, "{endpoint:?}");
        }
        validate_sync_endpoints("/a", "/b").unwrap();
        validate_sync_endpoints("sftp://u@h:22/a", "sftp://u@h:22/b").unwrap();
        validate_sync_endpoints("/a", "sftp://u@h:22/a").unwrap();
        assert!(validate_sync_endpoints("/a", "/a/b").is_err());
        assert!(validate_sync_endpoints("gdrive:///a", "gdrive:///a/b").is_err());
        // The remote detection and the test-only local dispatch keep their answers.
        for remote in [
            "sftp://u@h:22/x",
            "webdav://u@h:443/dav",
            "share://direct/c/G",
            "share://direct/contact-a/Gate",
        ] {
            assert!(crate::connect::is_remote_url(remote), "{remote}");
        }
        for local in ["/home/anna", "C:/local", r"\\srv\share"] {
            assert!(!crate::connect::is_remote_url(local), "{local}");
        }
        let (protocol, user, host, port, path) =
            crate::connect::parse_remote_url("sftp://bob@example.com:2222/home/bob").unwrap();
        assert_eq!(protocol, crate::creds::Protocol::Sftp, "sftp URL");
        assert_eq!(
            (user.as_str(), host.as_str(), port, path.as_str()),
            ("bob", "example.com", 2222, "/home/bob"),
            "sftp URL"
        );
        assert!(!crate::connect::is_remote_url("/home/anna"));
        assert!(!crate::vfs::is_remote_root(r"C:\Users"));
        assert!(crate::vfs::is_remote_root("sftp://h/p"));
        assert_eq!(
            crate::vfs::backend_for("/tmp").unwrap().scheme(),
            crate::vfs::Scheme::Local
        );
        assert_eq!(
            crate::connect::local_endpoint_path("/home/anna"),
            Ok(Some("/home/anna".to_string()))
        );
        assert_eq!(
            crate::connect::local_endpoint_path("sftp://u@h:22/x"),
            Ok(None)
        );
        for url in ["sftp://u@[::1]:2222/Docs", "sftp://u@::1:2222/Docs"] {
            let (_, user, host, port, path) = crate::connect::parse_remote_url(url).unwrap();
            assert_eq!(
                (user.as_str(), host.as_str(), port, path.as_str()),
                ("u", "::1", 2222, "/Docs"),
                "{url}"
            );
        }
        assert_eq!(
            crate::connect::parse_remote_url("SFTP://u@[::1]/Docs")
                .unwrap()
                .3,
            22,
            "SFTP default port"
        );
        for input in [
            "webdva://host/Docs",
            "sftp:/host/Docs",
            "share://broken",
            "sftp://",
            "",
        ] {
            assert!(EndpointSpec::parse(input).is_err(), "{input}");
        }
        for input in [
            "sftp://u@host:bad/Docs",
            "sftp://u@/Docs",
            "sftp://u@[::1/Docs",
        ] {
            assert!(crate::connect::parse_remote_url(input).is_none(), "{input}");
        }
        // SMB: protocol name, default port and endpoint recognition.
        assert_eq!(
            crate::creds::Protocol::parse("smb"),
            Some(crate::creds::Protocol::Smb),
            "smb"
        );
        assert_eq!(crate::creds::Protocol::Smb.as_str(), "smb", "smb");
        assert_eq!(crate::creds::Protocol::Smb.default_port(), 445, "smb");
        assert!(crate::creds::Protocol::Smb.is_url(), "smb");
        let smb = "smb://FIRMA\\anna@nas:1445/daten/x";
        assert!(crate::connect::is_remote_url(smb), "smb");
        let (smb_protocol, smb_user, smb_host, smb_port, smb_path) =
            crate::connect::parse_remote_url(smb).unwrap();
        assert_eq!(smb_protocol, crate::creds::Protocol::Smb, "smb");
        assert_eq!(
            (smb_user.as_str(), smb_host.as_str(), smb_port),
            ("FIRMA\\anna", "nas", 1445),
            "smb"
        );
        assert_eq!(smb_path, "/daten/x", "smb");
        crate::connect::validate_sync_endpoints(smb, "/storage/emulated/0/x").unwrap();
        assert!(
            crate::connect::validate_sync_endpoints(smb, "smb://FIRMA\\anna@nas:1445/daten")
                .is_err(),
            "smb"
        );
    }

    #[test]
    fn vault_task_locator_never_reaches_local_backend() {
        let vault = format!("vault://{SITE}/Docs/a.txt");
        let store = format!("vault-store://{SITE}");
        assert_eq!(shape(&vault), format!("vault {SITE} /Docs/a.txt"));
        assert_eq!(shape(&format!("VAULT://{SITE}")), format!("vault {SITE} /"));
        assert_eq!(shape("vault://Mein Tresor/x"), "vault Mein Tresor /x");
        assert_eq!(shape(&store), format!("vault-store {SITE}"));
        assert!(shape("vault:///x").starts_with("error "));
        assert!(shape(&format!("vault-store://{SITE}/x")).starts_with("error "));
        // Never a local path, never the local backend, never a sync side.
        assert_eq!(crate::connect::local_endpoint_path(&vault), Ok(None));
        assert_eq!(crate::connect::local_endpoint_path(&store), Ok(None));
        for locator in [vault.as_str(), store.as_str()] {
            assert!(crate::vfs::backend_for(locator).is_err(), "{locator}");
            assert!(crate::vfs::is_remote_root(locator), "{locator}");
            assert_eq!(
                validate_sync_endpoints(locator, "/home/anna/x"),
                Err(VAULT_SIDE_REFUSED.to_string())
            );
            assert_eq!(
                validate_sync_endpoints("/home/anna/x", locator),
                Err(VAULT_SIDE_REFUSED.to_string())
            );
        }
        // An unknown site resolves to an error, not to a local folder.
        let unknown = "vault://fedcba9876543210fedcba9876543210/x";
        assert!(crate::connect::resolve_endpoint(unknown).is_err());
        let unknown_store = "vault-store://fedcba9876543210fedcba9876543210";
        assert!(crate::connect::resolve_endpoint(unknown_store).is_err());
    }
}
