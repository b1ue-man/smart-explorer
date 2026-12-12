//! Both requests are gated on the exact connection whose host advertised
//! partner_setup_v1. On reconnect the coordinator re-announces and watches
//! again; never replay an update on an unprobed session.
use super::{
    backend::PeerBackend,
    framing,
    fs_response::SILENT_SECS,
    io_deadline,
    node_sessions::OpenedPeerStream,
    peer_stream::{self, invalid},
    wire::{
        Ctrl, FsHostFeatures, FsPartnerUpdate, FsPartnerWatch, FsRequest, FsResponse,
        PartnerEvent, PartnerPayload, PartnerReply, MAX_UPDATE_BYTES, PARTNER_FRAME_LIMIT,
    },
};
use crate::{partner, vfs::ChangeSubscription};
use crossbeam_channel::{Sender, TrySendError};
use std::{
    io,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

pub(super) fn require_support(features: FsHostFeatures, device: &str) -> io::Result<()> {
    if features.partner_setup_v1 {
        return Ok(());
    }
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        format!("Gegenstück nicht möglich: {device} hat eine Version ohne Gegenstücke"),
    ))
}

fn open(backend: &PeerBackend) -> io::Result<OpenedPeerStream> {
    let device = &backend.initial_endpoint().presence.device_name;
    if backend.legacy_capabilities()? {
        require_support(FsHostFeatures::default(), device)?;
    }
    let probe = backend
        .node
        .open_stream(&backend.current_endpoint()?, &backend.identity)?;
    let generation = probe.generation;
    let req = FsRequest::Capabilities {
        path: "/".into(),
        acquire_lease: false,
        lease_request_id: None,
    };
    let deadline = Instant::now() + io_deadline::PEER_OP_TIMEOUT;
    let answer = backend.request_once(probe, req, None, deadline)?;
    let FsResponse::Capabilities { capabilities, .. } = framing::decode_resp(answer)? else {
        return Err(invalid("Gegenstelle meldet keine Fähigkeiten"));
    };
    require_support(capabilities.features, device)?;
    let mut stream = backend
        .node
        .open_stream(&backend.current_endpoint()?, &backend.identity)?;
    if stream.generation != generation {
        io_deadline::abort(&mut stream.send, &mut stream.recv);
        return Err(io_deadline::disconnected("Share-Sitzung gewechselt"));
    }
    Ok(stream)
}

fn abort(backend: &PeerBackend, stream: &mut OpenedPeerStream, error: &io::Error) {
    let canceled = error.kind() == io::ErrorKind::Interrupted;
    peer_stream::abort(&mut stream.send, &mut stream.recv, canceled);
    if peer_stream::transport(error) {
        let _ = backend
            .node
            .invalidate_outgoing_session(&stream.session_key, stream.generation);
    }
}

pub(super) fn payload(update: FsPartnerUpdate) -> io::Result<(PartnerPayload, Option<Vec<u8>>)> {
    let body = serde_json::to_vec(&update).map_err(io::Error::other)?;
    // Leave space for the fixed Ctrl::Fs envelope, op and frame tag.
    if body.len() + 128 <= framing::MAX_REQUEST_CTRL_FRAME {
        Ok((PartnerPayload::Inline(Box::new(update)), None))
    } else {
        let update_bytes = body.len();
        Ok((PartnerPayload::Framed { update_bytes }, Some(body)))
    }
}

