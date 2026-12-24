use super::prelude::*;

pub(in crate::app) const APP_ERROR_LOG_LIMIT: usize = 200;
pub(in crate::app) use crate::transfer::{TransferProgress, TEMP_SESSION_PID_FILE};

// ─── Own context-menu command IDs (>= shell_menu::OWN_ID_BASE) ─────────────
#[allow(dead_code)]
pub(in crate::app) mod menu_ids {
    pub const COPY: u32 = 0x8000;
    pub const CUT: u32 = 0x8001;
    pub const COPY_PATH: u32 = 0x8002;
    pub const COPY_TO: u32 = 0x8003;
    pub const MOVE_TO: u32 = 0x8004;
    pub const RENAME: u32 = 0x8005;
    pub const TOGGLE_FAV: u32 = 0x8006;
    pub const EXTRACT_ZIP: u32 = 0x8007;
    pub const VIEW_TEXT: u32 = 0x8008;
    pub const FIND_IN_FOLDER: u32 = 0x8009;
    // Background (empty space) menu
    pub const PASTE: u32 = 0x8010;
    pub const NEW_FOLDER: u32 = 0x8011;
    pub const REFRESH: u32 = 0x8012;
    pub const SELECT_ALL: u32 = 0x8013;
    pub const FIND_IN_FILES: u32 = 0x8014;
}

