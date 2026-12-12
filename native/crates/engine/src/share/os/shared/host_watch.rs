//! Watch sessions retain native handles and preserve overflow and partial coverage.
//!
//! The system is kept awake only while the watch works (A12 of plan
//! 2026-11-06-akku-rechte): while it waits for admission, sets up and
//! reports `Ready`, and while changes are read and sent. A quiet watch holds
//! nothing: a change on this device happens only while it is awake, and a
//! subscriber that hears nothing for `SILENT_SECS` subscribes again and
//! rescans (`Ready` says earlier changes are not all known).
use crate::{
    analytics::Progress,
    share::{
        framing,
        fs_access::FsAccess,
        fs_policy::{normalized, within},
        fs_response::FsWatchEvent,
        host_list, io_deadline,
        session::PeerPrincipal,
        storage_roots,
        wire::{FsResponse, FsWatch},
    },
    watch,
};
use iroh::endpoint::SendStream;
use std::{
    collections::{HashMap, HashSet},
    io,
    time::Duration,
};

#[path = "host_watch_poll.rs"]
mod poll;

struct End {
    reason: String,
    kind: EndKind,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EndKind {
    Unsupported,
    Remote,
    Other,
}

impl From<io::Error> for End {
    fn from(error: io::Error) -> Self {
        Self {
            kind: if error.kind() == io::ErrorKind::Unsupported {
                EndKind::Unsupported
            } else {
                EndKind::Other
            },
            reason: error.to_string(),
        }
    }
}

impl End {
    fn event(self) -> FsWatchEvent {
        FsWatchEvent::Unavailable {
            reason: self.reason,
            unsupported: self.kind == EndKind::Unsupported,
        }
    }
}

struct Session {
    _roots: storage_roots::Roots,
    _hold: crate::share::analysis_resources::Reservation,
    _pins: Vec<crate::local_access::DirectoryHandle>,
    local: Vec<watch::WatchHandle>,
    paths: HashMap<watch::WatchId, String>,
    remote: Vec<crate::vfs::ChangeSubscription>,
    remote_rx: Vec<(
        String,
        crossbeam_channel::Receiver<crate::vfs::ChangeNotice>,
    )>,
    rx: crossbeam_channel::Receiver<watch::WatchMessage>,
}

pub(in crate::share) async fn serve(
    mut send: SendStream,
    request: FsWatch,
    access: FsAccess,
    principal: PeerPrincipal,
) -> io::Result<()> {
    // Admission, setup and the first `Ready` are work.
    let awake = Some(hold());
    let p = Progress::default();
    access.register_cancel(&p.cancel)?;
    let authority = access.clone();
    let _stop = crate::share::host_stream::Stop(p.cancel.clone());
    // Not named `hold`: that would shadow `hold()` for the change loop below.
    let reservation = crate::share::analysis_resources::Reservation::metadata(
        4096 + request.path.capacity() as u64,
    )?;
    let stopped = send.stopped();
    tokio::pin!(stopped);
    let ticket = crate::share::analysis_admission::watch_setup().enqueue(principal.clone());
    let acquire = ticket.acquire();
    tokio::pin!(acquire);
    let mut alive =
        tokio::time::interval(Duration::from_secs(crate::share::fs_response::ALIVE_SECS));
    let permit = loop {
        tokio::select! {
            _ = &mut stopped => return Ok(()),
            permit = &mut acquire => break permit,
            _ = alive.tick() => { notify(&mut send,&authority,FsWatchEvent::Alive).await?; },
        }
    };
    let (result, mut receive) = tokio::sync::oneshot::channel();
    let worker_progress = p.clone();
    let path = request.path.clone();
    std::thread::Builder::new()
        .name("share-watch-setup".into())
        .spawn(move || {
            let _permit = permit;
            let prepared = setup(&path, access, worker_progress, reservation);
            let _ = result.send(prepared);
        })?;
    let session = loop {
        tokio::select! {
            _ = &mut stopped => return Ok(()),
            result = &mut receive => break result.map_err(io::Error::other)?,
            _ = alive.tick() => { notify(&mut send,&authority,FsWatchEvent::Alive).await?; },
        }
    };
    let mut generation = 0;
    let end = match session {
        Ok(session) => match serve_native(
            &mut send,
            &authority,
            &p,
            session,
            &mut generation,
            awake,
        )
        .await?
        {
            Some(end) => end,
            None => return Ok(()),
        },
        Err(error) => {
            drop(awake);
            End::from(error)
        }
    };
    if let Some(interval) = poll::fallback_interval(request.poll_secs, &end) {
        return poll::serve(
            send, request.path, authority, p, principal, interval, generation,
        )
        .await;
    }
    unavailable(&mut send, &authority, end).await
}

async fn serve_native(
    send: &mut SendStream,
    authority: &FsAccess,
    p: &Progress,
    session: Session,
    generation: &mut u64,
    mut awake: Option<crate::keep_awake::KeepAwake>,
) -> io::Result<Option<End>> {
    let Session {
        _roots,
        _hold,
        _pins,
        local,
        paths,
        remote,
        remote_rx,
        rx,
    } = session;
    let stopped = send.stopped();
    tokio::pin!(stopped);
    let mut alive =
        tokio::time::interval(Duration::from_secs(crate::share::fs_response::ALIVE_SECS));
    let mut tick = tokio::time::interval(Duration::from_millis(100));
    let mut ready = HashSet::new();
    let mut remote_ready = HashSet::new();
    let mut complete = true;
    let mut announced = false;
    // Empty synthetic exports are live too; policy revocation closes the session.
    if local.is_empty() && remote.is_empty() {
        notify(
            send,
            authority,
            FsWatchEvent::Ready {
                generation: *generation,
                complete: true,
            },
        )
        .await?;
        announced = true;
    }
    loop {
        tokio::select! {
            _ = &mut stopped => return Ok(None),
            _ = alive.tick() => { notify(send,authority,FsWatchEvent::Alive).await?; },
            _ = tick.tick() => {
                authority.check_read()?;
                p.check_cancel()?;
                let mut changed = Vec::new(); let mut overflow = false;
                let mut working = !announced;
                for message in rx.try_iter() {
                    working = true;
                    let prefix = paths.get(&message.id).map_or("",String::as_str);
                    match message.event {
                        watch::WatchEvent::Ready(coverage) => {
                            ready.insert(message.id); complete &= coverage == watch::Coverage::Complete;
                        }
                        watch::WatchEvent::Change(change) => changed.push(relative(prefix,&change.rel)),
                        watch::WatchEvent::Overflow => overflow = true,
                        watch::WatchEvent::Unavailable(reason) => {
                            let kind = if reason == watch::UnavailableReason::Unsupported {
                                EndKind::Unsupported
                            } else {
                                EndKind::Other
                            };
                            return Ok(Some(End { reason: format!("{reason:?}"), kind }));
                        }
                    }
                }
                for (index,(prefix,receiver)) in remote_rx.iter().enumerate() {
                    for notice in receiver.try_iter() {
                        working = true;
                        match notice {
                            crate::vfs::ChangeNotice::Ready { .. } => { remote_ready.insert(index); }
                            crate::vfs::ChangeNotice::ReadyPartial { .. } => { remote_ready.insert(index); complete=false; }
                            crate::vfs::ChangeNotice::Changed { paths,.. } => {
                                if paths.is_empty() { overflow=true; } else { changed.extend(paths.iter().map(|p| relative(prefix,p))); }
                            }
                            crate::vfs::ChangeNotice::Overflow => overflow=true,
                            crate::vfs::ChangeNotice::Ended(reason) => return Ok(Some(End { reason, kind: EndKind::Remote })),
                        }
                    }
                }
                // Held from the first message of a batch until a tick finds
                // nothing more to read or send.
                if working { let _ = awake.get_or_insert_with(hold); } else { awake = None; }
                if !announced && ready.len()==local.len() && remote_ready.len()==remote.len() {
                    notify(send,authority,FsWatchEvent::Ready { generation: *generation,complete }).await?; announced=true;
                }
                if overflow || !changed.is_empty() {
                    *generation = next_generation(*generation)?;
                    let generation = *generation;
                    let event = if overflow { FsWatchEvent::Overflow { generation } } else {
                        changed.sort(); changed.dedup();
                        if changed.len()>crate::share::fs_response::MAX_NOTICE_PATHS { changed.clear(); }
                        FsWatchEvent::Changed { generation,paths:changed }
                    };
                    notify(send,authority,event).await?;
                }
            }
        }
    }
}

fn hold() -> crate::keep_awake::KeepAwake {
    crate::keep_awake::hold(crate::keep_awake::Reason::PeerService)
}

fn next_generation(generation: u64) -> io::Result<u64> {
    generation
        .checked_add(1)
        .ok_or_else(|| io::Error::other("Watch-Generation erschöpft"))
}

fn setup(
    path: &str,
    access: FsAccess,
    p: Progress,
    mut hold: crate::share::analysis_resources::Reservation,
) -> io::Result<Session> {
    let roots = resolve_roots(path, &access, &p)?;
    hold.add(roots.roots.len() as u64 * 4096)?;
    let (tx, rx) = crossbeam_channel::bounded(64);
    let mut local = Vec::new();
    let mut paths = HashMap::new();
    let mut remote = Vec::new();
    let mut remote_rx = Vec::new();
    let mut pins = Vec::new();
    let root = format!("/{}", crate::share::fs::split_clean(path)?.join("/"));
    for target in &roots.roots {
        p.check_cancel()?;
        let prefix = target
            .visible
            .strip_prefix(root.trim_end_matches('/'))
            .unwrap_or_default()
            .trim_start_matches('/')
            .to_owned();
        if let Some(physical) = &target.physical {
            let pin = storage_roots::open_local(&target.target)?;
            let excluded = private_forms(&storage_roots::excluded());
            let base = physical.clone();
            let filter = watch::WatchFilter::new(move |entry| {
                !entry.rel.split('/').any(host_list::hidden)
                    && !watch_excluded(&base, entry.rel, &excluded)
            });
            match watch::watch_confined(
                &pin,
                physical,
                watch::WatchOptions { cross_mounts: true },
                filter,
                watch::WatchSink::Channel(tx.clone()),
            ) {
                Ok(handle) => {
                    paths.insert(handle.id(), prefix);
                    local.push(handle);
                    pins.push(pin);
                }
                Err(error) => return Err(error),
            }
        } else {
            let (sender, receiver) = crossbeam_channel::bounded(64);
            match crate::vfs::change_signal(
                &*target.target.backend,
                &target.target.path,
                // Re-exported Share subscriptions keep their original native
                // behavior. Only this watch can opt in to its poll fallback.
                if target.target.backend.scheme() == crate::vfs::Scheme::Peer {
                    Duration::ZERO
                } else {
                    Duration::from_secs(30)
                },
                sender,
            ) {
                Ok(Some(subscription)) => {
                    remote.push(subscription);
                    remote_rx.push((prefix, receiver));
                }
                Ok(None) => {
                    return Err(io::Error::new(
                        io::ErrorKind::Unsupported,
                        format!("{} kann keine Änderungen melden", target.visible),
                    ))
                }
                Err(error) => return Err(error),
            }
        }
    }
    drop(tx);
    Ok(Session {
        _roots: roots,
        _hold: hold,
        _pins: pins,
        local,
        paths,
        remote,
        remote_rx,
        rx,
    })
}

fn resolve_roots(path: &str, access: &FsAccess, p: &Progress) -> io::Result<storage_roots::Roots> {
    let roots = storage_roots::resolve(path, access, p)?;
    if let Some(kind) = roots.plan.first_failure_kind() {
        // A refused root stays a refusal on the wire (E11: a vault drive).
        let mut failures = Vec::new();
        roots.plan.failures(&mut failures);
        return Err(io::Error::new(
            kind,
            failures.into_iter().next().unwrap_or_default(),
        ));
    }
    Ok(roots)
}
/// The normalized spellings of host places no peer may see.
fn private_forms(places: &[std::path::PathBuf]) -> Vec<String> {
    places
        .iter()
        .map(|place| normalized(&place.to_string_lossy()))
        .collect()
}

/// R-FS-2, E11: whether `rel` below the watched `base` lies in a host place
/// no peer may see: the private places of the watch start, or a vault drive
/// mounted since (as published; the filter runs on the watch service
/// thread and does no I/O). A folder answered `true` is not watched below.
fn watch_excluded(base: &std::path::Path, rel: &str, excluded: &[String]) -> bool {
    // `base` can end in a separator (`PathBuf::join("")` of an export root
    // whose target is the root itself): normalizing it first keeps `//` out
    // of the joined text, which no place would match (Windows reports the
    // changes below a vault drive through this filter; E11).
    let base = normalized(&base.to_string_lossy());
    let path = normalized(&format!("{base}/{rel}"));
    excluded.iter().any(|place| within(&path, place))
        || private_forms(&crate::share::fs_host_policy::vault_roots())
            .iter()
            .any(|place| within(&path, place))
}

fn relative(prefix: &str, rel: &str) -> String {
    match (prefix.is_empty(), rel.is_empty()) {
        (true, _) => rel.into(),
        (_, true) => prefix.into(),
        _ => format!("{prefix}/{rel}"),
    }
}
/// `unsupported`: this path can never report changes here (M14); the
/// subscriber then polls instead of subscribing again.
async fn unavailable(send: &mut SendStream, access: &FsAccess, end: End) -> io::Result<()> {
    let _awake = hold();
    notify(send, access, end.event()).await?;
    send.finish().map_err(io::Error::other)
}
async fn notify(send: &mut SendStream, access: &FsAccess, event: FsWatchEvent) -> io::Result<()> {
    access.check_read()?;
    io_deadline::run(
        "Share watch notice",
        framing::reply(send, FsResponse::Watch { event }),
    )
    .await
}

#[cfg(test)]
#[path = "host_watch_task_tests.rs"]
mod task_tests;
