use super::bisync_conflicts::{ConflictBulkRun, ConflictResolutionTask};
use super::prelude::*;
use super::*;
use crate::app::shared_platform_helpers::ClipboardVirtualFile;

type FolderSearchRx = Receiver<(u64, Vec<(String, i32)>)>;
type MergeLoadRx = Receiver<Result<MergeUi, String>>;
type MergeApplyRx = Receiver<super::sync_merge_types::MergeApplyResult>;
type JobConnectEndpoints = (
    (crate::vfs::BackendHandle, String),
    (crate::vfs::BackendHandle, String),
);
type JobConnectRx = Receiver<Result<JobConnectEndpoints, String>>;
type FileOpenTask = (Receiver<Result<(String, i64), String>>, OpenMode, PathBuf);
type EditSaveTask = (Receiver<(PathBuf, SaveResult)>, PathBuf);
type RollbackResult = Result<(String, crate::updater::RollbackDownload), String>;
type UnsignedPrompt = super::update_unsigned_ui::UnsignedUpdatePrompt;
type ShareOpenRx =
    Receiver<Result<(String, crate::vfs::BackendHandle, crate::share::ShareStatus), String>>;

#[derive(Clone)]
pub(in crate::app) enum ReadyUpdate {
    Staged(crate::updater::StagedUpdate),
    InstalledRollback {
        version: String,
        executable: PathBuf,
    },
}

impl ReadyUpdate {
    pub(in crate::app) fn version(&self) -> &str {
        match self {
            Self::Staged(bundle) => bundle.version(),
            Self::InstalledRollback { version, .. } => version,
        }
    }
}

pub struct App {
    pub(in crate::app) sync_exit_gate: super::sync_exit_gate::SyncExitGate,
    pub(in crate::app) root_path: String,
    pub(in crate::app) scan_running: bool,
    pub(in crate::app) entries: Vec<FileEntry>,
    /// Visible rows: (entry index, display depth from current root).
    pub(in crate::app) view: Vec<(usize, u32)>,
    pub(in crate::app) tree: super::recursive_tree::RecursiveView,
    pub(in crate::app) read_access: super::read_access::ReadAccess,
    /// Re-reads of what finished transfers changed in this view (M19).
    pub(in crate::app) view_refresh: super::view_refresh::ViewRefresh,
    pub(in crate::app) selection: HashSet<Arc<str>>,
    pub(in crate::app) last_anchor: Option<Arc<str>>,
    /// Keyboard cursor (focused row), moved by arrow keys.
    pub(in crate::app) cursor: Option<Arc<str>>,
    pub(in crate::app) scan_rx: Option<Receiver<ScanMessage>>,
    pub(in crate::app) scan_handle: Option<ScanHandle>,
    pub(in crate::app) progress: ScanProgress,
    pub(in crate::app) scan_was_canceled: bool,
    /// The filter the current recursive listing was pruned with at scan
    /// time (`None` = every visited entry was retained).
    pub(in crate::app) scan_retention: Option<FilterDef>,
    /// The last scan stopped at the bounded budget before visiting everything.
    pub(in crate::app) scan_truncated: bool,

    pub(in crate::app) filter: FilterDef,
    pub(in crate::app) sort_key: SortKey,
    pub(in crate::app) sort_dir: SortDir,

