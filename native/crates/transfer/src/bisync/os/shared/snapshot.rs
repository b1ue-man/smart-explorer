use crate::transfer::flow_for;
use crate::vfs::Backend;
use std::io;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;

use super::snapshot_dir::WalkContext;
pub use super::snapshot_hash::HashMode;
pub(super) use super::snapshot_hash::{hash_mode, md5_hex_to_u64, md5_to_u64};
use super::snapshot_types::DirSet;
use super::snapshot_walk::walk_tree;
use super::sync_flows::next_job;
use super::sync_overload::Progress;
use super::types::{Baseline, BisyncOptions, Tree};

/// What to skip while walking: hidden files, ignore globs (matched on the
/// relative path), and size/age bounds (Group G). A bound of 0 means "no limit".
pub struct WalkFilter<'a> {
    pub include_hidden: bool,
    pub ignore: &'a globset::GlobSet,
    /// The patterns of `ignore` a walk next to the data evaluates with the
    /// same meaning (`syncjobs::JobIgnore::host`, compiled together with
    /// `ignore`; empty = the walk applies no pattern). Only ever a subset of
    /// `ignore`: such a walk never leaves out more than this device does.
    pub host_ignore: &'a [String],
    /// The setup's `keep` and `fixed` rules (`syncjobs::JobIgnore::keep`);
    /// `None` = `ignore` alone decides, as before.
    pub keep: Option<&'a super::KeepRules>,
    /// Only include files with `min_size <= size <= max_size` (bytes; 0 = off).
    pub min_size: u64,
    pub max_size: u64,
    /// Only include files modified within `[after_mtime_ms, before_mtime_ms]`
    /// (unix ms; 0 = off on that side).
    pub after_mtime_ms: i64,
    pub before_mtime_ms: i64,
}

impl<'a> WalkFilter<'a> {
    /// Left out of the walk: not listed and not entered. With `keep` rules
    /// an excluded folder holding an anchored `!` line is entered, and its
    /// entries decide for themselves (`bisync::KeepRules::skips`).
    pub(super) fn ignored(&self, relative: &str, directory_like: bool) -> bool {
        match self.keep {
            Some(rules) => rules.skips(self.ignore, relative, directory_like),
            None => {
                self.ignore.is_match(relative)
                    || (directory_like && self.ignore.is_match(format!("{relative}/")))
            }
        }
    }

    /// A filter with no size/age bounds (the common case).
    pub fn basic(include_hidden: bool, ignore: &'a globset::GlobSet) -> Self {
        WalkFilter {
            include_hidden,
            ignore,
            host_ignore: &[],
            keep: None,
            min_size: 0,
            max_size: 0,
            after_mtime_ms: 0,
            before_mtime_ms: 0,
        }
    }

    /// The filter a walk next to the data applies for this one
    /// (`agent_proto::walk_filter`); `None` when it would leave nothing out.
    pub(super) fn host_spec(&self) -> Option<std::sync::Arc<crate::agent_proto::WalkFilterSpec>> {
        let spec = crate::agent_proto::WalkFilterSpec {
            skip_hidden: !self.include_hidden,
            patterns: self.host_ignore.to_vec(),
            // As globset's candidate path on this device.
            backslash_separates: std::path::is_separator('\\'),
            min_size: self.min_size,
            max_size: self.max_size,
            after_mtime_ms: self.after_mtime_ms,
            before_mtime_ms: self.before_mtime_ms,
        };
        (!spec.is_empty()).then(|| std::sync::Arc::new(spec))
    }

    /// Does a file of this size/mtime pass the size & age bounds?
    pub(super) fn size_age_ok(&self, size: u64, mtime_ms: i64) -> bool {
        if self.min_size > 0 && size < self.min_size {
            return false;
        }
        if self.max_size > 0 && size > self.max_size {
            return false;
        }
        if self.after_mtime_ms > 0 && mtime_ms < self.after_mtime_ms {
            return false;
        }
        if self.before_mtime_ms > 0 && mtime_ms > self.before_mtime_ms {
            return false;
        }
        true
    }
}

/// An empty filter (include everything) — handy for tests / "no settings".
pub fn empty_globset() -> globset::GlobSet {
    globset::GlobSetBuilder::new().build().unwrap()
}

/// One side's last-known tree (rel → Sig) reconstructed from the saved baseline,
/// used by `walk_files` to reuse stored hashes for files whose size+mtime are
/// unchanged (so a large local tree isn't re-hashed on every run).
pub(super) fn prev_side(base: &Baseline, side_a: bool) -> Tree {
    base.iter()
        .filter_map(|(rel, (a, b))| (if side_a { *a } else { *b }).map(|s| (rel.clone(), s)))
        .collect()
}

