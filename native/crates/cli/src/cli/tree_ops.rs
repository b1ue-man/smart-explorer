use super::entry_kind::EntryKind;
use super::tree_apply::apply_transfer;
use super::tree_guard::DestinationState;
use super::tree_observer::{TreeObserver, TreePhase};
use super::tree_plan::TransferPlan;
use super::tree_remove::remove_transferred_source;
use super::tree_spool::SourceSpool;
use crate::vfs::{Backend, DeleteTarget};

pub(super) struct TransferReceipt {
    plan: TransferPlan,
    spool: SourceSpool,
    resume: bool,
}

/// An entry inside a copied tree that was not transferred: a link or
/// special file, or (with `reason`) an entry the destination cannot store or
/// the source listing cannot name.
#[derive(Debug)]
pub(super) struct Omission {
    pub(super) path: String,
    pub(super) kind: EntryKind,
    /// Why it was left out (German), where it is no link or special file.
    pub(super) reason: Option<String>,
}

impl Omission {
    /// The omission of a planned entry, with its reason.
    pub(super) fn planned(omitted: &super::tree_plan::OmittedEntry) -> Self {
        Self {
            path: omitted.source_path.clone(),
            kind: omitted.kind,
            reason: omitted.reason(),
        }
    }
}

/// Result of `se cp`/`se mv` and the MCP `copy`/`move` jobs.
#[derive(Debug)]
pub(super) struct TreeOutcome {
    /// Path of the copied or moved root at the destination.
    pub(super) destination: String,
    pub(super) omitted: Vec<Omission>,
    /// Move only: source directories kept because they still hold omitted
    /// entries, root first.
    pub(super) kept: Vec<String>,
    /// `--conflict update` only: what the rule decided.
    pub(super) update: Option<super::file_rule::RuleCounts>,
}

impl TreeOutcome {
    pub(super) fn complete(destination: String) -> Self {
        Self {
            destination,
            omitted: Vec::new(),
            kept: Vec::new(),
            update: None,
        }
    }

    /// One stderr line per omission and kept directory, as `se cp`/`se mv`
    /// print them.
    pub(super) fn notices(&self) -> Vec<String> {
        let mut lines: Vec<String> = self
            .omitted
            .iter()
            .map(|omission| match (&omission.reason, omission.kind) {
                (Some(reason), _) => format!("nicht übertragen: {}: {reason}", omission.path),
                (None, EntryKind::Special) => format!(
                    "skipped special file (FIFO, socket or device): {}",
                    omission.path
                ),
                (None, _) => format!(
                    "skipped link (links inside a tree are not followed or recreated): {}",
                    omission.path
                ),
            })
            .collect();
        lines.extend(
            self.kept.iter().map(|path| {
                format!("kept source directory, it still holds skipped entries: {path}")
            }),
        );
        if let Some(line) = self.update.and_then(super::file_rule::RuleCounts::line) {
            lines.push(format!("update: {line}"));
        }
        lines
    }
}

#[cfg(test)]
pub(super) fn copy_entry(
    source: &dyn Backend,
    source_path: &str,
    destination: &dyn Backend,
    destination_path: &str,
    recursive: bool,
    force: bool,
) -> Result<TransferReceipt, String> {
    copy_entry_with(
        source,
        source_path,
        destination,
        destination_path,
        &TreeRequest {
            recursive,
            force,
            resume: false,
            expected_root: None,
            destination_check: None,
            observer: &TreeObserver::default(),
        },
    )
}

/// Options of one tree copy. `destination_check` sees the planned state of
/// the destination root before anything is read or written (a caller's
/// precondition such as "unchanged since I read it"); the pipeline itself
/// re-validates that state before publishing.
pub(super) struct TreeRequest<'a> {
    pub(super) recursive: bool,
    pub(super) force: bool,
    pub(super) resume: bool,
    pub(super) expected_root: Option<&'a crate::vfs::VfsMeta>,
    pub(super) destination_check: Option<&'a dyn Fn(&DestinationState) -> Result<(), String>>,
    pub(super) observer: &'a TreeObserver,
}

pub(super) fn copy_entry_with(
    source: &dyn Backend,
    source_path: &str,
    destination: &dyn Backend,
    destination_path: &str,
    request: &TreeRequest<'_>,
) -> Result<TransferReceipt, String> {
    copy_with_permissions(
        source,
        source_path,
        destination,
        destination_path,
        request,
        Permissions::Copy,
    )
}

#[derive(Clone, Copy)]
pub(super) enum Permissions {
    Copy,
    KeepDestination,
}

