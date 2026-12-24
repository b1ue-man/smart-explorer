//! Selection actions retain the active backend. Never infer one from a path.
use crate::app::prelude::*;
use crate::app::transfer_route::{is_remote_destination_locator, TransferPlace};
use crate::app::*;
use crate::connect::RemoteState;
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Weak;

/// Only callers with local provenance (local listing, Quick Share receipt)
/// may use this adapter. In particular, do not consult the selected tab here.
pub(super) fn local_shell_path(path: &str) -> bool {
    if path.is_empty() || path.trim_start() != path || path.contains('\0') {
        return false;
    }
    // A drive prefix alone still depends on that drive's working directory.
    if let [drive, b':', tail @ ..] = path.as_bytes() {
        if drive.is_ascii_alphabetic() && !matches!(tail.first(), Some(b'/' | b'\\')) {
            return false;
        }
    }
    !is_remote_destination_locator(path) && is_local_path(path)
}

#[derive(Clone, Copy)]
pub(super) enum Place<'a> {
    Local,
    Remote(&'a RemoteState),
}

impl<'a> From<Option<&'a RemoteState>> for Place<'a> {
    fn from(remote: Option<&'a RemoteState>) -> Self {
        remote.map_or(Self::Local, Self::Remote)
    }
}

pub(super) struct Object {
    pub(super) path: Arc<str>,
    id: Option<Arc<str>>,
}

impl Object {
    pub(super) fn entry(entry: &FileEntry) -> Self {
        Self {
            path: entry.path.clone(),
            id: entry.id.clone(),
        }
    }

    pub(super) fn folder(path: &str) -> Self {
        Self {
            path: Arc::from(path),
            id: None,
        }
    }

    /// A folder from the omnibox may have no known object ID. Do not
    /// arbitrarily choose between multiple entries with that path.
    pub(super) fn position(&self, rows: &[(usize, u32)], entries: &[FileEntry]) -> Option<usize> {
        let mut matches = entries.iter().enumerate().filter(|(_, entry)| {
            self.path == entry.path && (self.id.is_none() || self.id == entry.id)
        });
        let (index, _) = matches.next()?;
        if matches.next().is_some() {
            return None;
        }
        rows.iter().position(|&(i, _)| i == index)
    }
}

pub(super) enum Reveal {
    Local,
    Current,
    Root,
    Parent(String),
}

