//! Dispatcher entry points of RV1 host operations.
//! The dispatcher admits authenticated principals, export access and own stages.
use super::{
    fs::ResolvedTarget,
    fs_access::FsAccess,
    host_partner::{self, PartnerSession},
    session::PeerPrincipal,
    types::ShareAuthState,
    wire::{
        FsContentSearch, FsDuplicateSearch, FsHashWalk, FsListBatch, FsRecycle, FsRequest,
        FsResponse, FsStageFinish, FsSyncFilesystem, FsWatch, PartnerEvent, PartnerPayload,
        MAX_UPDATE_BYTES, PARTNER_FRAME_LIMIT,
    },
};
use iroh::endpoint::{RecvStream, SendStream};
use std::{
    io,
    sync::{atomic::AtomicBool, Arc, Mutex},
};

/// Share state comes from this stream, never from an identity in the request.
pub(in crate::share) async fn serve_partner(
    mut send: SendStream,
    mut recv: RecvStream,
    request: FsRequest,
    access: FsAccess,
    principal: PeerPrincipal,
    auth: Arc<Mutex<ShareAuthState>>,
) -> io::Result<()> {
    access.check_read()?;
    let session = PartnerSession::authorized(&principal, &auth)?;
    let payload = match request {
        FsRequest::PartnerWatch(_) => return host_partner::watch(send, access, session).await,
        FsRequest::PartnerUpdate(payload) => payload,
        _ => return Err(super::core::eio("Gegenstück-Anfrage fehlt")),
    };
    let _reservation;
    let update = match payload {
        PartnerPayload::Inline(update) => *update,
        PartnerPayload::Framed { update_bytes } => {
            if !(1..=MAX_UPDATE_BYTES).contains(&update_bytes) {
                return Err(super::core::eio("Ungültige Gegenstückgröße"));
            }
            _reservation = super::analysis_resources::Reservation::metadata(update_bytes as u64)?;
            let (tag, body) = super::io_deadline::run(
                "Share partner update",
                super::framing::recv_tagged_limited(&mut recv, update_bytes + 1),
            )
            .await?;
            if tag != super::framing::TAG_DATA || body.len() != update_bytes {
                return Err(super::core::eio("Unvollständiges Gegenstück"));
            }
            serde_json::from_slice(&body).map_err(super::core::eio)?
        }
    };
    let job_id = update.job_id.clone();
    let authority = access.clone();
    let result = super::blocking::run_for(
        principal,
        super::blocking::Class::Background,
        "Share partner update",
        move || host_partner::apply_default(&access, &session, update),
    )
    .await;
    authority.check_read()?;
    match result {
        Ok(mut answer) => {
            // Normally a single reply. A queue of large edits may not fit
            // even in one control frame; put whole batches before the reply.
            let mut batches = partner_batches(std::mem::take(&mut answer.commands))?;
            answer.commands = batches.pop().unwrap_or_default();
            for commands in batches {
                let event = PartnerEvent::Commands { job_id: job_id.clone(), commands };
                partner_notice(&mut send, &authority, event).await?;
            }
            authority.check_read()?;
            super::framing::reply(&mut send, FsResponse::PartnerUpdate(answer)).await
        }
        Err(error) => {
            // Store and provider errors can name physical paths.
            let reason = io::Error::new(error.kind(), "Gegenstück konnte nicht übernommen werden");
            super::framing::reply_err(&mut send, reason).await
        }
    }
}

pub(super) fn partner_batches(
    commands: Vec<serde_json::Value>,
) -> io::Result<Vec<Vec<serde_json::Value>>> {
    // Reserve room for the envelope, job id, digest and separators.
    let budget = PARTNER_FRAME_LIMIT - 4096;
    let mut batches = Vec::new();
    let mut batch = Vec::new();
    let mut used = 0;
    for command in commands {
        let size = serde_json::to_vec(&command).map_err(super::core::eio)?.len() + 1;
        if size > budget {
            return Err(super::core::eio("Gegenstück-Befehl zu groß"));
        }
        if used + size > budget {
            batches.push(std::mem::take(&mut batch));
            used = 0;
        }
        used += size;
        batch.push(command);
    }
    if !batch.is_empty() {
        batches.push(batch);
    }
    Ok(batches)
}