pub(in crate::app) fn next_tab_id() -> u64 {
    static NEXT_TAB_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT_TAB_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// One typed entry in a tab's back/forward navigation stack, retaining both the
/// target path spelling and its remote backend identity (`None` = local).
#[derive(Clone)]
pub(in crate::app) struct NavEntry {
    pub(in crate::app) path: String,
    pub(in crate::app) remote: Option<crate::connect::RemoteState>,
}

/// Everything that belongs to one tab. The ACTIVE tab's state lives directly
/// in the `App` fields (so the rest of the code stays unchanged); inactive
/// tabs park their state here. Switching tabs swaps the field sets.
pub(in crate::app) struct TabState {
    pub(in crate::app) tab_id: u64,
    pub(in crate::app) error_msg: Option<String>,
    pub(in crate::app) drive_binding: Option<super::drive_snapshot::DriveBinding>,
    pub(in crate::app) root_path: String,
    pub(in crate::app) recursive: bool,
    pub(in crate::app) entries: Vec<FileEntry>,
    pub(in crate::app) view: Vec<(usize, u32)>,
    pub(in crate::app) tree: super::recursive_tree::RecursiveView,
    pub(in crate::app) read_access: super::read_access::ReadAccess,
    pub(in crate::app) selection: HashSet<Arc<str>>,
    pub(in crate::app) last_anchor: Option<Arc<str>>,
    pub(in crate::app) cursor: Option<Arc<str>>,
    pub(in crate::app) scan_rx: Option<Receiver<ScanMessage>>,
    pub(in crate::app) scan_handle: Option<ScanHandle>,
    pub(in crate::app) progress: ScanProgress,
    pub(in crate::app) scan_running: bool,
    pub(in crate::app) scan_was_canceled: bool,
    pub(in crate::app) scan_retention: Option<FilterDef>,
    pub(in crate::app) scan_truncated: bool,
    pub(in crate::app) history: Vec<NavEntry>,
    pub(in crate::app) forward: Vec<NavEntry>,
    pub(in crate::app) failed_paths: Vec<(String, String)>,
    pub(in crate::app) view_dirty: bool,
    /// Per-tab remote session (SFTP/FTP/WebDAV). Lives here so opening/closing
    /// another tab can't touch this tab's connection.
    pub(in crate::app) remote: Option<crate::connect::RemoteState>,
    /// Per-tab authenticated network-share connection (kept alive while the tab
    /// browses the UNC path).
    pub(in crate::app) net_conn: Option<crate::net::NetConnection>,
    // ── Per-tab filter / search / sort (so each tab — and each split pane —
    //    filters independently) ──
    pub(in crate::app) filter: FilterDef,
    pub(in crate::app) sort_key: SortKey,
    pub(in crate::app) sort_dir: SortDir,
    pub(in crate::app) text_draft: String,
    pub(in crate::app) ext_draft: String,
    pub(in crate::app) size_min_draft: String,
    pub(in crate::app) size_max_draft: String,
    pub(in crate::app) filter_pending_at: Option<Instant>,
    pub(in crate::app) mtime_min_date: Option<chrono::NaiveDate>,
    pub(in crate::app) mtime_max_date: Option<chrono::NaiveDate>,
    pub(in crate::app) btime_min_date: Option<chrono::NaiveDate>,
    pub(in crate::app) btime_max_date: Option<chrono::NaiveDate>,
}

pub(in crate::app) fn empty_progress() -> ScanProgress {
    ScanProgress {
        scanned: 0,
        bytes: 0,
        errors: 0,
        permission_denied: 0,
        elapsed_ms: 0,
        current_path: String::new(),
    }
}

impl Default for TabState {
    fn default() -> Self {
        Self {
            tab_id: next_tab_id(),
            error_msg: None,
            drive_binding: None,
            root_path: String::new(),
            recursive: false,
            entries: Vec::new(),
            view: Vec::new(),
            tree: Default::default(),
            read_access: Default::default(),
            selection: HashSet::new(),
            last_anchor: None,
            cursor: None,
            scan_rx: None,
            scan_handle: None,
            progress: empty_progress(),
            scan_running: false,
            scan_was_canceled: false,
            scan_retention: None,
            scan_truncated: false,
            history: Vec::new(),
            forward: Vec::new(),
            failed_paths: Vec::new(),
            view_dirty: false,
            remote: None,
            net_conn: None,
            filter: FilterDef::new(),
            sort_key: SortKey::Path,
            sort_dir: SortDir::Asc,
            text_draft: String::new(),
            ext_draft: String::new(),
            size_min_draft: String::new(),
            size_max_draft: String::new(),
            filter_pending_at: None,
            mtime_min_date: None,
            mtime_max_date: None,
            btime_min_date: None,
            btime_max_date: None,
        }
    }
}

/// Cached aggregation for the summary panel — rebuilding this on every frame
/// over a million entries was measurable; now it's rebuilt only when the view
/// changes.
pub(in crate::app) struct SummaryData {
    pub(in crate::app) files: u64,
    pub(in crate::app) dirs: u64,
    pub(in crate::app) bytes: u64,
    pub(in crate::app) oldest: i64,
    pub(in crate::app) newest: i64,
    pub(in crate::app) by_ext: Vec<(String, u64, u64)>,
    pub(in crate::app) top: Vec<(String, String, u64)>,
}

#[derive(Clone)]
pub(in crate::app) struct AppErrorEntry {
    pub(in crate::app) ts: String,
    pub(in crate::app) context: String,
    pub(in crate::app) detail: String,
}

/// One painted cell of the nested treemap. Cached per focus + treemap size so
/// painting (every frame) is cheap; the layout walk only re-runs on drill or
/// resize. Containers (folders we recurse into) are drawn as a dark box with a
/// header; leaves (files, or folders too small to recurse) are filled solid.
#[derive(Clone)]
pub(in crate::app) struct TmCell {
    pub(in crate::app) rect: egui::Rect,
    pub(in crate::app) name: String,
    pub(in crate::app) path: String,
    pub(in crate::app) size: u64,
    pub(in crate::app) allocated: u64,
    /// What the cell's area shows: `allocated` or `size` (`MeasureView`).
    pub(in crate::app) weight: u64,
    /// Text drawn in the cell (made at layout), `None` without room.
    pub(in crate::app) label: Option<String>,
    pub(in crate::app) is_dir: bool,
    pub(in crate::app) container: bool,
    pub(in crate::app) color: Color32,
}

/// A running background analytics scan (dedicated low-memory size walk).
pub(in crate::app) struct AnalyticsScan {
    pub(in crate::app) rx: Receiver<crate::analytics::ScanOutcome>,
    pub(in crate::app) progress: crate::analytics::Progress,
    /// Root being scanned (`/`-normalised), for the progress label.
    pub(in crate::app) root: String,
    pub(in crate::app) started: Instant,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) enum StorageRunState {
    #[default]
    Idle,
    Running,
    Canceled,
    Complete,
    Partial,
    Failed,
}

impl From<crate::analytics::ScanStatus> for StorageRunState {
    fn from(status: crate::analytics::ScanStatus) -> Self {
        match status {
            crate::analytics::ScanStatus::Complete => Self::Complete,
            crate::analytics::ScanStatus::Partial => Self::Partial,
            crate::analytics::ScanStatus::Failed => Self::Failed,
            crate::analytics::ScanStatus::Canceled => Self::Canceled,
        }
    }
}

#[derive(Clone)]
pub(in crate::app) enum StorageScanSource {
    Local {
        root: String,
    },
    Remote {
        backend: crate::vfs::BackendHandle,
        root: String,
        label: String,
        endpoint_prefix: Option<String>,
        account: Option<String>,
        host_volume: Option<crate::analytics::VolumeUsage>,
        host_platform: Option<crate::analytics::PlatformFigures>,
    },
}

impl StorageScanSource {
    pub(in crate::app) fn local(root: impl Into<String>) -> Self {
        Self::Local {
            root: normalize_storage_root(root.into()),
        }
    }

    pub(in crate::app) fn remote(
        backend: crate::vfs::BackendHandle,
        root: impl Into<String>,
        label: impl Into<String>,
    ) -> Self {
        Self::remote_at(backend, root, label, None, None)
    }

    pub(in crate::app) fn remote_at(
        backend: crate::vfs::BackendHandle,
        root: impl Into<String>,
        label: impl Into<String>,
        endpoint_prefix: Option<String>,
        account: Option<String>,
    ) -> Self {
        let root = root.into();
        let trimmed = root.trim_end_matches('/');
        Self::Remote {
            backend,
            // Backslashes can be literal remote names; only local roots use
            // the platform path normalisation above.
            root: if root.is_empty() {
                String::new()
            } else if trimmed.is_empty() {
                "/".into()
            } else {
                trimmed.into()
            },
            label: label.into(),
            endpoint_prefix,
            account,
            host_volume: None,
            host_platform: None,
        }
    }

    pub(in crate::app) fn root(&self) -> &str {
        match self {
            Self::Local { root } | Self::Remote { root, .. } => root,
        }
    }

    pub(in crate::app) fn display(&self) -> String {
        match self {
            Self::Local { root } => root.clone(),
            Self::Remote { root, label, .. } if label.is_empty() => root.clone(),
            Self::Remote { root, label, .. } => format!("{} · {}", label, root),
        }
    }

    pub(in crate::app) fn is_remote(&self) -> bool {
        matches!(self, Self::Remote { .. })
    }
}

fn normalize_storage_root(root: String) -> String {
    let normalized = super::local_path_text(std::path::Path::new(&root));
    if normalized.trim().is_empty() {
        return String::new();
    }
    let trimmed = normalized.trim_end_matches('/');
    if trimmed.is_empty() {
        "/".to_string()
    } else if trimmed.len() == 2 && trimmed.as_bytes()[1] == b':' {
        format!("{trimmed}/")
    } else {
        trimmed.to_string()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum AnalyticsPanel {
    Treemap,
    Reclaim,
}

pub(in crate::app) struct ReclaimScan {
    pub(in crate::app) rx: Receiver<ReclaimScanOutcome>,
    pub(in crate::app) progress: crate::analytics::ReclaimProgress,
    pub(in crate::app) root: String,
    pub(in crate::app) started: Instant,
}

pub(in crate::app) struct ReclaimScanOutcome {
    pub(in crate::app) report: Option<crate::analytics::ReclaimReport>,
    pub(in crate::app) status: StorageRunState,
    pub(in crate::app) issues: Vec<String>,
    pub(in crate::app) suppressed_issues: u64,
}

/// Keyboard actions are collected inside the input closure and executed
/// afterwards — calling back into egui (clipboard, repaint) from within
/// `input_mut` can deadlock the context lock.
pub(in crate::app) enum KbdAct {
    RecursiveArrow(bool),
    SelectAll,
    CopyPathsText,
    TrashSel,
    ClearSel,
    Rescan,
    Back,
    Forward,
    Up,
    ToggleRecursive,
    NewTab,
    CloseTab,
    NextTab,
    PrevTab,
    NewFolder,
    RenameSel,
    PathEdit,
    Move(isize, bool),
    MoveToEnd(bool, bool), // (to_end, shift)
    Open,
    Properties,
    PermanentDelete,
    RevealInExplorer,
    InvertSelection,
    FocusSearch,
    FocusFilter,
    ToggleHelp,
    ToggleSplit,
    StarCurrent,
    /// Alt+1..9: jump to tab N (Alt+9 = last tab).
    SelectTab(usize),
    /// Ctrl+Shift+F: „In Dateien suchen“.
    FindInFiles,
    /// F3 with one file selected: the text view („Ansehen“).
    ViewFile,
}

#[cfg(test)]
mod storage_scan_tests {
    use super::*;

    #[test]
    fn storage_roots_preserve_real_roots_without_path_inference() {
        assert_eq!(StorageScanSource::local("/").root(), "/");
        assert_eq!(StorageScanSource::local("").root(), "");
        assert_eq!(StorageScanSource::local("C:").root(), "C:/");
        assert_eq!(StorageScanSource::local("/tmp/data/").root(), "/tmp/data");
    }

    #[test]
    fn scan_status_maps_to_explicit_terminal_state() {
        assert_eq!(
            StorageRunState::from(crate::analytics::ScanStatus::Canceled),
            StorageRunState::Canceled
        );
        assert_eq!(
            StorageRunState::from(crate::analytics::ScanStatus::Partial),
            StorageRunState::Partial
        );
    }

    #[test]
    fn tab_ids_are_monotonic_and_nav_entries_preserve_backend_presence() {
        let first = next_tab_id();
        let second = next_tab_id();
        assert!(second > first);

        let local = NavEntry {
            path: "/home/user".into(),
            remote: None,
        };
        assert_eq!(local.path, "/home/user");
        assert!(local.remote.is_none());
    }
}
