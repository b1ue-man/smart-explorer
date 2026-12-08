//! Location strings (api.md §2): desktop endpoints plus the app-internal
//! `zip://<archive>!/<inner>` and `trash://`. A location is `prefix + path`,
//! where `path` is the backend path and `prefix` names the connection;
//! for `vault://<SITE>/<path>` the prefix names the vault site, for
//! `project://<PROJECT>/<path>` the project as written.
use super::error::ApiError;
use crate::share::PeerOpenTarget;

pub(crate) const TRASH_LOCATION: &str = "trash://";
const ZIP_SCHEME: &str = "zip://";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LocKind {
    Local,
    Sftp,
    Ftp,
    Ftps,
    Webdav,
    Smb,
    GDrive,
    Share,
    Zip,
    Trash,
    /// The cleartext view of an unlocked vault (`vault://<SITE>/…`).
    Vault,
    /// The merged view of a project (`project://<PROJECT>/[@<DEVICE>/]…`).
    Project,
}

impl LocKind {
    /// The `backend` value of `fs.list`.
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            LocKind::Local => "local",
            LocKind::Sftp => "sftp",
            LocKind::Ftp => "ftp",
            LocKind::Ftps => "ftps",
            LocKind::Webdav => "webdav",
            LocKind::Smb => "smb",
            LocKind::GDrive => "gdrive",
            LocKind::Share => "share",
            LocKind::Zip => "zip",
            LocKind::Trash => "trash",
            LocKind::Vault => "vault",
            LocKind::Project => "project",
        }
    }
}

/// A parsed location.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Loc {
    pub kind: LocKind,
    /// Everything before the backend path (empty for local paths).
    pub prefix: String,
    /// Absolute forward-slash backend path, no trailing slash except `/`.
    pub path: String,
}

impl Loc {
    pub(crate) fn parse(location: &str) -> Result<Self, ApiError> {
        // Only leading blanks go: trailing ones belong to the last name
        // ("Bericht " is not "Bericht").
        let location = location.trim_start();
        if location.is_empty() || location.contains('\0') {
            return Err(ApiError::invalid("Leerer oder ungültiger Ort"));
        }
        if location.starts_with('/') {
            return Self::with(LocKind::Local, String::new(), location);
        }
        let Some((scheme, rest)) = location.split_once("://") else {
            return Err(ApiError::invalid(format!("Ungültiger Ort: {location}")));
        };
        match scheme.to_ascii_lowercase().as_str() {
            "trash" => Ok(Self {
                kind: LocKind::Trash,
                prefix: TRASH_LOCATION.to_string(),
                path: "/".to_string(),
            }),
            "zip" => {
                let (archive, inner) = split_zip(rest);
                if !archive.starts_with('/') {
                    return Err(ApiError::invalid(
                        "ZIP-Orte brauchen einen lokalen Archivpfad",
                    ));
                }
                let archive = normalize_path(archive)?;
                Self::with(LocKind::Zip, format!("{ZIP_SCHEME}{archive}!"), inner)
            }
            "gdrive" => Self::with(
                LocKind::GDrive,
                "gdrive://".to_string(),
                &format!("/{}", rest.trim_start_matches('/')),
            ),
            "share" => {
                let (target, path) = PeerOpenTarget::from_endpoint(location)
                    .ok_or_else(|| ApiError::invalid("Ungültige Share-Adresse"))?;
                Self::with(LocKind::Share, target.endpoint_prefix(), &path)
            }
            crate::vault::VAULT_SCHEME => {
                let locator =
                    crate::vault::VaultLocator::parse(location).map_err(ApiError::invalid)?;
                Self::with(
                    LocKind::Vault,
                    crate::vault::vault_location(&locator.site, "")
                        .trim_end_matches('/')
                        .to_string(),
                    &locator.path,
                )
            }
            // The merged view of a project (plan 2026-12-08-project-sync C2):
            // the prefix names the project as written, the path keeps the
            // `@<DEVICE>` segment like the desktop resolver's view path.
            crate::project::PROJECT_SCHEME => {
                let locator = crate::project::parse_locator(location).map_err(project_error)?;
                Self::with(
                    LocKind::Project,
                    format!("{}://{}", crate::project::PROJECT_SCHEME, locator.project),
                    &crate::project::view_path(&locator),
                )
            }
            scheme @ ("sftp" | "ftp" | "ftps" | "webdav" | "smb") => {
                let kind = match scheme {
                    "sftp" => LocKind::Sftp,
                    "ftp" => LocKind::Ftp,
                    "ftps" => LocKind::Ftps,
                    "smb" => LocKind::Smb,
                    _ => LocKind::Webdav,
                };
                let (authority, path) = match rest.find('/') {
                    Some(index) => (&rest[..index], &rest[index..]),
                    None => (rest, "/"),
                };
                if authority.is_empty() {
                    return Err(ApiError::invalid("Ungültige Remote-Adresse"));
                }
                Self::with(kind, format!("{scheme}://{authority}"), path)
            }
            other => Err(ApiError::invalid(format!(
                "Nicht unterstütztes Pfadprotokoll: {other}"
            ))),
        }
    }

