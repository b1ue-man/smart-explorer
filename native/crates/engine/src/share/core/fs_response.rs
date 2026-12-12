use super::wire::{
    FsBatchStatus, FsDirOutcome, FsErrorKind, FsFileEvidence, FsMeta, FsWalkNode,
    FsWriteCapabilities, FsWritten,
};
use serde::{Deserialize, Serialize};

#[path = "content_search_wire.rs"]
mod content_search_wire;
#[path = "duplicate_wire.rs"]
mod duplicate_wire;
#[path = "hash_walk_wire.rs"]
mod hash_walk_wire;
#[path = "list_batch_wire.rs"]
mod list_batch_wire;
#[path = "remove_tree_wire.rs"]
mod remove_tree_wire;
#[path = "watch_wire.rs"]
mod watch_wire;

pub use self::content_search_wire::{
    FsContentEvent, FsContentMessage, FsContentQuery, FsContentSearch, FsContentSummary, FsLineHit,
    FsSkipKind,
};
pub use self::duplicate_wire::{
    FsDuplicateFile, FsDuplicateGroup, FsDuplicateMessage, FsDuplicateProgress, FsDuplicateSummary,
    GROUP_PORTION_BYTES,
};
pub use self::hash_walk_wire::{
    FsHashEntry, FsHashMeta, FsHashWalkMessage, FsWalkFilter, FsWalkScope,
};
pub use self::list_batch_wire::{
    FsOmission, FsOmissionReason, LIST_BATCH_MAX_BYTES, LIST_BATCH_MAX_ENTRIES, META_JSON_BYTES,
    STREAM_FRAME_LIMIT,
};
pub use self::remove_tree_wire::FsRemoveTreeMessage;
pub use self::watch_wire::{FsWatchEvent, ALIVE_SECS, MAX_NOTICE_PATHS, SILENT_SECS};

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(tag = "r", rename_all = "snake_case")]
pub enum FsResponse {
    DirectoryIdentity {
        identity: Option<String>,
    },
    FileIdentity {
        identity: Option<String>,
    },
    DirectoryReservationSupported {
        supported: bool,
    },
    Capacity {
        capacity: crate::vfs::CapacitySnapshot,
    },
    Capabilities {
        capabilities: FsWriteCapabilities,
        /// Additive protocol-v3 fields. Legacy peers omit them and therefore
        /// deserialize to contract zero, no lease, and an unconfined root.
        #[serde(default)]
        contract_version: u8,
        #[serde(default)]
        root_confined: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        lease: Option<String>,
        /// Additive advertisement. Absent means the peer only supports the
        /// legacy WalkTree stream.
        #[serde(default)]
        storage_snapshot_v1: bool,
        #[serde(default)]
        storage_analysis_v2: bool,
    },
    Entries {
        entries: Vec<FsMeta>,
    },
    Meta {
        meta: FsMeta,
    },
    /// `literal_children_v1`: still in the same virtual parent/root/lease.
    ChildPath {
        path: String,
    },
    /// `true` confirms publication with the original kept at `retained`.
    ReversibleReplaced {
        replaced: bool,
    },
    WalkBatch {
        nodes: Vec<FsWalkNode>,
        files: u64,
        dirs: u64,
        bytes: u64,
    },
    WalkDone {
        files: u64,
        dirs: u64,
        bytes: u64,
        nodes: u64,
    },
    SnapshotProgress {
        files: u64,
        dirs: u64,
        bytes: u64,
        nodes: u64,
    },
    SnapshotReady {
        encoded_len: u64,
        sha256: [u8; 32],
        files: u64,
        dirs: u64,
        bytes: u64,
        nodes: u64,
    },
    SnapshotDone {
        files: u64,
        dirs: u64,
        bytes: u64,
        nodes: u64,
    },
    Analysis {
        message: crate::analytics::analysis_transfer::AnalysisMessage,
    },
    Data {
        size: u64,
    },
    /// `evidence_v1` reads (ReadAt, GetBatch items): `Data` plus what the
    /// host read about the file when it opened it.
    EvidencedData {
        size: u64,
        evidence: FsFileEvidence,
    },
    Ready,
    /// `evidence_v1` PutBatch: accepted; per entry whether its requested
    /// path existed (`None` = unknown). Nothing is published before the
    /// client's commit.
    BatchReady {
        existed: Vec<Option<bool>>,
    },
    /// `evidence_v1` PromoteNoReplace: published, with the published file
    /// as the host read it back (`None` when it could not).
    Published {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        evidence: Option<FsFileEvidence>,
    },
    /// `evidence_v1` WriteNew: the committed stage.
    Written {
        written: FsWritten,
    },
    /// `create_dirs_v1` CreateDirs: one outcome per folder, in request order.
    Dirs {
        outcomes: Vec<FsDirOutcome>,
    },
    /// `ranges_v1`: the stage `SegmentedStageOpen` created (its path in the
    /// export, with the name the host picked).
    SegmentedStageReady {
        stage: String,
    },
    Ok,
    /// Transfer v1: reply to a committed PutBatch and to PutBatchStatus.
    Batch {
        status: FsBatchStatus,
    },
    /// RV1 `Recycle`: `moved` false = the file no longer matched the
    /// expectation and stayed where it is.
    Recycle {
        moved: bool,
    },
    /// RV1 `FinishStage` (`vfs::StageFinished`).
    StageFinished {
        mtime_applied: bool,
        durable: bool,
    },
    /// RV1 `SyncFilesystem`: whether the finished stages below the path are
    /// durable now.
    Synced {
        durable: bool,
    },
    /// RV1 `ListDirBatch`: one portion of the folder, in name order.
    EntriesBatch {
        entries: Vec<FsMeta>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        omitted: Vec<FsOmission>,
    },
    /// RV1 `ListDirBatch`: the listing is complete; totals for a check.
    EntriesDone {
        entries: u64,
        omitted: u64,
    },
    /// RV1 `DuplicateSearch`.
    Duplicates {
        message: FsDuplicateMessage,
    },
    /// RV1 `HashWalk`.
    HashWalk {
        message: FsHashWalkMessage,
    },
    /// `content_search_v1` `ContentSearch`.
    ContentSearch {
        message: FsContentMessage,
    },
    /// RV1 `WatchExport`.
    Watch {
        event: FsWatchEvent,
    },
    PartnerUpdate(super::wire::PartnerReply),
    Partner {
        event: super::wire::PartnerEvent,
    },
    /// `remove_tree_v1` `RemoveTree`.
    RemoveTree {
        message: FsRemoveTreeMessage,
    },
    /// `login_target_v1` `LoginTarget` (E43): an offer only for a device
    /// that may steer this host's screen, else a withdrawal without target;
    /// never more than `MAX_NETWORK` bytes (`LoginTargetMessage::encode`).
    LoginTarget {
        message: crate::share::login_transport::LoginTargetMessage,
    },
    Err {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kind: Option<FsErrorKind>,
        msg: String,
        /// Additive (R3, 2026-11-06): why a session hello was rejected.
        /// Only the hello rejection sets it; older peers ignore it and
        /// older hosts omit it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        denial: Option<super::session::denial::SessionDenial>,
    },
}