    pub(in crate::app) show_filters: bool,
    pub(in crate::app) show_summary: bool,
    pub(in crate::app) appearance: ui_preferences::Appearance,
    pub(in crate::app) settings: settings_ui::SettingsState,
    /// Effective "directories first" sort for the CURRENT location (classic when
    /// true; false = files+folders mixed by the active key). Set on navigation
    /// from `dir_sort`; the toggle writes back the per-location override.
    pub(in crate::app) dirs_first: bool,
    /// Per-location overrides for `dirs_first` (path → bool), persisted. Folders
    /// not in here use the default (`DEFAULT_DIRS_FIRST`).
    pub(in crate::app) dir_sort: std::collections::HashMap<String, bool>,
    /// Storage-analytics overlay (treemap + breakdowns) is open.
    pub(in crate::app) show_analytics: bool,
    /// Dedicated low-memory size tree for analytics (own scan, not the view).
    pub(in crate::app) analytics_tree: Option<crate::analytics::SizeNode>,
    pub(in crate::app) analytics_source: Option<StorageScanSource>,
    pub(in crate::app) analytics_state: StorageRunState,
    pub(in crate::app) analytics_issues: Vec<crate::analytics::ScanIssue>,
    pub(in crate::app) analytics_suppressed_issues: u64,
    /// Informational scan remarks (aggregation), never a failure.
    pub(in crate::app) analytics_notes: Vec<String>,
    pub(in crate::app) analytics_access: analytics_access::AnalyticsAccess,
    /// In-memory drill position within the tree (segment names from the root).
    pub(in crate::app) analytics_focus: Vec<String>,
    /// A running background analytics scan, if any.
    pub(in crate::app) analytics_scan: Option<AnalyticsScan>,
    /// Measure, cached treemap (cells, mesh), tab and overviews.
    pub(in crate::app) analytics_view: super::analytics_view::AnalyticsView,
    /// (files, dirs) under the current focus, cached.
    pub(in crate::app) analytics_counts: Option<(u64, u64)>,
    pub(in crate::app) analytics_totals: Option<(crate::analytics::ScanSnapshot, f32)>,
    pub(in crate::app) analytics_panel: AnalyticsPanel,
    pub(in crate::app) reclaim_scan: Option<ReclaimScan>,
    pub(in crate::app) reclaim_source: Option<StorageScanSource>,
    pub(in crate::app) reclaim_state: StorageRunState,
    pub(in crate::app) reclaim_issues: Vec<String>,
    pub(in crate::app) reclaim_suppressed_issues: u64,
    pub(in crate::app) reclaim_report: Option<crate::analytics::ReclaimReport>,
    pub(in crate::app) reclaim_selected: HashSet<String>,
    pub(in crate::app) reclaim_large_min_gb: f64,
    pub(in crate::app) reclaim_stale_days: u64,

    pub(in crate::app) recursive: bool,
    pub(in crate::app) history: Vec<String>,
    pub(in crate::app) forward: Vec<String>,

    // ─── Tabs ───────────────────────────────────────────────────────────
    pub(in crate::app) tabs: Vec<TabState>,
    pub(in crate::app) active_tab: usize,
    /// Split-screen: show two tabs side by side. `panes` are the tab indices
    /// in the left/right slots; the focused one equals `active_tab`.
    pub(in crate::app) split: bool,
    pub(in crate::app) panes: [usize; 2],
    /// Which split slot (0 = left, 1 = right) currently has focus. Selecting a
    /// tab in the top bar applies it to THIS pane (not always the left one).
    pub(in crate::app) focused_pane: usize,

    // dialog state
    pub(in crate::app) copy_open: bool,
    pub(in crate::app) copy_mode_pending: CopyMode,
    pub(in crate::app) copy_dest: String,
    pub(in crate::app) copy_preserve: bool,
    pub(in crate::app) copy_conflict: Conflict,

    pub(in crate::app) error_msg: Option<String>,
    pub(in crate::app) notice: Option<(String, std::time::Instant)>,
    pub(in crate::app) failed_paths: Vec<(String, String)>,
    pub(in crate::app) app_errors: Vec<AppErrorEntry>,
    pub(in crate::app) last_logged_error: Option<String>,
    pub(in crate::app) show_errors_dialog: bool,

    // Filter input drafts
    pub(in crate::app) text_draft: String,
    pub(in crate::app) ext_draft: String,
    pub(in crate::app) size_min_draft: String,
    pub(in crate::app) size_max_draft: String,
    /// Debounce: text/ext filter commits this long after the last keystroke.
    pub(in crate::app) filter_pending_at: Option<Instant>,

    // Date filters (calendar pickers)
    pub(in crate::app) mtime_min_date: Option<chrono::NaiveDate>,
    pub(in crate::app) mtime_max_date: Option<chrono::NaiveDate>,
    pub(in crate::app) btime_min_date: Option<chrono::NaiveDate>,
    pub(in crate::app) btime_max_date: Option<chrono::NaiveDate>,

    pub(in crate::app) drive_binding: Option<super::drive_snapshot::DriveBinding>,
    pub(in crate::app) drive_state: super::drive_snapshot::DriveState,
    pub(in crate::app) drives: Vec<String>,
    pub(in crate::app) drive_info: Vec<(String, u64, u64)>, // (root, free, total)
    pub(in crate::app) home: PathBuf,
    pub(in crate::app) recent: Vec<String>,
    /// Starred folders, persisted to favorites.txt. Saved on every mutation.
    pub(in crate::app) favorites: Vec<String>,

