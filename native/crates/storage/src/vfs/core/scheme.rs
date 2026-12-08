/// Which backend owns a path; independent of its host platform.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Scheme {
    #[default]
    Local,
    Sftp,
    Ftp,
    Webdav,
    Smb,
    GDrive,
    Peer,
    /// The cleartext view of an unlocked Cryptomator vault (`vault://`),
    /// layered over the backend that stores the vault.
    Vault,
    /// The merged view of a Project Sync project (`project://`): this
    /// device's project folder plus the folders of the other devices, read
    /// over Share (plan `docs/plaene/2026-12-08-project-sync` C2). Never a
    /// sync side, mirror target or drive.
    Project,
}
