use super::wire::{FsRequest, FsResponse};

pub(super) fn request_label(request: &FsRequest) -> &'static str {
    match request {
        FsRequest::DirectoryReservationSupported { .. } => "directory_reservation_supported",
        FsRequest::DirectoryIdentity { .. } => "directory_identity",
        FsRequest::FileIdentity { .. } => "file_identity",
        FsRequest::CreateDirExclusive { .. } => "create_dir_exclusive",
        FsRequest::Capacity { .. } => "capacity",
        FsRequest::Capabilities { .. } => "capabilities",
        FsRequest::ReleaseLease => "release_lease",
        FsRequest::ListDir { .. } => "list_dir",
        FsRequest::Stat { .. } => "stat",
        FsRequest::SyncChildPath { .. } => "sync_child_path",
        FsRequest::WalkTree { .. } => "walk_tree",
        FsRequest::StorageSnapshot { .. } => "storage_snapshot",
        FsRequest::StorageAnalysis(_) => "storage_analysis",
        FsRequest::Read { .. } => "read",
        FsRequest::Write { .. } => "write",
        FsRequest::WriteNew { .. } => "write_new",
        FsRequest::WriteDone => "write_done",
        FsRequest::MkdirAll { .. } => "mkdir_all",
        FsRequest::Rename { .. } => "rename",
        FsRequest::RenameNoReplace { .. } => "rename_no_replace",
        FsRequest::RenameReservedDirectory { .. } => "rename_reserved_directory",
        FsRequest::PromoteStaged { .. } => "promote_staged",
        FsRequest::ReplaceStagedReversible(_) => "replace_staged_reversible",
        FsRequest::CopyFile { .. } => "copy_file",
        FsRequest::RemoveFile { .. } => "remove_file",
        FsRequest::RemoveDir { .. } => "remove_dir",
        FsRequest::RemoveTree { .. } => "remove_tree",
        FsRequest::PutBatch { .. } => "put_batch",
        FsRequest::PutBatchStatus { .. } => "put_batch_status",
        FsRequest::GetBatch { .. } => "get_batch",
        FsRequest::ReadAt { .. } => "read_at",
        FsRequest::CreateDir { .. } => "create_dir",
        FsRequest::CreateDirs(_) => "create_dirs",
        FsRequest::PromoteNoReplace { .. } => "promote_no_replace",
        FsRequest::DiscardStage { .. } => "discard_stage",
        FsRequest::SegmentedStageOpen(_) => "segmented_stage_open",
        FsRequest::StageWriteAt(_) => "stage_write_at",
        FsRequest::SegmentedStageFinish(_) => "segmented_stage_finish",
        FsRequest::DuplicateSearch(_) => "duplicate_search",
        FsRequest::HashWalk(_) => "hash_walk",
        FsRequest::ListDirBatch(_) => "list_dir_batch",
        FsRequest::ContentSearch(_) => "content_search",
        FsRequest::Recycle(_) => "recycle",
        FsRequest::FinishStage(_) => "finish_stage",
        FsRequest::SyncFilesystem(_) => "sync_filesystem",
        FsRequest::WatchExport(_) => "watch_export",
        FsRequest::PartnerUpdate(_) => "partner_update",
        FsRequest::PartnerWatch(_) => "partner_watch",
        FsRequest::LoginTarget => "login_target",
    }
}