    /// Native file-type icon cache (extension-keyed, off-thread extraction).
    pub(in crate::app) icon_cache: crate::icons::IconCache,
    /// Whether the keyboard-shortcut cheat sheet overlay is open.
    pub(in crate::app) show_help: bool,
    /// First-run disclaimer / liability notice (shown until acknowledged).
    pub(in crate::app) show_disclaimer: bool,

    pub(in crate::app) last_view_recompute: Instant,
    /// Entries arrived but the view hasn't been rebuilt yet (throttled during
    /// scans so a 1M-entry stream doesn't trigger a full sort per frame).
    pub(in crate::app) view_dirty: bool,

    // Rubber-band selection
    pub(in crate::app) band_press: Option<(f32, f32)>, // (screen x, screen y) at press
    pub(in crate::app) band_active: bool,
    pub(in crate::app) band_base: HashSet<Arc<str>>,
    /// Set while rendering the NON-focused split pane so its `ui_table` ignores
    /// the rubber-band gesture (which belongs to the focused pane only) —
    /// otherwise one drag-box would select in both panes.
    pub(in crate::app) band_suppressed: bool,
    /// Last time a scroll input arrived — drives a short full-rate repaint tail
    /// so trackpad scrolling glides to a smooth stop (egui smooths the delta
    /// over frames but doesn't request those frames itself).
    pub(in crate::app) last_scroll_at: Option<Instant>,

    // ─── File drag (between tabs/panes; out to Explorer on Windows) ──────
    /// Absolute forward-slash source paths being dragged (empty = no drag).
    pub(in crate::app) drag_files: Vec<String>,
    pub(in crate::app) drag_active: bool,
    /// Backend the drag started from when the source view is remote (None =
    /// local). Lets a drop download/upload/cross-copy as needed.
    pub(in crate::app) drag_src: Option<crate::vfs::BackendHandle>,
    /// Filter that was active in the source view when a drag started. Remote
    /// folder copies use it to expand selected folders like the recursive view.
    pub(in crate::app) drag_filter: Option<(FilterDef, String)>,
    /// Tab the drag started from (drop onto the same tab is a no-op).
    pub(in crate::app) drag_source_tab: usize,
    /// Once we've handed an active drag to the OS (drag-out), don't re-trigger.
    pub(in crate::app) drag_out_started: bool,
    /// Per-frame: rect of each tab's header label, for drop routing.
    pub(in crate::app) tab_header_rects: Vec<(usize, egui::Rect)>,
    /// Per-frame: (tab index, rect) of each split pane, for drop routing.
    pub(in crate::app) pane_rects: Vec<(usize, egui::Rect)>,
    /// Tab index whose `ui_table` is rendering right now (focused tab, or the
    /// parked pane during its swapped render) — so a drag knows its source.
    pub(in crate::app) current_render_tab: usize,
    /// False until we've revealed the window (maximized) after the first paint.
    pub(in crate::app) shown: bool,
    /// Defer updater cleanup and daemon restart until the first frame has
    /// durably acknowledged this replacement process.
    pub(in crate::app) post_update_startup_pending: bool,
    pub(in crate::app) post_update_daemon_at: Option<Instant>,

    pub(in crate::app) pending_scroll_row: Option<usize>,

    // Type-to-jump
    pub(in crate::app) type_jump: String,
    pub(in crate::app) type_jump_at: Instant,

    // Rename dialog: (path fwd-slashes, draft name)
    pub(in crate::app) rename_open: Option<(String, String)>,
    pub(in crate::app) rename_focus: bool,