/// Folders are listed concurrently: a remote side as many at once as its
/// connection's flow allows (listings may use the flow's reserved slot), a
/// local side on `parallelism()` threads (all cores) as before.
///
/// `hash` chooses the content-hash strategy (see `HashMode`). `prev` is the
/// previous run's tree for THIS side (from the saved baseline): when a file's
/// size+mtime are unchanged from `prev` we reuse its stored hash instead of
/// re-reading the file — so re-hashing a large local tree every sync is avoided.
pub fn walk_files(
    be: &dyn Backend,
    root: &str,
    cancel: &AtomicBool,
    filter: &WalkFilter,
    hash: HashMode,
    prev: Option<&Tree>,
) -> io::Result<Tree> {
    walk_snapshot(be, root, cancel, filter, hash, prev, false, false).map(|snapshot| snapshot.tree)
}

/// Mirror destinations on ID-addressed providers may contain pre-existing
/// duplicate regular-file names. The caller must preflight and apply an exact
/// dedupe plan before any path-based writes; this walk only selects the same
/// deterministic newest ID for planning.
pub(super) fn walk_files_with_duplicate_files(
    be: &dyn Backend,
    root: &str,
    cancel: &AtomicBool,
    filter: &WalkFilter,
    hash: HashMode,
    prev: Option<&Tree>,
) -> io::Result<Tree> {
    walk_snapshot(be, root, cancel, filter, hash, prev, true, false).map(|snapshot| snapshot.tree)
}

pub struct Snapshot {
    pub tree: Tree,
    pub filtered: Tree,
    pub dirs: DirSet,
    pub omissions: super::omissions::SyncOmissions,
    pub duplicates: super::snapshot_duplicates::DuplicateGroups,
}

#[allow(clippy::too_many_arguments)]
pub fn walk_snapshot(
    be: &dyn Backend,
    root: &str,
    cancel: &AtomicBool,
    filter: &WalkFilter,
    hash: HashMode,
    prev: Option<&Tree>,
    allow_duplicate_files: bool,
    fold_case: bool,
) -> io::Result<Snapshot> {
    walk_snapshot_with_options(
        be,
        root,
        cancel,
        filter,
        hash,
        prev,
        allow_duplicate_files,
        fold_case,
        BisyncOptions {
            cross_mounts: true,
            ..Default::default()
        },
    )
}

#[allow(clippy::too_many_arguments)]
pub fn walk_snapshot_with_options(
    be: &dyn Backend,
    root: &str,
    cancel: &AtomicBool,
    filter: &WalkFilter,
    hash: HashMode,
    prev: Option<&Tree>,
    allow_duplicate_files: bool,
    fold_case: bool,
    opts: BisyncOptions,
) -> io::Result<Snapshot> {
    walk_snapshot_observed(
        be,
        root,
        cancel,
        filter,
        hash,
        prev,
        allow_duplicate_files,
        fold_case,
        opts,
        None,
        (None, None),
    )
}

/// The other side of a pair (its folder keys are offered to this side's
/// walk) and the pair's key phases with this side's index.
pub(super) type PairSide<'p> = (
    Option<(&'p dyn Backend, &'p str)>,
    Option<(&'p super::snapshot_pair_keys::PairKeys, usize)>,
);