pub(super) fn response_summary(response: &FsResponse) -> String {
    match response {
        FsResponse::DirectoryReservationSupported { supported } => {
            format!("directory reservation supported={supported}")
        }
        FsResponse::DirectoryIdentity { identity } => {
            format!("directory identity known={}", identity.is_some())
        }
        FsResponse::FileIdentity { identity } => {
            format!("file identity known={}", identity.is_some())
        }
        FsResponse::Capacity { capacity } => format!("capacity state={:?}", capacity.state),
        FsResponse::Capabilities {
            capabilities,
            contract_version,
            root_confined,
            lease,
            storage_snapshot_v1,
            ..
        } => format!(
            concat!(
                "capabilities contract={} root_confined={} lease={} ",
                "storage_snapshot_v1={} create={} replace={} namespace_replace={} ",
                "access={:?} features={}"
            ),
            contract_version,
            root_confined,
            lease.is_some(),
            storage_snapshot_v1,
            capabilities.create,
            capabilities.replace,
            capabilities.namespace_replace,
            capabilities.access,
            capabilities.features.names().join(","),
        ),
        FsResponse::Entries { entries } => format!("{} Eintraege", entries.len()),
        FsResponse::Meta { meta } => format!("meta size={} dir={}", meta.size, meta.is_dir),
        FsResponse::ChildPath { .. } => "kindpfad".into(),
        FsResponse::ReversibleReplaced { replaced } => format!("reversible ersetzt={replaced}"),
        FsResponse::WalkBatch {
            nodes,
            files,
            dirs,
            bytes,
        } => format!(
            "walk nodes={} files={files} dirs={dirs} bytes={bytes}",
            nodes.len()
        ),
        FsResponse::WalkDone {
            files,
            dirs,
            bytes,
            nodes,
        } => format!("walk done nodes={nodes} files={files} dirs={dirs} bytes={bytes}"),
        FsResponse::SnapshotProgress {
            files,
            dirs,
            bytes,
            nodes,
        } => {
            format!("snapshot progress nodes={nodes} files={files} dirs={dirs} bytes={bytes}")
        }
        FsResponse::SnapshotReady {
            encoded_len,
            files,
            dirs,
            bytes,
            nodes,
            ..
        } => {
            format!(
                concat!(
                    "snapshot ready encoded={} nodes={} ",
                    "files={} dirs={} bytes={}"
                ),
                encoded_len, nodes, files, dirs, bytes,
            )
        }
        FsResponse::SnapshotDone {
            files,
            dirs,
            bytes,
            nodes,
        } => {
            format!("snapshot done nodes={nodes} files={files} dirs={dirs} bytes={bytes}")
        }
        FsResponse::Analysis { .. } => "storage analysis".into(),
        FsResponse::Data { size } => format!("{size} bytes"),
        FsResponse::EvidencedData { size, .. } => format!("{size} bytes mit Beleg"),
        FsResponse::Ready => "bereit".into(),
        FsResponse::BatchReady { existed } => format!("bereit, {} Ziele geprüft", existed.len()),
        FsResponse::Published { evidence } => {
            format!("veröffentlicht, Beleg={}", evidence.is_some())
        }
        FsResponse::Written { written } => format!("geschrieben, {} bytes", written.evidence.size),
        FsResponse::Dirs { outcomes } => format!("{} Ordner", outcomes.len()),
        FsResponse::SegmentedStageReady { .. } => "bereichsstufe bereit".into(),
        FsResponse::Ok => "ok".into(),
        FsResponse::Batch { status } => status.summary(),
        FsResponse::Recycle { moved } => format!("papierkorb moved={moved}"),
        FsResponse::StageFinished {
            mtime_applied,
            durable,
        } => format!("stufe fertig mtime={mtime_applied} durable={durable}"),
        FsResponse::Synced { durable } => format!("gesichert durable={durable}"),
        FsResponse::EntriesBatch { entries, omitted } => {
            format!("{} Eintraege, {} ausgelassen", entries.len(), omitted.len())
        }
        FsResponse::EntriesDone { entries, omitted } => {
            format!("liste fertig entries={entries} omitted={omitted}")
        }
        FsResponse::Duplicates { .. } => "duplikatsuche".into(),
        FsResponse::HashWalk { .. } => "pruefsummen".into(),
        FsResponse::ContentSearch { .. } => "inhaltssuche".into(),
        FsResponse::Watch { .. } => "beobachtung".into(),
        FsResponse::PartnerUpdate(reply) => format!(
            "Gegenstück: Befehle={}, abgelehnt={}",
            reply.commands.len(),
            reply.refused.is_some()
        ),
        FsResponse::Partner { .. } => "Gegenstück-Rückkanal".into(),
        FsResponse::RemoveTree { message } => format!("ordnerloeschen {message:?}"),
        // Only the kind: the log names no target or account.
        FsResponse::LoginTarget { message } => match message {
            crate::share::login_transport::LoginTargetMessage::Offer { .. } => {
                "anmeldeziel angebot".into()
            }
            crate::share::login_transport::LoginTargetMessage::Withdrawn { reason, .. } => {
                format!("anmeldeziel zurueckgezogen {}", reason.key())
            }
        },
        FsResponse::Err { msg, .. } => format!("fehler={msg}"),
    }
}
