use crate::creds::{Protocol, SavedConnection};

/// Normalize a remote root path to an absolute path.
pub(super) fn norm_root(r: &str) -> String {
    let t = r;
    if t.is_empty() {
        "/".to_string()
    } else if t.starts_with('/') {
        t.to_string()
    } else {
        format!("/{t}")
    }
}

/// Percent-encode a URL userinfo component (FTP URLs).
pub(super) fn enc(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

/// `proto://user@host:port` for URL protocols (sftp/ftp/ftps/webdav/smb); `None` for
/// a local share. The stable per-connection prefix used to key favourites/prefs.
pub(super) fn ep_prefix(form: &crate::connect::ConnectForm, port: u16) -> Option<String> {
    if form.protocol.is_url() {
        Some(format!(
            "{}://{}@{}:{}",
            form.protocol.as_str(),
            form.user.trim(),
            form.host.trim(),
            port
        ))
    } else {
        None
    }
}

/// Split a remote endpoint URL into its matching saved connection + the path
/// part, so a favourite/endpoint can be re-opened.
pub fn saved_and_path(url: &str) -> Option<(SavedConnection, String)> {
    let connections = crate::creds::load_connections();
    let (connection, path) = super::location::saved_location(&connections, url)?;
    Some((connection.clone(), path))
}

/// Is this endpoint a non-local URL (`sftp://...`, `ftp://...`, `ftps://...`,
/// `webdav://...`, `smb://...`, `gdrive://...`, `share://...`, `vault://...`,
/// `vault-store://...`, `project://...`) rather than a local/UNC path? Used by
/// the sync runner and the in-app picker to decide whether a non-local backend
/// or saved connection must be opened.
pub fn is_remote_url(s: &str) -> bool {
    let trimmed = s.trim_start();
    match super::location::EndpointSpec::parse(trimmed) {
        Ok(super::location::EndpointSpec::Local(_)) => false,
        Ok(_) => true,
        Err(_) => {
            if trimmed.starts_with('/')
                || trimmed.starts_with('\\')
                || (trimmed.as_bytes().get(1) == Some(&b':')
                    && trimmed.as_bytes()[0].is_ascii_alphabetic())
            {
                return false;
            }
            let Some((scheme, _)) = trimmed.split_once("://") else {
                return false;
            };
            matches!(
                scheme.to_ascii_lowercase().as_str(),
                "sftp"
                    | "ftp"
                    | "ftps"
                    | "webdav"
                    | "smb"
                    | "gdrive"
                    | "share"
                    | crate::vault::VAULT_SCHEME
                    | crate::vault::VAULT_STORE_SCHEME
                    | crate::project::PROJECT_SCHEME
            )
        }
    }
}

/// Build the `gdrive://` endpoint string for a chosen Drive folder.
#[allow(dead_code)]
pub fn gdrive_endpoint(path: &str) -> String {
    let p = path.trim_start_matches('/');
    format!("gdrive:///{}", p)
}

/// Parse `proto://user@host:port/path` -> its parts (path keeps its leading `/`).
pub fn parse_remote_url(s: &str) -> Option<(Protocol, String, String, u16, String)> {
    let s = s.trim_start();
    let (scheme, rest) = s.split_once("://")?;
    let proto = Protocol::parse(&scheme.to_ascii_lowercase())?;
    if !proto.is_url() {
        return None;
    }
    // rest = user@host:port/path  (path optional)
    let (authority, path) = match rest.find('/') {
        Some(i) => (&rest[..i], rest[i..].to_string()),
        None => (rest, "/".to_string()),
    };
    let (user, hostport) = match authority.rsplit_once('@') {
        Some((u, hp)) => (u.to_string(), hp),
        None => (String::new(), authority),
    };
    let (host, port) = super::location::parse_host_port(hostport, proto)?;
    Some((
        proto,
        user,
        host,
        port,
        if path.is_empty() { "/".into() } else { path },
    ))
}

/// Build the saved-connection-backed endpoint URL for a chosen remote folder.
#[allow(dead_code)]
pub fn remote_endpoint(c: &SavedConnection, path: &str) -> String {
    let p = if path.is_empty() { "/" } else { path };
    format!(
        "{}://{}@{}:{}{}",
        c.protocol.as_str(),
        c.user,
        c.host,
        c.port,
        p
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creds::AuthKind;

    #[test]
    fn remote_endpoint_builds_url() {
        let c = SavedConnection {
            protocol: Protocol::Sftp,
            host: "h".into(),
            port: 22,
            user: "u".into(),
            auth: AuthKind::Password,
            root: "/".into(),
            label: String::new(),
            use_agent: false,
        };
        assert_eq!(remote_endpoint(&c, "/data"), "sftp://u@h:22/data");
    }

    #[test]
    fn norm_root_rules() {
        assert_eq!(norm_root(""), "/");
        assert_eq!(norm_root("home/u"), "/home/u");
        assert_eq!(norm_root("/srv"), "/srv");
        assert_eq!(norm_root("/x  "), "/x  ");
    }

    #[test]
    fn enc_userinfo() {
        assert_eq!(enc("user"), "user");
        assert_eq!(enc("a@b:c/d"), "a%40b%3Ac%2Fd");
    }

    #[test]
    fn is_remote_url_classifies_vault_store_and_project_locators() {
        for remote in [
            "sftp://alice@nas:22/srv",
            "ftp://nas/pub",
            "ftps://nas:990/pub",
            "webdav://alice@cloud:443/dav",
            "smb://alice@nas/share",
            "gdrive:///Docs",
            "share://direct/contact-a/Gate",
            "vault://0123456789abcdef0123456789abcdef/Docs",
            "VAULT://Mein Tresor/Akten",
            "vault-store://0123456789abcdef0123456789abcdef",
            "project://ProjektA/Docs",
        ] {
            assert!(is_remote_url(remote), "{remote}");
        }
        for non_remote in [
            "/home/alice/Docs",
            "/tmp/sftp://literal",
            r"C:\Users\alice",
            r"\\server\share\dir",
            "relative/path",
            "http://example.org/x",
            "vaults://unknown",
            "",
        ] {
            assert!(!is_remote_url(non_remote), "{non_remote}");
        }
    }
}