    // Breadcrumb / path edit
    pub(in crate::app) path_edit_mode: bool,
    pub(in crate::app) path_edit_focus: bool,
    /// Request focus on the folder-search / name-filter fields next frame.
    pub(in crate::app) folder_search_focus: bool,
    pub(in crate::app) name_filter_focus: bool,
    /// Set when Enter in the name-filter pressed with >1 result moved keyboard
    /// focus into the result list. While true, opening a folder with Enter
    /// bounces focus back to the filter (cursorless drill-down). Cleared by a
    /// mouse click, a tab switch, or opening a file.
    pub(in crate::app) search_nav_from_filter: bool,
    /// Per-frame: the name-filter TextEdit just received Enter (set in
    /// `ui_filterbar`, consumed in `update`).
    pub(in crate::app) filter_enter: bool,
    /// Highlighted row in the omnibox dropdown (None = typing, no row picked).
    pub(in crate::app) omni_sel: Option<usize>,
    /// Set when Enter in the omnibox should activate the highlighted dropdown
    /// row (carried alongside `filter_enter` so `update` can dispatch it).
    pub(in crate::app) omni_activate: Option<OmniAction>,
    /// Alt key-overlay (classic accelerator badges) is showing.
    pub(in crate::app) accel_mode: bool,
    /// Alt modifier state last frame, and whether this Alt-hold was "used" as a
    /// modifier (another key/click) — a clean tap toggles the overlay.
    pub(in crate::app) alt_prev: bool,
    pub(in crate::app) alt_dirty: bool,
    /// Controls registered for the overlay this frame: (badge char, rect, act).
    pub(in crate::app) accel_targets: Vec<(char, egui::Rect, AccelAct)>,

    pub(in crate::app) summary_cache: Option<SummaryData>,
    /// (selection len, entries len, bytes) — cheap invalidation key.
    pub(in crate::app) sel_size_cache: (usize, usize, u64),

    // ─── Folder fuzzy search ────────────────────────────────────────────
    pub(in crate::app) folder_index: FolderIndex,
    pub(in crate::app) index_building: bool,
    pub(in crate::app) index_progress: u64,
    pub(in crate::app) index_progress_path: String,
    pub(in crate::app) index_rx: Option<Receiver<IndexMsg>>,
    pub(in crate::app) index_cancel: Option<Arc<std::sync::atomic::AtomicBool>>,
    pub(in crate::app) folder_search_query: String,
    pub(in crate::app) folder_search_results: Vec<(String, i32)>,
    pub(in crate::app) folder_search_pending_at: Option<std::time::Instant>,
    /// Background mtime-ranking of search results: (sequence, ranked).
    pub(in crate::app) folder_search_rx: Option<FolderSearchRx>,
    pub(in crate::app) folder_search_seq: u64,

    // Background recycle/permanent-delete lifecycle.
    pub(in crate::app) trash_rx: Option<Receiver<DeleteMsg>>,
    pub(in crate::app) trash_worker: Option<std::thread::JoinHandle<()>>,
    pub(in crate::app) trash_cancel: Option<Arc<std::sync::atomic::AtomicBool>>,
    pub(in crate::app) trash_progress: Option<DeleteProgress>,
    pub(in crate::app) trash_origin: Option<DeleteOrigin>,

    // ─── Self-update ────────────────────────────────────────────────────
    pub(in crate::app) update_rx: Option<Receiver<crate::updater::UpdateMsg>>,
    /// A forward update remains a typed, verified staging bundle until the
    /// user explicitly consents to restart/apply.
    pub(in crate::app) update_ready: Option<ReadyUpdate>,
    pub(in crate::app) show_update_dialog: bool,
    /// Makes shutdown preparation idempotent when explicit update restart is
    /// followed by eframe's normal `on_exit` callback.
    pub(in crate::app) shutdown_prepared: bool,
    pub(in crate::app) update_feed_draft: String,
    /// The last failed or unfinished update, shown on the update page (start).
    pub(in crate::app) update_failure: Option<crate::updater::UpdateFailure>,
    /// Previously-released versions from the GitHub feed (#rollback). None = not
    /// fetched yet; `Some(vec)` = fetched (possibly empty).
    pub(in crate::app) remote_versions: Option<Vec<String>>,
    pub(in crate::app) remote_versions_rx: Option<Receiver<Vec<String>>>,
    /// Rollback download in flight; `unsigned_update_prompt` asks per update (E12).
    pub(in crate::app) rollback_rx: Option<Receiver<RollbackResult>>,
    pub(in crate::app) unsigned_update_prompt: Option<UnsignedPrompt>,
    /// Newest release strictly newer than the running one (release list, not the main-branch
    /// feed): the "Update verfügbar" banner and a one-shot notice, without "Jetzt prüfen".
    pub(in crate::app) update_release_available: Option<String>,
    /// Set once we've shown the discovery notice, so it fires only once.
    pub(in crate::app) update_release_notified: bool,

