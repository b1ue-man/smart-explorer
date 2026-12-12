use super::tree_guard::{validate_destination_state, DestinationState};
use super::tree_observer::{Counter, TreeObserver};
use super::tree_ops::Permissions;
use super::tree_plan::TransferPlan;
use super::tree_spool::SourceSpool;
use crate::vfs::Backend;
use std::io::Write;

pub(super) fn apply_transfer(
    source: &dyn Backend,
    destination: &dyn Backend,
    mut plan: TransferPlan,
    spool: &SourceSpool,
    observer: &TreeObserver,
    permissions: Permissions,
) -> Result<TransferPlan, String> {
    // These are the final complete read-only checks. No destination path or
    // adjacent staging object has been created before both succeed.
    plan.validate_source_tree(source)?;
    plan.validate_destinations(destination)?;
    create_external_ancestors(source, destination, &mut plan)?;
    create_planned_directories(source, destination, &mut plan)?;

    for index in 0..plan.entries.len() {
        if plan.entries[index].source.is_dir {
            continue;
        }
        observer.check()?;
        if plan.entries[index].resume_existing {
            let entry = &plan.entries[index];
            plan.validate_source_entry(source, index)?;
            plan.validate_destination_ancestry(destination, index)?;
            validate_destination_state(
                destination,
                &entry.destination_path,
                &entry.destination,
                false,
            )?;
            let id = match &entry.destination {
                DestinationState::File(meta) => meta.id.as_deref(),
                _ => None,
            };
            if !spool.matches(index, destination, &entry.destination_path, id, observer)? {
                return Err(format!(
                    "Zielinhalt weicht beim Wiederaufnehmen ab: {}",
                    entry.destination_path
                ));
            }
            validate_destination_state(
                destination,
                &entry.destination_path,
                &entry.destination,
                false,
            )?;
        } else {
            publish_file(
                source,
                destination,
                &plan,
                spool,
                index,
                observer,
                permissions,
            )?;
        }
        let path = plan.entries[index].destination_path.clone();
        let confirmed = destination
            .stat(&path)
            .map_err(|error| format!("Veröffentlichtes Ziel bestätigen: {error}"))?;
        if confirmed.is_dir
            || confirmed.is_symlink
            || confirmed.special
            || confirmed.size != plan.entries[index].source.size
        {
            return Err(format!(
                "Veröffentlichtes Ziel ist nicht die erwartete Datei: {path}"
            ));
        }
        plan.entries[index].destination = DestinationState::File(confirmed);
        observer.file_done(Counter::Written);
    }
    Ok(plan)
}

/// The read-only final checks of a plan and every planned folder created
/// (missing destination ancestors first): what `apply_transfer` does before
/// its first file, for a run whose files go another way (`tree_engine`).
pub(super) fn prepare_directories(
    source: &dyn Backend,
    destination: &dyn Backend,
    plan: &mut TransferPlan,
) -> Result<(), String> {
    plan.validate_source_tree(source)?;
    plan.validate_destinations(destination)?;
    create_external_ancestors(source, destination, plan)?;
    create_planned_directories(source, destination, plan)
}

fn create_external_ancestors(
    source: &dyn Backend,
    destination: &dyn Backend,
    plan: &mut TransferPlan,
) -> Result<(), String> {
    for index in 0..plan.destination_ancestors.len() {
        let path = plan.destination_ancestors[index].path.clone();
        let state = plan.destination_ancestors[index].state.clone();
        validate_destination_state(destination, &path, &state, true)?;
        if !matches!(state, DestinationState::Missing) {
            continue;
        }
        plan.validate_source_entry(source, 0)?;
        plan.validate_destination_ancestry(destination, 0)?;
        destination
            .mkdir_all(&path)
            .map_err(|error| format!("cannot create destination directory {path}: {error}"))?;
        let created = require_plain_directory(destination, &path)?;
        plan.destination_ancestors[index].state = DestinationState::Directory(created);
        super::tree_destination::validate_ancestor_collision(plan, destination, index)?;
    }
    Ok(())
}

fn create_planned_directories(
    source: &dyn Backend,
    destination: &dyn Backend,
    plan: &mut TransferPlan,
) -> Result<(), String> {
    for index in 0..plan.entries.len() {
        if !plan.entries[index].source.is_dir {
            continue;
        }
        let path = plan.entries[index].destination_path.clone();
        let state = plan.entries[index].destination.clone();
        plan.validate_source_entry(source, index)?;
        plan.validate_destination_ancestry(destination, index)?;
        validate_destination_state(destination, &path, &state, true)?;
        if !matches!(state, DestinationState::Missing) {
            continue;
        }
        destination
            .mkdir_all(&path)
            .map_err(|error| format!("cannot create destination directory {path}: {error}"))?;
        let created = require_plain_directory(destination, &path)?;
        plan.entries[index].destination = DestinationState::Directory(created);
        plan.validate_destination_parent_collision(destination, index)?;
    }
    Ok(())
}

