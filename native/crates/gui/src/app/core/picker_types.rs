use super::prelude::*;

/// What the in-app folder picker is being opened for — decides the title, where
/// the chosen folder is routed, and whether remote connections are offered.
pub(in crate::app) enum PickerPurpose {
    /// Sync-setup editor source/target (remote endpoints allowed).
    SyncSource,
    SyncTarget,
    /// Open a folder in the explorer (local).
    ScanFolder,
    /// Pick a folder to run storage-analytics on (local).
    AnalyticsFolder,
    /// Pick a local or remote folder for read-only find-and-reclaim analysis.
    ReclaimFolder,
    /// One-way mirror the current folder into a local or remote destination.
    MirrorDest,
    /// Two-way sync the current folder with a local or remote destination.
    BisyncDest,
    /// Copy-dialog destination folder (local).
    CopyDest,
    /// Copy the entry at `src` of `source` into the picked folder, local or
    /// on any connection (the source is captured when the picker opens).
    DownloadTo {
        src: String,
        source: super::transfer_route::TransferPlace,
    },
    /// A protected path of the mask list `list` (named `name` in messages),
    /// local or on any saved connection (plan 2026-11-28, P6).
    MaskScope {
        list: crate::masks::ListId,
        name: String,
    },
}

impl PickerPurpose {
    pub(in crate::app) fn title(&self) -> &'static str {
        match self {
            PickerPurpose::SyncSource => "Quelle wählen",
            PickerPurpose::SyncTarget => "Ziel wählen",
            PickerPurpose::ScanFolder => "Ordner öffnen",
            PickerPurpose::AnalyticsFolder => "Ordner für Analyse",
            PickerPurpose::ReclaimFolder => "Ordner fuer Aufraeumen",
            PickerPurpose::MirrorDest => "Ziel zum Spiegeln",
            PickerPurpose::BisyncDest => "Ziel für 2-Wege-Sync",
            PickerPurpose::CopyDest => "Zielordner wählen",
            PickerPurpose::DownloadTo { .. } => "Speichern unter…",
            PickerPurpose::MaskScope { .. } => "Ordner für Maskenregel wählen",
        }
    }
    /// Stable geometry keys are independent of labels, paths and endpoints.
    pub(in crate::app) fn geometry_key(&self) -> &'static str {
        match self {
            Self::SyncSource => "picker.source",
            Self::SyncTarget => "picker.target",
            Self::ScanFolder => "picker.open",
            Self::AnalyticsFolder => "picker.analytics",
            Self::ReclaimFolder => "picker.reclaim",
            Self::MirrorDest => "picker.mirror",
            Self::BisyncDest => "picker.bisync",
            Self::CopyDest => "picker.copy",
            Self::DownloadTo { .. } => "picker.save",
            Self::MaskScope { .. } => "picker.mask_scope",
        }
    }

    /// Sync, storage-analysis and "Herunterladen nach…" targets support
    /// remote connections.
    pub(in crate::app) fn local_only(&self) -> bool {
        !matches!(
            self,
            PickerPurpose::SyncSource
                | PickerPurpose::SyncTarget
                | PickerPurpose::MirrorDest
                | PickerPurpose::BisyncDest
                | PickerPurpose::AnalyticsFolder
                | PickerPurpose::ReclaimFolder
                | PickerPurpose::DownloadTo { .. }
                | PickerPurpose::MaskScope { .. }
        )
    }
}

/// In-app folder picker (#17): browse local drives AND saved remote
/// connections through the same `Backend` abstraction and choose a folder —
/// so a sync setup's source/target can point at a saved connection's remote
/// location without typing it. The chosen value is a local path or a
/// `proto://user@host:port/path` endpoint the sync runner re-opens.
pub(in crate::app) struct PickerState {
    pub(in crate::app) purpose: PickerPurpose,
    /// Live backend for the current location (None = root list / not connected).
    pub(in crate::app) backend: Option<crate::vfs::BackendHandle>,
    pub(in crate::app) is_remote: bool,
    /// "" for local; "proto://user@host:port" for remote, to build the endpoint.
    pub(in crate::app) endpoint_prefix: String,
    pub(in crate::app) conn_label: String,
    /// Absolute forward-slash directory currently shown.
    pub(in crate::app) cwd: String,
    /// Sub-folders of `cwd` (name only), sorted.
    pub(in crate::app) entries: Vec<String>,
    /// Selected folder row; Enter opens the focused/selected row.
    pub(in crate::app) selected: Option<usize>,
    pub(in crate::app) list_rx: Option<Receiver<Result<Vec<String>, String>>>,
    pub(in crate::app) listing: bool,
    pub(in crate::app) error: Option<String>,
    /// Async connect for a saved connection.
    pub(in crate::app) connect_rx: Option<Receiver<crate::connect::ConnectResult>>,
    pub(in crate::app) connecting: bool,
}

#[derive(Clone, Copy)]
#[cfg_attr(not(windows), allow(dead_code))]
pub(in crate::app) enum ClipKey {
    Copy,
    Cut,
    Paste,
}