    /// A folder path passed on the command line, scanned on the first frame.
    pub(in crate::app) pending_initial_path: Option<PathBuf>,

    // ─── Shell integration (Windows; mirrors actual registry state) ─────
    pub(in crate::app) integration_ctx_menu: bool,

    /// What Ctrl+C / Ctrl+X remembered; Ctrl+V starts the transfer from it.
    pub(in crate::app) clip: Option<super::transfer_clip::AppClip>,
    // Windows: publishing a filtered local selection as virtual files.
    pub(in crate::app) clipboard_preparation: super::clipboard_state::ClipboardPreparation,
    pub(in crate::app) clip_prepare_rx:
        Option<Receiver<super::clipboard_state::PreparationResult<Vec<ClipboardVirtualFile>>>>,

    // Filesystem watcher state
    pub(in crate::app) watcher: Option<notify::RecommendedWatcher>,
    pub(in crate::app) watcher_rx:
        Option<crossbeam_channel::Receiver<notify::Result<notify::Event>>>,
    pub(in crate::app) index_dirty: bool,
    pub(in crate::app) index_last_saved: std::time::Instant,
    pub(in crate::app) index_save_rx: Option<crossbeam_channel::Receiver<()>>,
    pub(in crate::app) index_save_worker: Option<std::thread::JoinHandle<Result<(), String>>>,

    /// Background clipboard-key detection. egui swallows Ctrl+C/X/V and, for a
    /// file (non-text) clipboard, emits no paste event AND triggers no frame
    /// when idle — so the keypress is invisible to update(). A dedicated thread
    /// polls the OS key state and signals over this channel, waking the UI.
    pub(in crate::app) clip_key_rx: Option<crossbeam_channel::Receiver<ClipKey>>,
    pub(in crate::app) clip_key_cancel: Option<Arc<std::sync::atomic::AtomicBool>>,

    // ─── Remote connections (SFTP/FTP/network shares) ───────────────────
    /// Active SFTP/FTP session; while set, navigation walks the backend via
    /// `rscan` instead of std::fs. `None` for local (incl. UNC shares).
    pub(in crate::app) remote: Option<crate::connect::RemoteState>,
    /// Live authenticated network-share connection, kept alive while browsing
    /// the UNC path (which is read locally through std::fs).
    pub(in crate::app) net_conn: Option<crate::net::NetConnection>,
    pub(in crate::app) show_connect: bool,
    pub(in crate::app) connecting: bool,
    pub(in crate::app) connect_form: crate::connect::ConnectForm,
    pub(in crate::app) connect_rx: Option<Receiver<crate::connect::ConnectResult>>,
    /// The saved connection the dialog edits ("Verbindung bearbeiten").
    pub(in crate::app) connect_edit: Option<crate::creds::SavedConnection>,

    // One-way mirror of the current location to a chosen folder.
    pub(in crate::app) sync_rx: Option<Receiver<crate::sync::SyncMsg>>,
    pub(in crate::app) sync_running: bool,
    pub(in crate::app) sync_progress: Option<crate::sync::SyncProgress>,

    /// Cached saved-connection list (avoids reading connections.txt per frame).
    pub(in crate::app) saved_connections: Vec<crate::creds::SavedConnection>,
    pub(in crate::app) mount_ui: MountUiState,