impl Place<'_> {
    /// Presentation only. The caller strips opaque selection IDs, not
    /// backend prefixes, and the host supplies only its own conventions.
    pub(super) fn paths_for_copy<P: AsRef<str>>(
        self,
        paths: impl IntoIterator<Item = P>,
        line_ending: &str,
        format_local: impl Fn(&str) -> String,
    ) -> String {
        let mut text = String::new();
        for (index, path) in paths.into_iter().enumerate() {
            if index != 0 {
                text.push_str(line_ending);
            }
            match self {
                Self::Local => text.push_str(&format_local(path.as_ref())),
                Self::Remote(_) => text.push_str(path.as_ref()),
            }
        }
        text
    }

    pub(super) fn reveal(self, root: &str, path: &str) -> Option<Reveal> {
        match self {
            Self::Local => {
                (!is_remote_destination_locator(root) && local_shell_path(path))
                    .then_some(Reveal::Local)
            }
            Self::Remote(_) if path.trim_end_matches('/').is_empty() => Some(Reveal::Root),
            Self::Remote(_) => {
                let parent = crate::app::scanning::remote_parent_n(path, 1)?;
                Some(if parent.trim_end_matches('/') == root.trim_end_matches('/') {
                    Reveal::Current
                } else {
                    Reveal::Parent(parent)
                })
            }
        }
    }

    pub(super) fn read_only(self) -> bool {
        match self {
            Self::Local => false,
            Self::Remote(remote) => {
                remote.zip_return.is_some()
                    || remote.backend.delete_disposition()
                        == crate::vfs::DeleteDisposition::Unsupported
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct DropOverlayHint {
    pub(in crate::app) primary: String,
    pub(in crate::app) secondary: Option<String>,
    pub(in crate::app) blocked: bool,
}

impl DropOverlayHint {
    fn blocked(reason: &str) -> Self {
        Self {
            primary: reason.to_owned(),
            secondary: None,
            blocked: true,
        }
    }

    pub(super) fn external(
        target: Option<(TransferPlace, String)>,
        shift_held: bool,
        read_only: bool,
    ) -> Self {
        let Some((place, path)) = target else {
            return Self::blocked("Ablegen nur in einem geöffneten Ordner möglich.");
        };
        if shift_held && !place.is_local() {
            return Self::blocked("Verschieben nicht möglich – es wird nichts übertragen.");
        }
        if read_only {
            return Self::blocked("Ziel ist schreibgeschützt.");
        }
        if place.is_local() {
            Self {
                primary: format!("Hier ablegen → {path}"),
                secondary: Some("Umschalt = verschieben".into()),
                blocked: false,
            }
        } else {
            Self {
                primary: format!("Hierher kopieren → {} · {path}", place.label),
                secondary: Some("Verschieben ist für dieses Ziel nicht verfügbar.".into()),
                blocked: false,
            }
        }
    }
}

/// The UI thread owns selection and scan consumption. Keep only the latest
/// reveal and never keep a connection alive for it. A scan replacement or
/// cancellation sets that scan's own cancel flag before dropping the handle.
struct PendingReveal {
    tab: u64,
    backend: Weak<dyn crate::vfs::Backend>,
    connection: Option<String>,
    parent: String,
    generation: Arc<AtomicBool>,
    object: Object,
}

thread_local! {
    static PENDING: Cell<Option<PendingReveal>> = const { Cell::new(None) };
}

pub(super) fn forget_reveal() {
    PENDING.set(None);
}

pub(super) fn defer_reveal(app: &App, parent: String, object: Object) -> bool {
    let (Some(remote), Some(handle)) = (&app.remote, &app.scan_handle) else {
        return false;
    };
    if !app.scan_running || app.root_path != parent {
        return false;
    }
    let pending = PendingReveal::new(app.tab_id, remote, parent, handle.cancel.clone(), object);
    PENDING.set(Some(pending));
    true
}

impl PendingReveal {
    fn new(
        tab: u64,
        remote: &RemoteState,
        parent: String,
        generation: Arc<AtomicBool>,
        object: Object,
    ) -> Self {
        Self {
            tab,
            backend: Arc::downgrade(&remote.backend),
            connection: remote.endpoint_prefix.clone(),
            parent,
            generation,
            object,
        }
    }

    fn still_current(
        &self,
        tab: u64,
        parent: &str,
        remote: &RemoteState,
        active: Option<&Arc<AtomicBool>>,
    ) -> bool {
        self.tab == tab
            && self.parent == parent
            && self.backend.ptr_eq(&Arc::downgrade(&remote.backend))
            && self.connection == remote.endpoint_prefix
            && !self.generation.load(Ordering::Relaxed)
            && active.is_none_or(|current| Arc::ptr_eq(current, &self.generation))
    }
}

/// Runs after rows are rebuilt, including streamed batches. The terminal
/// drain takes scan_handle before recompute_view; the cancel flag survives.
pub(super) fn completed_reveal(app: &mut App) -> Option<Object> {
    let request = PENDING.take()?;
    if app.scan_was_canceled || !app.selection.is_empty() || app.cursor.is_some() {
        return None;
    }
    let Some(remote) = &app.remote else {
        if request.tab == app.tab_id
            && request.parent == app.root_path
            && !request.generation.load(Ordering::Relaxed)
        {
            app.error_msg
                .get_or_insert_with(|| "Verbindung nicht mehr verfügbar.".into());
        }
        return None;
    };
    let active = app.scan_handle.as_ref().map(|handle| &handle.cancel);
    if !request.still_current(app.tab_id, &app.root_path, remote, active) {
        return None;
    }
    if app.scan_running {
        PENDING.set(Some(request));
        return None;
    }
    Some(request.object)
}

#[cfg(test)]
pub(super) mod fixtures {
    use super::*;

    pub(in crate::app::view_selection) fn remote() -> RemoteState {
        RemoteState {
            backend: Arc::new(crate::vfs::LocalBackend::new("/")),
            label: "Archiv".into(),
            agent_version: None,
            zip_return: None,
            sftp: None,
            account: None,
            endpoint_prefix: Some("sftp://host".into()),
        }
    }

    pub(in crate::app::view_selection) fn entry(id: &str) -> FileEntry {
        FileEntry {
            path: "/tmp/x".into(),
            parent: "/tmp".into(),
            name: "x".into(),
            ext: "".into(),
            size: 23,
            mtime_ms: 0,
            btime_ms: 0,
            is_dir: false,
            is_symlink: false,
            hidden: false,
            system: false,
            depth: 1,
            id: Some(id.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::{entry, remote};
    use super::*;

    #[test]
    fn g_desk_3_reveal_binds_tab_backend_connection_generation_and_object() {
        let a = remote();
        let b = remote();
        let target = Place::Remote(&a);
        assert!(matches!(
            target.reveal("/tmp", "/tmp/x"),
            Some(Reveal::Current)
        ));
        assert!(matches!(target.reveal("/", "/"), Some(Reveal::Root)));
        assert!(matches!(
            target.reveal("/", r"/tmp/a\b/x"),
            Some(Reveal::Parent(parent)) if parent == r"/tmp/a\b"
        ));
        assert!(matches!(
            target.reveal("/tmp", "/tmp"),
            Some(Reveal::Parent(parent)) if parent == "/"
        ));
        assert!(matches!(
            Place::Local.reveal("C:/tmp", "C:/tmp/x"),
            Some(Reveal::Local)
        ));
        // A Quick Share receipt is checked on its own merits, not by tab.
        assert!(local_shell_path(r"\\server\share\x"));
        for path in ["sftp://host/tmp/x", "vault://a/x", "C:x", "relative"] {
            assert!(!local_shell_path(path), "{path}");
        }
        let entries = [entry("one"), entry("two")];
        let rows = [(0, 0), (1, 0)];
        let generation = Arc::new(AtomicBool::new(false));
        let pending = PendingReveal::new(
            7,
            &a,
            "/tmp".into(),
            generation.clone(),
            Object::entry(&entries[1]),
        );
        assert!(pending.still_current(7, "/tmp", &a, Some(&generation)));
        assert!(pending.still_current(7, "/tmp", &a, None));
        assert!(!pending.still_current(8, "/tmp", &a, None));
        assert!(!pending.still_current(7, "/", &a, None));
        assert!(!pending.still_current(7, "/tmp", &b, None));
        let mut changed = a.clone();
        changed.endpoint_prefix = Some("sftp://second".into());
        assert!(!pending.still_current(7, "/tmp", &changed, None));
        let replacement = Arc::new(AtomicBool::new(false));
        assert!(!pending.still_current(7, "/tmp", &a, Some(&replacement)));
        generation.store(true, Ordering::Relaxed);
        assert!(!pending.still_current(7, "/tmp", &a, None));
        assert_eq!(pending.object.position(&rows, &entries), Some(1));
        assert_eq!(pending.object.position(&[(1, 0), (0, 0)], &entries), Some(0));
        assert_eq!(pending.object.position(&rows[..1], &entries), None);
        assert_eq!(Object::folder("/tmp/x").position(&rows, &entries), None);
    }

    #[test]
    fn g_desk_3_copy_paths_keeps_literals_prefixes_and_host_line_endings() {
        let windows = |path: &str| path.replace('/', "\\");
        assert_eq!(
            Place::Local.paths_for_copy(["C:/x", "//server/share/y"], "\r\n", windows),
            "C:\\x\r\n\\\\server\\share\\y"
        );
        let posix = [r"/tmp/a\b", "/tmp/ü "];
        assert_eq!(
            Place::Local.paths_for_copy(posix, "\n", str::to_owned),
            "/tmp/a\\b\n/tmp/ü "
        );
        let session = remote();
        let original = [r"/a\b", "sftp://host/ordner/y"];
        for ending in ["\r\n", "\n"] {
            assert_eq!(
                Place::Remote(&session).paths_for_copy(original, ending, windows),
                original.join(ending)
            );
        }
        let keys = [entry("one").key(), entry("two").key()];
        assert_eq!(
            Place::Remote(&session).paths_for_copy(
                keys.iter().map(|key| sel_key_path(key)),
                "\n",
                windows,
            ),
            "/tmp/x\n/tmp/x"
        );
    }

    #[test]
    fn g_desk_3_external_drop_describes_target_and_blocks_remote_shift() {
        let hint = DropOverlayHint::external;
        let local = Some((TransferPlace::local(), "/tmp".to_owned()));
        let remote = Some((
            TransferPlace::remote(remote().backend.clone(), "Archiv"),
            "/tmp".to_owned(),
        ));
        let local_hint = hint(local, true, false);
        assert_eq!(local_hint.primary, "Hier ablegen → /tmp");
        assert_eq!(
            local_hint.secondary.as_deref(),
            Some("Umschalt = verschieben")
        );
        assert!(!local_hint.blocked);
        let copy = hint(remote.clone(), false, false);
        assert_eq!(copy.primary, "Hierher kopieren → Archiv · /tmp");
        assert_eq!(
            copy.secondary.as_deref(),
            Some("Verschieben ist für dieses Ziel nicht verfügbar.")
        );
        assert!(!copy.blocked);
        for (blocked, expected) in [
            (
                hint(None, false, false),
                "Ablegen nur in einem geöffneten Ordner möglich.",
            ),
            (
                hint(remote.clone(), false, true),
                "Ziel ist schreibgeschützt.",
            ),
            (
                hint(remote, true, false),
                "Verschieben nicht möglich – es wird nichts übertragen.",
            ),
        ] {
            assert!(blocked.blocked);
            assert_eq!(blocked.primary, expected);
            assert_eq!(blocked.secondary, None);
        }
    }
}