pub(super) fn update(backend: &PeerBackend, update: FsPartnerUpdate) -> io::Result<PartnerReply> {
    let job = update.job_id.clone();
    let (payload, body) = payload(update)?;
    if body.as_ref().is_some_and(|bytes| bytes.len() > MAX_UPDATE_BYTES) {
        let device = &backend.initial_endpoint().presence.device_name;
        return Ok(PartnerReply {
            refused: Some(partner::Refusal::RecordTooLarge.text(device)),
            ..Default::default()
        });
    }
    let mut stream = open(backend)?;
    let request = Ctrl::Fs {
        req: FsRequest::PartnerUpdate(payload),
        lease: None,
    };
    let exchange = async {
        framing::send_ctrl(&mut stream.send, &request).await?;
        if let Some(bytes) = body {
            framing::send_tagged(&mut stream.send, framing::TAG_DATA, &bytes).await?;
        }
        let mut queued = Vec::new();
        loop {
            let (tag, bytes) =
                framing::recv_tagged_limited(&mut stream.recv, PARTNER_FRAME_LIMIT).await?;
            match peer_stream::decode(tag, &bytes)? {
                FsResponse::PartnerUpdate(mut reply) => {
                    if reply.digest.as_deref().is_some_and(|digest| {
                        digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit())
                    }) || queued.len() + reply.commands.len() > partner::MAX_PENDING {
                        return Err(invalid("Ungültige Gegenstück-Antwort"));
                    }
                    queued.append(&mut reply.commands);
                    reply.commands = queued;
                    return Ok(reply);
                }
                FsResponse::Partner { event: PartnerEvent::Commands { job_id, commands } }
                    if job_id == job && !commands.is_empty()
                        && queued.len() + commands.len() <= partner::MAX_PENDING =>
                {
                    queued.extend(commands);
                }
                _ => return Err(invalid("Unerwartete Gegenstück-Antwort")),
            }
        }
    };
    let result = backend.node.block_on_route(
        stream.generation,
        io_deadline::run("Share partner update", exchange),
    );
    if let Err(error) = &result {
        abort(backend, &mut stream, error);
    }
    result
}

struct Guard(Arc<AtomicBool>);

impl Drop for Guard {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
    }
}

pub(super) fn watch(
    backend: PeerBackend,
    tx: Sender<PartnerEvent>,
) -> io::Result<ChangeSubscription> {
    let mut stream = open(&backend)?;
    let cancel = Arc::new(AtomicBool::new(false));
    let guard = Guard(cancel.clone());
    std::thread::Builder::new()
        .name("share-partner-watch".into())
        .spawn(move || {
            let result = backend.node.block_on_route(
                stream.generation,
                receive(&mut stream, &tx, &cancel),
            );
            if let Err(error) = result {
                abort(&backend, &mut stream, &error);
            }
        })?;
    Ok(ChangeSubscription::new(guard))
}

pub(super) fn notice(response: FsResponse) -> io::Result<Option<PartnerEvent>> {
    match response {
        FsResponse::Partner { event: PartnerEvent::Unknown } => Ok(None),
        FsResponse::Partner { event } => {
            if let PartnerEvent::Commands { job_id, commands } = &event {
                if !partner::valid_job_id(job_id) || commands.len() > partner::MAX_PENDING {
                    return Err(invalid("Ungültige Gegenstück-Befehle"));
                }
            }
            Ok(Some(event))
        }
        _ => Err(invalid("Unerwartete Gegenstück-Meldung")),
    }
}

async fn receive(
    stream: &mut OpenedPeerStream,
    tx: &Sender<PartnerEvent>,
    cancel: &AtomicBool,
) -> io::Result<()> {
    let request = Ctrl::Fs {
        req: FsRequest::PartnerWatch(FsPartnerWatch {}),
        lease: None,
    };
    io_deadline::run("Share partner watch", framing::send_ctrl(&mut stream.send, &request)).await?;
    // Never discard a command under backpressure. Drop interrupts both
    // the silent read and a wait for room in the caller's channel.
    let reader = async {
        loop {
            let (tag, bytes) = io_deadline::run_for(
                "Share partner notice",
                Duration::from_secs(SILENT_SECS),
                framing::recv_tagged_limited(&mut stream.recv, PARTNER_FRAME_LIMIT),
            )
            .await?;
            let Some(mut event) = notice(peer_stream::decode(tag, &bytes)?)? else {
                continue;
            };
            loop {
                match tx.try_send(event) {
                    Ok(()) => break,
                    Err(TrySendError::Disconnected(_)) => {
                        return Err(io::Error::from(io::ErrorKind::Interrupted));
                    }
                    Err(TrySendError::Full(pending)) => event = pending,
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        }
    };
    let canceled = async {
        while !cancel.load(Ordering::Acquire) {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        Err(io::Error::from(io::ErrorKind::Interrupted))
    };
    tokio::select! {
        result = reader => result,
        result = canceled => result,
    }
}