fn publish_file(
    source: &dyn Backend,
    destination: &dyn Backend,
    plan: &TransferPlan,
    spool: &SourceSpool,
    index: usize,
    observer: &TreeObserver,
    permissions: Permissions,
) -> Result<(), String> {
    let entry = &plan.entries[index];
    plan.validate_source_entry(source, index)?;
    plan.validate_destination_ancestry(destination, index)?;
    plan.validate_destination_parent_collision(destination, index)?;
    validate_destination_state(
        destination,
        &entry.destination_path,
        &entry.destination,
        false,
    )?;
    let staged = crate::vfs::unique_staging_path(destination, &entry.destination_path, "cli-tree")
        .map_err(|error| error.to_string())?;
    let result = (|| {
        let mut writer = destination
            .open_write(&staged)
            .map_err(|error| format!("cannot stage destination file {staged}: {error}"))?;
        let copied = spool.copy_file_into(index, &mut writer, observer)?;
        writer
            .flush()
            .map_err(|error| format!("cannot flush staged destination {staged}: {error}"))?;
        drop(writer);
        let mut finish = stage_finish(source, destination, entry);
        let preserve = matches!(permissions, Permissions::KeepDestination)
            && matches!(entry.destination, DestinationState::File(_));
        if preserve {
            finish.mode = crate::vfs::unix_mode(destination, &entry.destination_path)
                .map_err(|error| error.to_string())?
                .map(|mode| mode & 0o777);
        }
        let expected = finish.mode;
        crate::vfs::finish_stage(destination, &staged, finish)
            .map_err(|error| format!("cannot finish staged destination {staged}: {error}"))?;
        // finish_stage may skip unsupported metadata. Never silently hand
        // back changed permissions to the agent or publish them on merge.
        if preserve
            && expected.is_some()
            && crate::vfs::unix_mode(destination, &staged).map_err(|e| e.to_string())? != expected
        {
            return Err(format!(
                "cannot preserve permissions for {}",
                entry.destination_path
            ));
        }
        let staged_metadata = destination
            .stat(&staged)
            .map_err(|error| format!("cannot verify staged destination {staged}: {error}"))?;
        if staged_metadata.is_dir || staged_metadata.is_symlink || staged_metadata.size != copied {
            return Err(format!(
                "staged destination could not be verified: {staged}"
            ));
        }

        // Creating the stage and copying from the private spool can take time.
        // Repeat both source and destination guards immediately before the one
        // visible namespace mutation.
        plan.validate_source_entry(source, index)?;
        plan.validate_destination_ancestry(destination, index)?;
        plan.validate_destination_parent_collision(destination, index)?;
        validate_destination_state(
            destination,
            &entry.destination_path,
            &entry.destination,
            false,
        )?;
        let promotion = match entry.destination {
            DestinationState::Missing => {
                crate::vfs::promote_staged_create(destination, &staged, &entry.destination_path)
            }
            DestinationState::File(_) => {
                crate::vfs::promote_staged_replace(destination, &staged, &entry.destination_path)
            }
            DestinationState::Directory(_) => {
                return Err(format!(
                    "file destination changed into a directory: {}",
                    entry.destination_path
                ))
            }
        };
        promotion.map_err(|error| error.to_string())
    })();
    if result.is_err() {
        let _ = destination.remove_file(&staged);
    }
    result
}

/// The source's modification time and permission bits for the closed stage
/// of `entry` (no more open than a destination file it replaces), as the
/// engine and `CopyFile2` keep them (U14): this path is still taken by
/// resumed runs and by copies the engine does not run. A target that cannot
/// store them skips them (`finish_stage`). Windows file attributes have no
/// backend operation yet and are not carried over.
fn stage_finish(
    source: &dyn Backend,
    destination: &dyn Backend,
    entry: &super::tree_plan::PlanEntry,
) -> crate::vfs::StageFinish {
    let mode = crate::vfs::unix_mode(source, &entry.source_path)
        .ok()
        .flatten()
        .map(|mode| match &entry.destination {
            DestinationState::File(_) => {
                crate::vfs::unix_mode(destination, &entry.destination_path)
                    .ok()
                    .flatten()
                    .map_or(mode, |existing| mode & existing)
            }
            _ => mode,
        });
    crate::vfs::StageFinish {
        mtime_ms: (entry.source.mtime_ms != 0).then_some(entry.source.mtime_ms),
        mode,
        durability: crate::vfs::StageDurability::NotRequired,
    }
}

fn require_plain_directory(
    backend: &dyn Backend,
    path: &str,
) -> Result<crate::vfs::VfsMeta, String> {
    let metadata = backend
        .stat(path)
        .map_err(|error| format!("cannot verify destination directory {path}: {error}"))?;
    if metadata.is_symlink || !metadata.is_dir {
        return Err(format!(
            "destination directory is not plain after creation: {path}"
        ));
    }
    Ok(metadata)
}

#[cfg(test)]
#[path = "tree_apply_tests.rs"]
mod tests;