    fn with(kind: LocKind, prefix: String, path: &str) -> Result<Self, ApiError> {
        Ok(Self {
            kind,
            prefix,
            path: normalize_path(path)?,
        })
    }

    /// The location string.
    pub(crate) fn location(&self) -> String {
        match self.kind {
            LocKind::Trash => TRASH_LOCATION.to_string(),
            _ => format!("{}{}", self.prefix, self.path),
        }
    }

    /// The location of another backend path on the same connection.
    pub(crate) fn at(&self, path: &str) -> String {
        format!("{}{}", self.prefix, path)
    }

    pub(crate) fn child(&self, name: &str) -> String {
        self.at(&join(&self.path, name))
    }

    /// The last path segment (empty at a root).
    pub(crate) fn name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or("")
    }

    pub(crate) fn is_root(&self) -> bool {
        self.path == "/"
    }

    /// The cleartext view of a vault (`vault://<SITE>/…`).
    pub(crate) fn is_vault(&self) -> bool {
        self.kind == LocKind::Vault
    }

    pub(crate) fn is_local(&self) -> bool {
        self.kind == LocKind::Local
    }

    pub(crate) fn is_app_internal(&self) -> bool {
        matches!(self.kind, LocKind::Zip | LocKind::Trash)
    }

    /// The archive path of a `zip://` location.
    pub(crate) fn zip_archive(&self) -> Option<&str> {
        if self.kind != LocKind::Zip {
            return None;
        }
        self.prefix
            .strip_prefix(ZIP_SCHEME)
            .and_then(|rest| rest.strip_suffix('!'))
    }

    /// The parent location; an archive root leads back to the archive's folder.
    pub(crate) fn parent(&self) -> Option<String> {
        if self.kind == LocKind::Trash {
            return None;
        }
        if self.is_root() {
            return self.zip_archive().and_then(parent_path).map(str::to_string);
        }
        parent_path(&self.path).map(|parent| self.at(parent))
    }

    /// The favourites key in the desktop format (`location_key`).
    pub(crate) fn favorite_key(&self) -> String {
        match self.kind {
            LocKind::Local => crate::connect::location_key(None, &self.path),
            _ => crate::connect::location_key(Some(&self.prefix), &self.path),
        }
    }
}

/// A `project://` locator the engine refuses.
fn project_error(error: String) -> ApiError {
    ApiError::invalid(format!("Ungültiger Projektort: {error}"))
}

/// `true` for `zip://` and `trash://` locations, which never enter desktop
/// formats (favourites, recent, sync jobs, share exports).
pub(crate) fn is_app_internal(location: &str) -> bool {
    let lower = location.trim_start().to_ascii_lowercase();
    lower.starts_with(ZIP_SCHEME) || lower.starts_with(TRASH_LOCATION)
}

/// A `zip://` location for the root of a local archive.
pub(crate) fn zip_location(archive: &str) -> String {
    format!("{ZIP_SCHEME}{archive}!/")
}

/// Splits `<archive>!/<inner>` after the archive: at the first `!/` (or the
/// final `!`) that follows a `.zip` name, so a folder like `Wichtig!` stays
/// part of the archive path; other archive names split at the first `!/`.
fn split_zip(rest: &str) -> (&str, &str) {
    let after_zip = rest
        .match_indices("!/")
        .map(|(index, _)| index)
        .find(|&index| is_zip_name(&rest[..index]));
    if let Some(index) = after_zip {
        return (&rest[..index], &rest[index + 1..]);
    }
    let bare = rest.strip_suffix('!');
    if let Some(archive) = bare.filter(|archive| is_zip_name(archive)) {
        return (archive, "/");
    }
    match rest.find("!/") {
        Some(index) => (&rest[..index], &rest[index + 1..]),
        None => (bare.unwrap_or(rest), "/"),
    }
}

fn is_zip_name(path: &str) -> bool {
    path.to_ascii_lowercase().ends_with(".zip")
}

pub(crate) fn join(parent: &str, name: &str) -> String {
    if parent.ends_with('/') {
        format!("{parent}{name}")
    } else {
        format!("{parent}/{name}")
    }
}

/// The parent of an absolute path; `None` for `/`.
pub(crate) fn parent_path(path: &str) -> Option<&str> {
    if path == "/" || path.is_empty() {
        return None;
    }
    match path.rfind('/') {
        Some(0) => Some("/"),
        Some(index) => Some(&path[..index]),
        None => None,
    }
}

/// Absolute, no empty/`.`/`..` segments, no trailing slash. Backslashes are
/// literal name characters (Android and Unix remotes allow them).
pub(crate) fn normalize_path(path: &str) -> Result<String, ApiError> {
    let mut parts = Vec::new();
    for part in path.split('/').filter(|part| !part.is_empty()) {
        if part == "." || part == ".." {
            return Err(ApiError::invalid(format!("Ungültiger Pfad: {path}")));
        }
        parts.push(part);
    }
    Ok(format!("/{}", parts.join("/")))
}

