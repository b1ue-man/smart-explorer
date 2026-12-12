//! A WatchExport fallback, using the same authorized walk and folder keys
//! as sync. Only notices leave the device; keys are session-local hints.
use super::{hold, next_generation, notify, resolve_roots, unavailable, End, EndKind};
use crate::{
    analytics::Progress,
    share::{
        analysis_admission,
        analysis_resources::Reservation,
        fs_access::FsAccess,
        fs_response::{
            FsHashWalkMessage, FsWatchEvent, ALIVE_SECS, MAX_NOTICE_PATHS, STREAM_FRAME_LIMIT,
        },
        session::PeerPrincipal,
        wire::{FsHashWalk, FsResponse},
    },
};
use iroh::endpoint::SendStream;
use std::{collections::BTreeMap, io, time::Duration};
use tokio::sync::mpsc;

pub(super) fn fallback_interval(seconds: Option<u64>, end: &End) -> Option<Duration> {
    // A re-exported peer propagates its unsupported watch as an Ended text.
    let unsupported = end.kind == EndKind::Unsupported
        || (end.kind == EndKind::Remote
            && end.reason.starts_with("Keine Änderungsereignisse; Abfrage aktiv"));
    seconds
        .filter(|&secs| unsupported && secs > 0)
        .map(|secs| Duration::from_secs(secs.max(30)))
}

pub(super) async fn serve(
    mut send: SendStream,
    path: String,
    access: FsAccess,
    progress: Progress,
    principal: PeerPrincipal,
    interval: Duration,
    generation: u64,
) -> io::Result<()> {
    let stopped = send.stopped();
    tokio::pin!(stopped);
    let mut alive = tokio::time::interval(Duration::from_secs(ALIVE_SECS));
    let mut state = State {
        known: None,
        generation,
    };
    loop {
        let scan = round(&path, access.clone(), progress.clone(), principal.clone());
        tokio::pin!(scan);
        let next = loop {
            tokio::select! {
                _ = &mut stopped => return Ok(()),
                _ = alive.tick() => notify(&mut send, &access, FsWatchEvent::Alive).await?,
                result = &mut scan => break result,
            }
        };
        access.check_read()?;
        progress.check_cancel()?;
        match next {
            Ok(snapshot) => {
                if let Some(event) = state.advance(snapshot)? {
                    let _awake = hold();
                    notify(&mut send, &access, event).await?;
                }
            }
            Err(error) => return unavailable(&mut send, &access, poll_end(error)).await,
        }

        // Sleep between rounds, including after a slow scan: never catch up by
        // immediately scanning again. Keep the stream live, not the device.
        let started = tokio::time::Instant::now();
        loop {
            let left = interval.saturating_sub(started.elapsed());
            if left.is_zero() {
                break;
            }
            tokio::select! {
                _ = &mut stopped => return Ok(()),
                _ = alive.tick() => notify(&mut send, &access, FsWatchEvent::Alive).await?,
                // Bound timer deadlines even for an arbitrary wire u64.
                _ = tokio::time::sleep(left.min(Duration::from_secs(ALIVE_SECS))) => {},
            }
        }
    }
}

fn poll_end(error: io::Error) -> End {
    let exhausted = error.kind() == io::ErrorKind::OutOfMemory;
    let mut end = End::from(error);
    if exhausted {
        end.kind = EndKind::Unsupported;
    }
    end
}

