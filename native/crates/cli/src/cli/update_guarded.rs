//! Guarded local moves must keep both VFS handles through publish AND cleanup.
//! Never reopen these paths as Side::Local. Use the same timestamp rule as
//! the transfer engine and the existing verified tree receipt.
use crate::cli::engine_copy::last_name;
use crate::cli::entry_kind::EntryKind;
use crate::cli::file_rule::RuleCounts;
use crate::cli::ops::{join, parent_of};
use crate::cli::target::Target;
use crate::cli::tree_guard::DestinationState;
use crate::cli::tree_observer::{TreeObserver, TreePhase};
use crate::cli::tree_ops::{
    publish_plan, remove_copied_source_verified, Omission, Permissions, TreeOutcome,
};
use crate::cli::tree_plan::{OmitCause, OmittedEntry, PlanEntry, TransferPlan};
use crate::cli::tree_spool::content_hash;
use crate::transfer::engine_names::next_numbered;
use crate::transfer::update_rule::{classify_local_time, window_ms, Case, Stamp};
use crate::vfs::{mtime_precision, open_read_regular, Backend, VfsMeta};
use std::collections::HashSet;

fn stamp(meta: &VfsMeta) -> Stamp {
    Stamp {
        size: meta.size,
        mtime_ms: meta.mtime_ms,
    }
}

fn decide(
    source: &dyn Backend,
    destination: &dyn Backend,
    entry: &PlanEntry,
    target: &VfsMeta,
    observer: &TreeObserver,
) -> Result<Case, String> {
    if target.special {
        return Err(format!("not a regular file: {}", entry.destination_path));
    }
    let a = mtime_precision(source, &entry.source_path);
    let b = mtime_precision(destination, &entry.destination_path);
    let digest = |backend: &dyn Backend, path: &str, meta: &VfsMeta| {
        let reader = open_read_regular(backend, path, meta.id.as_deref()).ok()?;
        content_hash(reader, meta.size, observer).ok().flatten()
    };
    Ok(classify_local_time(
        stamp(&entry.source),
        stamp(target),
        window_ms(a, b),
        a.local_time_shifts() || b.local_time_shifts(),
        || {
            Some(
                digest(source, &entry.source_path, &entry.source)?
                    == digest(destination, &entry.destination_path, target)?,
            )
        },
    ))
}

fn numbered(
    backend: &dyn Backend,
    path: &str,
    reserved: &mut HashSet<String>,
    observer: &TreeObserver,
) -> Result<String, String> {
    let parent = parent_of(path).ok_or("missing update destination parent")?;
    for name in next_numbered(last_name(path)) {
        observer.check()?;
        let candidate = join(&parent, &name);
        if !reserved.contains(&candidate)
            && !backend.try_exists(&candidate).map_err(|e| e.to_string())?
        {
            reserved.insert(candidate.clone());
            return Ok(candidate);
        }
    }
    Err(format!("cannot keep both files: {path}"))
}

pub(super) fn run(
    src: &Target,
    dst: &Target,
    snapshot: &VfsMeta,
    path: &str,
    observer: &TreeObserver,
) -> Result<TreeOutcome, String> {
    let (source, destination) = (&*src.backend, &*dst.backend);
    observer.set_phase(TreePhase::Planning);
    let mut plan = TransferPlan::build(
        source,
        &src.path,
        destination,
        path,
        true,
        true,
        false,
        Some(snapshot),
        observer,
    )?;
    let mut outcome = TreeOutcome::complete(path.to_owned());
    outcome.omitted = plan.omitted.iter().map(Omission::planned).collect();
    let mut counts = RuleCounts::default();
    let mut reserved = plan
        .entries
        .iter()
        .map(|e| e.destination_path.clone())
        .collect();
    // The preflight is parent-first. Rebuild the indices, retaining skipped
    // files as known children so cleanup keeps their source directories.
    let mut indices = Vec::with_capacity(plan.entries.len());
    for mut entry in std::mem::take(&mut plan.entries) {
        observer.check()?;
        entry.children.clear();
        entry.parent = entry.parent.map(|p| indices[p]);
        indices.push(plan.entries.len());
        if let DestinationState::File(target) = &entry.destination {
            match decide(source, destination, &entry, target, observer)? {
                Case::SourceNewer => counts.replaced += 1,
                Case::Conflict => {
                    entry.destination_path = numbered(
                        destination,
                        &entry.destination_path,
                        &mut reserved,
                        observer,
                    )?;
                    entry.destination = DestinationState::Missing;
                    counts.kept_both += 1;
                }
                skipped => {
                    match skipped {
                        Case::Equal => counts.skipped_equal += 1,
                        _ => counts.kept_newer += 1,
                    }
                    if let Some(parent) = entry.parent {
                        plan.entries[parent].omitted.push(plan.omitted.len());
                        plan.omitted.push(OmittedEntry {
                            source_path: entry.source_path,
                            listed: entry.source,
                            kind: EntryKind::File,
                            cause: OmitCause::Refused("update".into()),
                        });
                    }
                    continue;
                }
            }
        }
        if let Some(parent) = entry.parent {
            let index = plan.entries.len();
            plan.entries[parent].children.push(index);
        }
        plan.entries.push(entry);
    }
    outcome.update = Some(counts);
    if !plan.entries.is_empty() {
        let receipt = publish_plan(source, destination, plan, observer, Permissions::Copy, true)?;
        observer.check()?;
        observer.set_phase(TreePhase::RemovingSource);
        outcome.kept = remove_copied_source_verified(source, destination, &receipt, observer)?;
    }
    observer.set_phase(TreePhase::Done);
    Ok(outcome)
}