    // ─── Two-way sync (bisync) + conflict resolution ─────────────────────
    pub(in crate::app) bisync_rx: Option<Receiver<crate::bisync::Outcome>>,
    pub(in crate::app) bisync_running: bool,
    pub(in crate::app) desktop_run: Option<super::sync_run_state::DesktopRun>,
    pub(in crate::app) sync_workers: Vec<super::sync_run_state::SyncWorker>,
    pub(in crate::app) sync_wake: Option<crate::keep_awake::KeepAwake>,
    pub(in crate::app) bisync_ctx: Option<BisyncCtx>,
    pub(in crate::app) bisync_conflicts: Vec<crate::bisync::Conflict>,
    pub(in crate::app) show_bisync_conflicts: bool,
    pub(in crate::app) conflict_bulk: Option<ConflictBulkRun>,
    pub(in crate::app) conflict_resolution: Option<ConflictResolutionTask>,
    pub(in crate::app) conflict_baseline_dirty: bool,
    /// Line-merge editor for one conflict (None = closed) + its async channels.
    pub(in crate::app) merge: Option<MergeUi>,
    pub(in crate::app) merge_load_rx: Option<MergeLoadRx>,
    pub(in crate::app) merge_apply_rx: Option<MergeApplyRx>,
    /// Compare ("ls-diff") view: a running preview + its result window.
    pub(in crate::app) preview_rx: Option<Receiver<crate::bisync::Preview>>,
    pub(in crate::app) preview_running: bool,
    pub(in crate::app) preview: Option<crate::bisync::Preview>,
    pub(in crate::app) preview_title: String,
    pub(in crate::app) preview_job_id: Option<String>,
    pub(in crate::app) preview_cancel: Option<Arc<std::sync::atomic::AtomicBool>>,
    pub(in crate::app) show_preview: bool,
    /// Result channel for a single-file "sync this one" from the compare view.
    /// The action is returned with the outcome so it is removed from the
    /// preview only after the apply actually succeeded.
    pub(in crate::app) apply_one_rx:
        Option<Receiver<super::sync_preview_types::PreviewApplyResult>>,
    /// Cancel flags so a running mirror / two-way sync can be stopped.
    pub(in crate::app) sync_cancel: Option<Arc<std::sync::atomic::AtomicBool>>,
    pub(in crate::app) bisync_cancel: Option<Arc<std::sync::atomic::AtomicBool>>,

    // ─── Saved sync setups (persistent jobs) ─────────────────────────────
    /// Loaded once at start, kept in sync with sync/jobs.tsv after edits/runs.
    pub(in crate::app) sync_jobs: Vec<crate::syncjobs::SyncJob>,
    pub(in crate::app) sync_versions: Option<super::sync_versions_ui::SyncVersionsUi>,
    pub(in crate::app) show_sync_jobs: bool,
    pub(in crate::app) projects: super::projects_state::ProjectsUi,
    /// Background-daemon log viewer open?
    pub(in crate::app) show_daemon_log: bool,
    /// Open add/edit dialog (None = closed).
    pub(in crate::app) job_editor: Option<JobEditor>,
    /// Id of the job whose run is currently in flight (so its `last_run`
    /// gets stamped on completion). None = ad-hoc run, nothing to stamp.
    pub(in crate::app) running_job: Option<String>,

    // ─── In-app folder picker (local + saved remote connections) ─────────
    pub(in crate::app) picker: Option<PickerState>,
    /// Resolving a remote job's endpoints off the UI thread before a run.
    pub(in crate::app) job_connect_rx: Option<JobConnectRx>,
    pub(in crate::app) job_connect_pending: Option<crate::syncjobs::SyncJob>,
    /// In-flight "download a remote file to temp, then open it" jobs (one per
    /// double-clicked remote file). Result is the local temp path to launch;
    /// `OpenMode` selects the default app vs. the native "Open with…" dialog.
    pub(in crate::app) file_open_rx: Vec<FileOpenTask>,
    /// How remote files are opened/edited (temp-watch vs CfAPI) — persisted.
    /// Temp-mode edit-watch: re-upload each temp copy to the remote on save.
    pub(in crate::app) remote_edits: Vec<RemoteEdit>,
    pub(in crate::app) edit_save_rx: Vec<EditSaveTask>,
    pub(in crate::app) last_edit_poll: Instant,
    /// Every copy, upload, download and remote copy (each with its own
    /// progress and cancellation), finished ones and Explorer hand-overs.
    pub(in crate::app) transfer_center: super::transfer_center::TransferCenter,
    /// In-flight one-shot remote op (new folder, rename, download-to); Ok/Err with its context.
    pub(in crate::app) remote_op_rx: Option<Receiver<Result<String, String>>>,
    /// In-flight runtime activation of the SSH agent on the live connection
    /// (#24): the deployed `AgentBackend` + its version, or an error message.
    pub(in crate::app) agent_activate_rx:
        Option<Receiver<Result<(crate::agent::AgentBackend, String), String>>>,
    /// The SFTP session the activation is running against (guards installing the
    /// result into the right connection if the user switched tabs meanwhile).
    pub(in crate::app) agent_activate_for: Option<Arc<crate::sftp::SftpBackend>>,
    /// Open egui context menu for a remote row or its empty background.
    pub(in crate::app) remote_ctx: Option<super::remote_context_menu::RemoteContextMenu>,
    /// Windows: filtered local files with relative paths too long for virtual
    /// files, copied to temp and published as a file clipboard.
    pub(in crate::app) clip_download_rx: Option<
        Receiver<
            super::clipboard_state::PreparationResult<
                super::clipboard_lifecycle::PreparedTempClipboard,
            >,
        >,
    >,