/// `walk_snapshot_with_options` that tells `listed` about every folder it
/// listed completely (G4 MS14: copies during the scan). `peer` is the other
/// side of the pair: its folder keys are offered to this side's walk too
/// (`snapshot_keyed.rs`).
#[allow(clippy::too_many_arguments)]
pub(super) fn walk_snapshot_observed(
    be: &dyn Backend,
    root: &str,
    cancel: &AtomicBool,
    filter: &WalkFilter,
    hash: HashMode,
    prev: Option<&Tree>,
    allow_duplicate_files: bool,
    fold_case: bool,
    opts: BisyncOptions,
    listed: Option<&dyn super::early_copy::FolderListed>,
    (peer, pair): PairSide<'_>,
) -> io::Result<Snapshot> {
    if cancel.load(Ordering::Acquire) {
        return Err(io::Error::new(
            io::ErrorKind::Interrupted,
            "synchronization tree walk canceled",
        ));
    }
    super::apply_boundary::guard(be, root, "", opts.cross_mounts)?;
    let omissions = Mutex::new(super::omissions::SyncOmissions::new(fold_case));
    let duplicates = Mutex::new(super::snapshot_duplicates::DuplicateGroups::new());
    let filtered = Mutex::new(Tree::new());
    let dirs = Mutex::new(DirSet::new());
    let flow = (!be.is_local()).then(|| flow_for(be, root));
    // A local side of the pair's key phases forms its keys with this walk,
    // with the filter the other side's walk applies (equal filtered folders
    // get equal keys on both sides).
    let local_keys = pair
        .filter(|(pair, side)| {
            be.is_local()
                && matches!(hash, HashMode::None | HashMode::FullFresh)
                && pair.takes_part(*side)
        })
        .map(|_| {
            let md5 = hash == HashMode::FullFresh;
            super::snapshot_local_keys::LocalKeys::new(root, md5, filter.host_spec())
        });
    let mut context = WalkContext {
        be,
        root,
        cancel,
        filter,
        hash,
        prev,
        allow_duplicate_files,
        omissions: Some(&omissions),
        duplicates: Some(&duplicates),
        filtered: Some(&filtered),
        dirs: Some(&dirs),
        opts,
        limits: super::SyncLimits::for_memory(crate::transfer::physical_memory()),
        nodes: AtomicU64::new(0),
        text_bytes: AtomicU64::new(0),
        reads: flow.clone().map(|flow| (flow, next_job())),
        progress: Progress::default(),
        log: super::run_log::current(),
        listed,
        host_listed: true,
        local: be
            .is_local()
            .then(|| super::snapshot_policy::LocalFacts::new(be, root)),
        key_files: (!be.is_local()).then(|| {
            let algorithm = (hash == HashMode::FullFresh).then_some("md5");
            super::snapshot_keyed::KeyFiles::of(be, root, peer, algorithm)
        }),
        pair,
        local_keys: local_keys.as_ref(),
    };
    let started = std::time::Instant::now();
    let tree = match super::snapshot_agent::walk_snapshot_via_agent(&context)? {
        Some(tree) => {
            super::run_log::note(
                "Scan",
                &format!(
                    "{root} vom Gegenstellen-Agenten gelesen: {} Dateien in {:.1} s",
                    tree.len(),
                    started.elapsed().as_secs_f64()
                ),
            );
            tree
        }
        None => {
            context.host_listed = false;
            let tree = walk_tree(&context, flow, be.parallelism().max(1))?;
            if let Some(log) = &context.log {
                log.line(
                    "Scan",
                    &format!(
                        "{root} vollständig gelesen: {} Dateien in {:.1} s",
                        tree.len(),
                        started.elapsed().as_secs_f64()
                    ),
                );
            }
            tree
        }
    };
    drop(context);
    if let Some((pair, side)) = pair {
        if let Some(keys) = local_keys {
            pair.submit_keys(side, Some(keys.finish()));
        }
        pair.finish(side);
    }
    if be.is_local() && hash != HashMode::None {
        crate::agent_proto::hash_cache::flush_now();
    }
    Ok(Snapshot {
        tree,
        filtered: filtered.into_inner().unwrap_or_else(|e| e.into_inner()),
        dirs: dirs.into_inner().unwrap_or_else(|e| e.into_inner()),
        omissions: omissions.into_inner().unwrap_or_else(|e| e.into_inner()),
        duplicates: duplicates.into_inner().unwrap_or_else(|e| e.into_inner()),
    })
}

/// `f` with the context of a walk of `root` that keeps its omissions,
/// filtered files and folders to itself (single-side callers).
pub(super) fn with_walk_context<T>(
    be: &dyn Backend,
    root: &str,
    cancel: &AtomicBool,
    filter: &WalkFilter,
    hash: HashMode,
    opts: BisyncOptions,
    f: impl FnOnce(&WalkContext<'_>) -> io::Result<T>,
) -> io::Result<T> {
    let omissions = Mutex::new(super::omissions::SyncOmissions::new(false));
    let filtered = Mutex::new(Tree::new());
    let dirs = Mutex::new(DirSet::new());
    let context = WalkContext {
        be,
        root,
        cancel,
        filter,
        hash,
        prev: None,
        allow_duplicate_files: false,
        omissions: Some(&omissions),
        duplicates: None,
        filtered: Some(&filtered),
        dirs: Some(&dirs),
        opts,
        limits: super::SyncLimits::for_memory(crate::transfer::physical_memory()),
        nodes: AtomicU64::new(0),
        text_bytes: AtomicU64::new(0),
        reads: None,
        progress: Progress::default(),
        log: None,
        listed: None,
        host_listed: true,
        local: None,
        key_files: None,
        pair: None,
        local_keys: None,
    };
    f(&context)
}

#[cfg(test)]
#[path = "snapshot_walk_tests.rs"]
mod walk_tests;

#[cfg(test)]
#[path = "snapshot_keep_tests.rs"]
mod keep_tests;