/// True when `path` equals `root` or lies below it.
pub(crate) fn is_same_or_below(path: &str, root: &str) -> bool {
    let root = root.trim_end_matches('/');
    path == root
        || root.is_empty()
        || path
            .strip_prefix(root)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// A name the user typed: one non-empty segment without separators.
pub(crate) fn validate_name(name: &str) -> Result<&str, ApiError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(ApiError::invalid("Name ist leer"));
    }
    if trimmed == "." || trimmed == ".." || trimmed.contains(['/', '\\', '\0']) {
        return Err(ApiError::invalid("Name darf keine Pfadtrenner enthalten"));
    }
    if trimmed.len() > 255 {
        return Err(ApiError::invalid("Name ist zu lang"));
    }
    Ok(trimmed)
}

#[cfg(test)]
mod vault_loc_tests {
    use super::{Loc, LocKind};

    const SITE: &str = "0123456789abcdef0123456789abcdef";

    #[test]
    fn vault_task_android_loc_vault_kind() {
        let loc = Loc::parse(&format!("vault://{SITE}/Docs/a.txt")).unwrap();
        assert_eq!(loc.kind, LocKind::Vault);
        assert_eq!(loc.kind.as_str(), "vault");
        assert_eq!(loc.prefix, format!("vault://{SITE}"));
        assert_eq!(loc.path, "/Docs/a.txt");
        assert_eq!(loc.location(), format!("vault://{SITE}/Docs/a.txt"));
        assert_eq!(loc.parent(), Some(format!("vault://{SITE}/Docs")));
        assert_eq!(loc.child("b"), format!("vault://{SITE}/Docs/a.txt/b"));
        assert_eq!(loc.favorite_key(), format!("vault://{SITE}/Docs/a.txt"));
        assert!(!loc.is_local());
        assert!(!loc.is_app_internal());
        let root = Loc::parse(&format!("VAULT://{SITE}")).unwrap();
        assert_eq!((root.kind, root.path.as_str()), (LocKind::Vault, "/"));
        assert_eq!(root.location(), format!("vault://{SITE}/"));
        assert!(Loc::parse("vault:///Docs").is_err());
        assert!(Loc::parse(&format!("vault://{SITE}/../x")).is_err());
        // The storage view is no browsable location of the app.
        assert!(Loc::parse(&format!("vault-store://{SITE}")).is_err());
        // Every other kind parses as before.
        let kinds = [
            ("/storage/emulated/0/DCIM", LocKind::Local),
            ("sftp://anna@nas:22/srv", LocKind::Sftp),
            ("ftp://h/x", LocKind::Ftp),
            ("ftps://h/x", LocKind::Ftps),
            ("webdav://anna@cloud:443/dav", LocKind::Webdav),
            ("smb://anna@nas/daten", LocKind::Smb),
            ("gdrive:///Docs", LocKind::GDrive),
            ("share://direct/contact-a/Gate", LocKind::Share),
            ("zip:///storage/a.zip!/x", LocKind::Zip),
            ("trash://", LocKind::Trash),
        ];
        for (location, kind) in kinds {
            assert_eq!(Loc::parse(location).unwrap().kind, kind, "{location}");
        }
        assert!(Loc::parse("http://example.org/x").is_err());
    }
}

#[cfg(test)]
mod project_loc_tests {
    use super::{Loc, LocKind};

    /// „Projekt öffnen“ on Android (plan C2, C7): `project://` is a place of
    /// the Files tab; its path keeps the `@<DEVICE>` segment of the view.
    #[test]
    fn project_sync_task_android_loc_project_kind() {
        let loc = Loc::parse("project://p-1234/src/main.rs").unwrap();
        assert_eq!(loc.kind, LocKind::Project);
        assert_eq!(loc.kind.as_str(), "project");
        assert_eq!(loc.prefix, "project://p-1234");
        assert_eq!(loc.path, "/src/main.rs");
        assert_eq!(loc.location(), "project://p-1234/src/main.rs");
        assert_eq!(loc.parent(), Some("project://p-1234/src".to_string()));
        assert_eq!(loc.child("a"), "project://p-1234/src/main.rs/a");
        assert_eq!(loc.favorite_key(), "project://p-1234/src/main.rs");
        assert!(!loc.is_local());
        assert!(!loc.is_app_internal());
        let root = Loc::parse("PROJECT://p-1234").unwrap();
        assert_eq!((root.kind, root.path.as_str()), (LocKind::Project, "/"));
        assert_eq!(root.location(), "project://p-1234/");
        assert_eq!(root.parent(), None);
        let device = Loc::parse("project://Demo/@Laptop/src").unwrap();
        assert_eq!(device.prefix, "project://Demo");
        assert_eq!(device.path, "/@Laptop/src");
        assert!(Loc::parse("project:///src").is_err());
        assert!(Loc::parse("project://p-1234/../x").is_err());
    }
}