pub(super) fn copy_with_permissions(
    source: &dyn Backend,
    source_path: &str,
    destination: &dyn Backend,
    destination_path: &str,
    request: &TreeRequest<'_>,
    permissions: Permissions,
) -> Result<TransferReceipt, String> {
    let observer = request.observer;
    observer.set_phase(TreePhase::Planning);
    let plan = TransferPlan::build(
        source,
        source_path,
        destination,
        destination_path,
        request.recursive,
        request.force,
        request.resume,
        request.expected_root,
        observer,
    )?;
    if let (Some(check), Some(root)) = (request.destination_check, plan.entries.first()) {
        check(&root.destination)?;
    }
    publish_plan(
        source,
        destination,
        plan,
        observer,
        permissions,
        request.resume,
    )
}

/// A guarded update has already selected the files and target names. Its
/// receipt must recheck the published bytes before any source is removed.
pub(super) fn publish_plan(
    source: &dyn Backend,
    destination: &dyn Backend,
    plan: TransferPlan,
    observer: &TreeObserver,
    permissions: Permissions,
    verify_contents: bool,
) -> Result<TransferReceipt, String> {
    let (files, directories, bytes) =
        plan.entries
            .iter()
            .fold((0u64, 0u64, 0u64), |totals, entry| {
                if entry.source.is_dir {
                    (totals.0, totals.1 + 1, totals.2)
                } else {
                    (totals.0 + 1, totals.1, totals.2 + entry.source.size)
                }
            });
    observer.planned(files, directories, bytes);
    observer.set_phase(TreePhase::Reading);
    let spool = SourceSpool::collect(source, &plan, observer)?;
    observer.set_phase(TreePhase::Writing);
    let plan = apply_transfer(source, destination, plan, &spool, observer, permissions)?;
    Ok(TransferReceipt {
        plan,
        spool,
        resume: verify_contents,
    })
}

impl TransferReceipt {
    /// Entries the copy left out (links, special files, refused entries).
    pub(super) fn omissions(&self) -> Vec<Omission> {
        self.plan.omitted.iter().map(Omission::planned).collect()
    }

    /// Destination path of the transferred root.
    pub(super) fn destination(&self) -> &str {
        self.plan
            .entries
            .first()
            .map(|entry| entry.destination_path.as_str())
            .unwrap_or_default()
    }
}

/// Returns the source directories kept because they hold omitted entries.
pub(super) fn remove_copied_source(
    backend: &dyn Backend,
    receipt: &TransferReceipt,
) -> Result<Vec<String>, String> {
    remove_transferred_source(backend, &receipt.plan)
}

pub(super) fn remove_copied_source_verified(
    source: &dyn Backend,
    destination: &dyn Backend,
    receipt: &TransferReceipt,
    observer: &TreeObserver,
) -> Result<Vec<String>, String> {
    if !receipt.resume {
        return remove_copied_source(source, receipt);
    }
    receipt.plan.validate_destinations(destination)?;
    super::tree_remove::remove_transferred_source_checked(source, &receipt.plan, &|index| {
        let entry = &receipt.plan.entries[index];
        receipt
            .plan
            .validate_destination_ancestry(destination, index)?;
        super::tree_guard::validate_destination_state(
            destination,
            &entry.destination_path,
            &entry.destination,
            entry.source.is_dir,
        )?;
        if !entry.source.is_dir
            && (!receipt.spool.matches(
                index,
                source,
                &entry.source_path,
                entry.source.id.as_deref(),
                observer,
            )? || !receipt.spool.matches(
                index,
                destination,
                &entry.destination_path,
                match &entry.destination {
                    DestinationState::File(meta) => meta.id.as_deref(),
                    _ => None,
                },
                observer,
            )?)
        {
            return Err(
                "Quelle oder bestätigter Zielinhalt wurde vor der Movebereinigung geändert".into(),
            );
        }
        Ok(())
    })
}

pub(super) fn remove_existing(
    backend: &dyn Backend,
    path: &str,
    recursive: bool,
) -> Result<(), String> {
    let metadata = backend.stat(path).map_err(|error| error.to_string())?;
    if metadata.is_dir && !metadata.is_symlink && !recursive {
        return Err(format!("{path} is a directory; pass --recursive"));
    }
    crate::vfs::remove_entry(
        backend,
        &DeleteTarget {
            path: path.to_string(),
            id: metadata.id,
            is_dir: metadata.is_dir,
            is_symlink: metadata.is_symlink,
        },
    )
    .map_err(|error| error.to_string())
}