    // ─── Cloud (OAuth) — slice 1: connect Google Drive ───────────────────
    pub(in crate::app) cloud_client_id_draft: String,
    pub(in crate::app) cloud_secret_draft: String,
    pub(in crate::app) cloud_auth_rx: Option<Receiver<Result<(), String>>>,
    pub(in crate::app) cloud_authing: bool,

    // ─── Share-Server persistent peer connections ───────────────────────
    pub(in crate::app) share: Option<crate::share::ShareService>,
    pub(in crate::app) show_share: bool,
    /// Rendezvous server "host:port" (persisted) + device name + drafts.
    pub(in crate::app) share_server: String,
    pub(in crate::app) share_server_draft: String,
    pub(in crate::app) share_device_draft: String,
    pub(in crate::app) share_identity: Option<crate::share::ShareIdentity>,
    pub(in crate::app) share_identity_error: Option<String>,
    pub(in crate::app) share_profiles: crate::share::ShareProfiles,
    pub(in crate::app) share_profiles_error: Option<String>,
    pub(in crate::app) share_tab: usize,
    pub(in crate::app) share_direct_code_input: String,
    pub(in crate::app) share_direct_name_input: String,
    pub(in crate::app) share_room_code_input: String,
    pub(in crate::app) share_room_name_input: String,
    pub(in crate::app) share_room_create_name_input: String,
    pub(in crate::app) share_room_draft_code: String,
    pub(in crate::app) share_export_scope: usize,
    pub(in crate::app) share_export_target_id: String,
    pub(in crate::app) share_export_path_draft: String,
    pub(in crate::app) share_export_label_draft: String,
    pub(in crate::app) share_block_symlink_escape: bool,
    pub(in crate::app) share_code_renewal: super::share::code_renewal_ui::CodeRenewalUi,
    pub(in crate::app) share_diag_log: String,
    pub(in crate::app) share_manual_stop: bool,
    pub(in crate::app) share_poll_rx:
        Option<Receiver<Result<crate::daemon::ShareWorkerSnapshot, String>>>,
    pub(in crate::app) share_next_poll_at: Instant,
    pub(in crate::app) share_last_op_log_at: Instant,
    pub(in crate::app) share_open_rx: Option<ShareOpenRx>,
    pub(in crate::app) share_opening: Option<crate::share::PeerOpenTarget>,
    pub(in crate::app) share_opening_origin: Option<String>,
    /// Folder to open once the pending Share connection is ready (favourites
    /// re-open a peer at their exact path instead of `/`).
    pub(in crate::app) share_opening_path: Option<String>,
    /// Local-network presence/uplink state as last reported by the worker.
    pub(in crate::app) share_lan_status: crate::share::LanStatus,
    /// Pending outcome text of the one-time uplink setup, shown in the LAN tab.
    pub(in crate::app) share_lan_notice: Option<String>,
    pub(in crate::app) share_status: String,
    pub(in crate::app) share_worker_running: bool,
    pub(in crate::app) share_routes: Option<crate::share::ShareRouteSnapshot>,
    pub(in crate::app) share_worker_relay_url: String,
    pub(in crate::app) share_worker_candidates: Vec<String>,
    pub(in crate::app) share_worker_server_qad: Option<crate::share::ServerQadStatus>,
    pub(in crate::app) share_discovery: super::share_discovery_state::DiscoveryUiState,

    // Quick Share (Android) LAN discovery — started lazily when Teilen opens.
    pub(in crate::app) quickshare: Option<crate::quickshare::QuickShare>,
    pub(in crate::app) qs_devices: Vec<crate::quickshare::QsDevice>,
    pub(in crate::app) quickshare_error: Option<String>,
    /// „In Dateien suchen“, its results panel and the text view windows.
    pub(in crate::app) text_tools: super::text_tools::TextTools,
}
