use std::io;
use std::sync::Arc;
use zeroize::Zeroizing;

pub enum SftpAuth {
    Password(String),
    /// Private key file path + optional passphrase. Constructed by the Connect
    /// dialog (credential store) in the connect-UI step.
    #[allow(dead_code)]
    Key {
        path: String,
        passphrase: Option<String>,
    },
    /// The identities of the running SSH agent (`SSH_AUTH_SOCK`, the Windows
    /// OpenSSH agent or Pageant); no secret is stored.
    Agent,
}

impl std::fmt::Debug for SftpAuth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Password(_) => f.debug_tuple("Password").field(&"[REDACTED]").finish(),
            Self::Key { path, passphrase } => f
                .debug_struct("Key")
                .field("path", path)
                .field(
                    "passphrase",
                    &passphrase.as_ref().map(|_| "[REDACTED]"),
                )
                .finish(),
            Self::Agent => f.write_str("Agent"),
        }
    }
}

impl Drop for SftpAuth {
    fn drop(&mut self) {
        use zeroize::Zeroize;
        match self {
            Self::Password(secret) => secret.zeroize(),
            Self::Key {
                passphrase: Some(secret),
                ..
            } => secret.zeroize(),
            Self::Key {
                passphrase: None, ..
            }
            | Self::Agent => {}
        }
    }
}

pub struct SftpConfig {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub auth: SftpAuth,
    /// Remote start directory (forward-slash, e.g. `/home/user`).
    pub root: String,
}

impl std::fmt::Debug for SftpConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SftpConfig")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("user", &self.user)
            .field("auth", &self.auth)
            .field("root", &self.root)
            .finish()
    }
}

/// The sealed store's password for one login, read fresh each time (never
/// kept in plain text by the channel pool).
pub type PasswordSource = Arc<dyn Fn() -> io::Result<Zeroizing<String>> + Send + Sync>;

/// How the main login got its credentials (security answer E13-S15 (i)).
/// Extra SSH connections for transfers log in again without a person, so they
/// exist only when the main login needed no input either.
#[derive(Clone, Default)]
pub enum SftpLoginOrigin {
    /// A person typed something (password not saved, passphrase, one-time
    /// code), the origin is unknown, or the SSH agent signed: no extra
    /// connections. This is what `SftpBackend::connect` assumes.
    #[default]
    Interactive,
    /// `SftpAuth::Password`, taken from the sealed store without input; the
    /// source returns it again for every extra login.
    StoredPassword(PasswordSource),
    /// `SftpAuth::Key` whose passphrase (if any) came from the sealed store
    /// without input; the backend keeps the decrypted key of the main login.
    StoredKey,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sftp_config_redacts_secrets_in_debug_output() {
        let pw_cfg = SftpConfig {
            host: "nas.example".into(),
            port: 22,
            user: "alice".into(),
            auth: SftpAuth::Password("top-secret-pw".into()),
            root: "/home/alice".into(),
        };
        let pw_dbg = format!("{pw_cfg:?}");
        assert!(!pw_dbg.contains("top-secret-pw"));
        assert!(pw_dbg.contains("[REDACTED]"));

        let key_auth = SftpAuth::Key {
            path: "/home/alice/.ssh/id_ed25519".into(),
            passphrase: Some("key-passphrase-secret".into()),
        };
        let key_dbg = format!("{key_auth:?}");
        assert!(!key_dbg.contains("key-passphrase-secret"));
        assert!(key_dbg.contains("[REDACTED]"));
        assert_eq!(format!("{:?}", SftpAuth::Agent), "Agent");
    }
}