async fn round(
    path: &str,
    access: FsAccess,
    p: Progress,
    principal: PeerPrincipal,
) -> io::Result<Snapshot> {
    let ticket = analysis_admission::host().enqueue(principal);
    let permit = ticket.acquire().await;
    access.check_read()?;
    p.check_cancel()?;
    let mut snapshot = Snapshot {
        keys: BTreeMap::new(),
        complete: true,
        _hold: Reservation::metadata(4096 + path.len() as u64)?,
    };
    let (tx, mut rx) = mpsc::channel(2);
    let request = FsHashWalk {
        path: path.into(),
        // No contents are read. Keep every folder key, not only the highest
        // matching keys (as when known prefixes are given to the walker).
        meta: true,
        keys: true,
        keys_only: true,
        ..FsHashWalk::default()
    };
    let worker_access = access.clone();
    let worker_progress = p.clone();
    std::thread::Builder::new()
        .name("share-watch-poll".into())
        .stack_size(crate::analytics::SCAN_THREAD_STACK_BYTES)
        .spawn(move || {
            let _permit = permit;
            let _awake = hold();
            let result = resolve_roots(&request.path, &worker_access, &worker_progress)
                .and_then(|_| {
                    crate::share::host_hash_walk::run(
                        request,
                        worker_access,
                        tx.clone(),
                        worker_progress.cancel.clone(),
                        worker_progress,
                    )
                });
            if let Err(error) = result {
                let _ = tx.blocking_send(Err(error));
            }
        })?;
    while let Some(response) = rx.recv().await {
        access.check_read()?;
        p.check_cancel()?;
        match response? {
            FsResponse::HashWalk {
                message: FsHashWalkMessage::Key {
                    rel,
                    key,
                    tally: Some(tally),
                    same: false,
                },
            } => {
                snapshot.complete &= tally.clean();
                snapshot.insert(rel, &key)?;
            }
            FsResponse::HashWalk {
                message: FsHashWalkMessage::Done { entries: 0, omitted: 0 },
            } if snapshot.keys.contains_key("") => return Ok(snapshot),
            _ => return Err(incomplete_walk()),
        }
    }
    Err(incomplete_walk())
}

fn incomplete_walk() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "Unvollständige Ordnerschlüssel-Abfrage",
    )
}

struct Snapshot {
    keys: BTreeMap<String, u128>,
    complete: bool,
    _hold: Reservation,
}

impl Snapshot {
    fn insert(&mut self, rel: String, key: &str) -> io::Result<()> {
        // Same 16-byte prefix used by the keyed walk's known list. Charge
        // the retained path and map storage too, for both live snapshots.
        let key = key
            .get(..32)
            .filter(|_| key.len() == 64)
            .and_then(|prefix| u128::from_str_radix(prefix, 16).ok())
            .ok_or_else(incomplete_walk)?;
        self._hold.add(16 + 96 + rel.capacity() as u64)?;
        if self.keys.insert(rel, key).is_some() {
            return Err(incomplete_walk());
        }
        Ok(())
    }
}

struct State {
    known: Option<Snapshot>,
    generation: u64,
}

impl State {
    fn advance(&mut self, next: Snapshot) -> io::Result<Option<FsWatchEvent>> {
        let complete = next.complete;
        let Some(old) = self.known.replace(next) else {
            return Ok(Some(FsWatchEvent::Ready {
                generation: self.generation,
                complete,
            }));
        };
        let Some(next) = &self.known else {
            return Err(incomplete_walk());
        };
        if old.complete != complete {
            self.generation = next_generation(self.generation)?;
            return Ok(Some(FsWatchEvent::Ready {
                generation: self.generation,
                complete,
            }));
        }
        let changed = next
            .keys
            .iter()
            .filter(|(rel, key)| old.keys.get(*rel) != Some(*key))
            .map(|(rel, _)| rel);
        let removed = old.keys.keys().filter(|rel| !next.keys.contains_key(*rel));
        let mut affected = changed.chain(removed).peekable();
        if affected.peek().is_none() {
            return Ok(None);
        }
        self.generation = next_generation(self.generation)?;
        let mut paths = Vec::new();
        let mut wire_bytes = 1024usize; // Response framing and fixed fields.
        for rel in affected {
            // Partial rounds are hints, not a basis for a precise rescan.
            wire_bytes = wire_bytes.saturating_add(rel.len().saturating_mul(6).saturating_add(3));
            if !complete
                || paths.len() == MAX_NOTICE_PATHS
                || wire_bytes > STREAM_FRAME_LIMIT
                || (!rel.is_empty() && !crate::share::peer_stream::relative(rel))
            {
                return Ok(Some(FsWatchEvent::Overflow {
                    generation: self.generation,
                }));
            }
            paths.push(rel.clone());
        }
        Ok(Some(FsWatchEvent::Changed {
            generation: self.generation,
            paths,
        }))
    }
}

#[cfg(test)]
#[path = "host_watch_poll_tests.rs"]
mod tests;
