//! Looks at many selected entries at once. A selection of single files (the
//! pictures of a memory card) costs one listing of their folder or a few
//! parallel requests here, never one request after another per file before
//! the first byte moves (2026-12-30).
use super::super::engine_names::{base_name, parent_path};
use super::super::flow::{classify_error, flow_for};
use super::super::flow_control::OpOutcome;
use super::super::walk_listers::{native, BackendLister, Lister, LocalLister};
use super::job_store::{snapshot, snapshot_checked};
use super::view::Side;
use crate::transfer::job_record::SourceGuard;
use std::collections::{HashMap, HashSet};
use std::io;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// Selected entries of one folder from which one listing answers them all;
/// fewer are inspected one by one, so a small selection from a huge folder
/// never lists it.
const LIST_FROM: usize = 16;
/// Threads that look at selected entries at once, the caller's included.
const LOOKERS: usize = 8;

/// The entries of `paths` that a listing of their folder shows as plain
/// files (no folder, link or special file, the name listed once). Every other
/// entry is left to the caller's own inspection, also when the listing fails.
pub(super) fn listed_files(side: Side<'_>, paths: &[&str], cancel: &AtomicBool) -> HashSet<String> {
    let mut folders: HashMap<String, Vec<&str>> = HashMap::new();
    for path in paths {
        folders.entry(parent_path(path)).or_default().push(path);
    }
    let mut files = HashSet::new();
    for (folder, members) in folders {
        if members.len() < LIST_FROM || cancel.load(Ordering::Acquire) {
            continue;
        }
        let listed = crate::source_media::with_cancellation(cancel, || match side {
            Side::Local => LocalLister.list(&folder),
            Side::Remote(backend) => BackendLister(backend).list(&folder),
        });
        let Ok(listed) = listed else {
            continue;
        };
        let mut plain: HashMap<&str, bool> = HashMap::with_capacity(listed.len());
        for entry in &listed {
            let file = !entry.is_dir && !entry.is_link && entry.problem.is_none();
            plain
                .entry(entry.name.as_str())
                .and_modify(|once| *once = false)
                .or_insert(file);
        }
        files.extend(
            members
                .into_iter()
                .filter(|path| plain.get(base_name(path)) == Some(&true))
                .map(str::to_string),
        );
    }
    files
}

/// `snapshot` of every path, in order. Several at once, on a remote side
/// under its connection's flow; one after another on an optical drive, which
/// serves one reader. Fails only when the job is canceled.
pub(super) fn snapshots(
    side: Side<'_>,
    paths: &[&str],
    cancel: &AtomicBool,
) -> io::Result<Vec<SourceGuard>> {
    let threads = lookers(side, paths);
    let next = AtomicUsize::new(0);
    let look = || {
        crate::source_media::with_cancellation(cancel, || {
            let mut seen = Vec::new();
            while !cancel.load(Ordering::Acquire) {
                let index = next.fetch_add(1, Ordering::Relaxed);
                let Some(path) = paths.get(index) else {
                    break;
                };
                let Some(guard) = look_at(side, path, cancel) else {
                    break;
                };
                seen.push((index, guard));
            }
            seen
        })
    };
    let mut guards: Vec<Option<SourceGuard>> = vec![None; paths.len()];
    std::thread::scope(|scope| {
        // A refused thread only means fewer lookers: this one looks as well.
        let helpers: Vec<_> = (1..threads)
            .map_while(|_| {
                std::thread::Builder::new()
                    .name("transfer-source-look".into())
                    .spawn_scoped(scope, look)
                    .ok()
            })
            .collect();
        let mut seen = look();
        for helper in helpers {
            // What a failed helper did not deliver is looked at below.
            seen.extend(helper.join().unwrap_or_default());
        }
        for (index, guard) in seen {
            guards[index] = guard;
        }
    });
    if cancel.load(Ordering::Acquire) {
        return Err(io::Error::new(
            io::ErrorKind::Interrupted,
            super::super::cancel::CANCELED_ERROR,
        ));
    }
    Ok(guards
        .into_iter()
        .zip(paths)
        .map(|(guard, path)| guard.unwrap_or_else(|| snapshot(side, path)))
        .collect())
}

/// One entry: `Some(None)` when the connection was too busy to answer (it is
/// asked again alone, after the others), `None` once the job is canceled.
fn look_at(side: Side<'_>, path: &str, cancel: &AtomicBool) -> Option<Option<SourceGuard>> {
    let permit = match side {
        Side::Local => None,
        Side::Remote(backend) => Some(flow_for(backend, path).acquire_meta(cancel)?),
    };
    let looked = snapshot_checked(side, path);
    let outcome = match &looked {
        Ok(_) => OpOutcome::Done,
        Err(error) => classify_error(error),
    };
    let busy = outcome == OpOutcome::Overload;
    if let Some(permit) = permit {
        permit.finish(outcome);
    }
    Some(match looked {
        Ok(guard) => Some(guard),
        Err(_) if busy => None,
        Err(_) => Some(SourceGuard::unverified(path)),
    })
}

fn lookers(side: Side<'_>, paths: &[&str]) -> usize {
    let Some(first) = paths.first() else {
        return 1;
    };
    let most = match side {
        Side::Local => match crate::source_media::probe(&native(first)) {
            Ok(None) => LOOKERS,
            Ok(Some(_)) | Err(_) => 1,
        },
        Side::Remote(backend) => flow_for(backend, first).limit().min(LOOKERS),
    };
    most.min(paths.len()).max(1)
}

#[cfg(test)]
#[path = "source_looks_tests.rs"]
mod tests;
