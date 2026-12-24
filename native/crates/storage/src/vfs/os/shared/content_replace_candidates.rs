//! Candidate collection, deduplication and worker dispatch for `content_replace`.
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::agent_proto::{
    ContentEvent, HitRef, ReplaceSelection, ReplaceSkip, SkipReason,
};

use super::super::content_replace_write::{process, Candidate};
use super::super::VfsResult;
use super::Run;

/// How often the reader of the search's events looks at the cancel flag.
const CANCEL_POLL: Duration = Duration::from_millis(100);

/// The content: the files of the selection or the search, on every core
/// for a local backend, else one after the other. `Ok(Some(n))`: the search
/// read `n` files.
pub(super) fn content_stage(run: &Run<'_>) -> VfsResult<Option<u64>> {
    let request = run.request;
    let threads = if run.backend.is_local() {
        rayon::current_num_threads().max(1)
    } else {
        1
    };
    std::thread::scope(|scope| {
        let (todo, work) = crossbeam_channel::bounded::<Candidate>(threads * 4);
        for _ in 0..threads {
            let work = work.clone();
            scope.spawn(move || {
                for candidate in work {
                    if !run.stopped() {
                        process(run, candidate);
                    }
                }
            });
        }
        drop(work);
        match &request.selection {
            ReplaceSelection::All => search(run, todo),
            ReplaceSelection::Files(files) => {
                let mut seen: HashSet<&str> = HashSet::with_capacity(files.len());
                for rel in files {
                    if !seen.insert(rel.as_str()) {
                        continue;
                    }
                    let candidate = Candidate {
                        rel: rel.clone(),
                        listed: None,
                        hits: None,
                    };
                    if run.stopped() || todo.send(candidate).is_err() {
                        break;
                    }
                }
                Ok(None)
            }
            ReplaceSelection::Hits(hits) => {
                for (rel, hits) in by_file(hits) {
                    let listed = hits.first().map(|hit| (hit.size, hit.mtime_ms));
                    let candidate = Candidate {
                        rel,
                        listed,
                        hits: Some(hits),
                    };
                    if run.stopped() || todo.send(candidate).is_err() {
                        break;
                    }
                }
                Ok(None)
            }
        }
    })
}

/// The search of the run's query (every file with a match, once): its hits
/// go to the workers, its skips and progress to the run's receiver.
fn search(run: &Run<'_>, todo: crossbeam_channel::Sender<Candidate>) -> VfsResult<Option<u64>> {
    let mut query = run.request.query.clone();
    query.files_only = true;
    query.max_hits = 0;
    query.context_lines = 0;
    let halt = AtomicBool::new(run.stopped());
    let (events, received) = crossbeam_channel::bounded::<ContentEvent>(1024);
    let searched = std::thread::scope(|scope| {
        let halt = &halt;
        scope.spawn(move || {
            let mut seen = HashSet::new();
            loop {
                match received.recv_timeout(CANCEL_POLL) {
                    Ok(event) => forward(run, event, &mut seen, &todo, halt),
                    Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
                    Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
                }
                if run.stopped() {
                    halt.store(true, Ordering::Relaxed);
                }
            }
        });
        super::super::content_search(run.backend, run.root, &query, events, halt)
    });
    searched.map(|summary| Some(summary.files_searched))
}

/// One event of the search: a file with a match to the workers (once), a
/// skip and the progress to the run's receiver.
fn forward(
    run: &Run<'_>,
    event: ContentEvent,
    seen: &mut HashSet<String>,
    todo: &crossbeam_channel::Sender<Candidate>,
    halt: &AtomicBool,
) {
    match event {
        ContentEvent::Hits {
            rel,
            size,
            mtime_ms,
            ..
        } => {
            if seen.insert(rel.clone()) {
                let candidate = Candidate {
                    rel,
                    listed: Some((size, mtime_ms)),
                    hits: None,
                };
                if todo.send(candidate).is_err() {
                    halt.store(true, Ordering::Relaxed);
                }
            }
        }
        ContentEvent::Skipped { rel, reason } => match reason {
            // Binary files hold no text to replace. Notepad++ passes them silently;
            // se names them with their reason, as its search does on every surface
            // (docs/oberflaechen/dateisuche.md, "Verhalten, das alle Oberflächen gleich halten").
            SkipReason::Binary => run.skip(&rel, ReplaceSkip::Binary),
            SkipReason::Unreadable(cause) => run.skip(&rel, ReplaceSkip::Unreadable(cause)),
            SkipReason::UnlistableFolder(cause) => {
                run.skip(&rel, ReplaceSkip::UnlistableFolder(cause))
            }
        },
        ContentEvent::Progress { files, .. } => {
            run.searched.store(files, Ordering::Relaxed);
            run.progress();
        }
    }
}

/// The hits of a selection per file, in the order the files first appear.
fn by_file(hits: &[HitRef]) -> Vec<(String, Vec<HitRef>)> {
    let mut order = Vec::new();
    let mut groups: HashMap<&str, Vec<HitRef>> = HashMap::new();
    for hit in hits {
        let group = groups.entry(hit.rel.as_str()).or_insert_with(|| {
            order.push(hit.rel.clone());
            Vec::new()
        });
        group.push(hit.clone());
    }
    order
        .into_iter()
        .map(|rel| {
            let hits = groups.remove(rel.as_str()).unwrap_or_default();
            (rel, hits)
        })
        .collect()
}