pub(super) async fn partner_notice(
    send: &mut SendStream,
    access: &FsAccess,
    event: PartnerEvent,
) -> io::Result<()> {
    access.check_read()?;
    super::io_deadline::run(
        "Share partner notice",
        super::framing::reply(send, FsResponse::Partner { event }),
    )
    .await
}

/// The long RV1 host streams (`DuplicateSearch`, `HashWalk`, `ListDirBatch`,
/// `WatchExport`, `ContentSearch`): each on its fair workers.
pub(in crate::share) async fn serve_stream(
    send: SendStream,
    request: FsRequest,
    access: FsAccess,
    principal: PeerPrincipal,
) -> io::Result<()> {
    match request {
        FsRequest::DuplicateSearch(request) => {
            serve_duplicate_search(send, request, access, principal).await
        }
        FsRequest::HashWalk(request) => serve_hash_walk(send, request, access, principal).await,
        FsRequest::ListDirBatch(request) => {
            serve_list_batch(send, request, access, principal).await
        }
        FsRequest::WatchExport(request) => serve_watch(send, request, access, principal).await,
        FsRequest::ContentSearch(request) => {
            serve_content_search(send, request, access, principal).await
        }
        _ => Err(super::core::eio("Host-Strom falsch zugeordnet")),
    }
}
pub(in crate::share) async fn serve_duplicate_search(
    send: SendStream,
    request: FsDuplicateSearch,
    access: FsAccess,
    principal: PeerPrincipal,
) -> io::Result<()> {
    super::analysis_tasks::serve_duplicates(send, request, access, principal).await
}
pub(in crate::share) async fn serve_hash_walk(
    send: SendStream,
    request: FsHashWalk,
    access: FsAccess,
    principal: PeerPrincipal,
) -> io::Result<()> {
    let p = crate::analytics::Progress::default();
    let worker = p.clone();
    super::host_stream::serve(
        send,
        principal,
        access.clone(),
        p.cancel.clone(),
        false,
        || FsResponse::HashWalk {
            message: super::fs_response::FsHashWalkMessage::Progress {
                files: p.files.load(std::sync::atomic::Ordering::Relaxed),
                bytes: p.bytes.load(std::sync::atomic::Ordering::Relaxed),
            },
        },
        move |tx, cancel| super::host_hash_walk::run(request, access, tx, cancel, worker),
    )
    .await
}
/// `content_search_v1`: the host searches below the request path within the
/// export's rights; heartbeats carry its running totals.
pub(in crate::share) async fn serve_content_search(
    send: SendStream,
    request: FsContentSearch,
    access: FsAccess,
    principal: PeerPrincipal,
) -> io::Result<()> {
    let totals = Arc::new(super::host_content_search::Totals::default());
    let worker = totals.clone();
    super::host_stream::serve(
        send,
        principal,
        access.clone(),
        Arc::new(AtomicBool::new(false)),
        false,
        move || totals.progress(),
        move |tx, cancel| super::host_content_search::run(request, access, tx, cancel, worker),
    )
    .await
}
pub(in crate::share) async fn serve_list_batch(
    send: SendStream,
    request: FsListBatch,
    access: FsAccess,
    principal: PeerPrincipal,
) -> io::Result<()> {
    super::host_stream::serve(
        send,
        principal,
        access.clone(),
        Arc::new(AtomicBool::new(false)),
        true,
        || FsResponse::EntriesBatch {
            entries: Vec::new(),
            omitted: Vec::new(),
        },
        move |tx, cancel| super::host_list::run(request, access, tx, &cancel),
    )
    .await
}
pub(in crate::share) async fn serve_watch(
    send: SendStream,
    request: FsWatch,
    access: FsAccess,
    principal: PeerPrincipal,
) -> io::Result<()> {
    super::host_watch::serve(send, request, access, principal).await
}
pub(in crate::share) fn serve_recycle(
    target: ResolvedTarget,
    request: FsRecycle,
) -> io::Result<FsResponse> {
    super::host_mutations::recycle(target, request)
}
pub(in crate::share) fn serve_finish_stage(
    target: ResolvedTarget,
    request: FsStageFinish,
) -> io::Result<FsResponse> {
    super::host_mutations::finish(target, request)
}
pub(in crate::share) fn serve_sync_filesystem(
    target: ResolvedTarget,
    request: FsSyncFilesystem,
) -> io::Result<FsResponse> {
    super::host_mutations::sync(target, request)
}
