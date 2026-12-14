//! The journal calls of the MCP `replace` tool: `history` (the runs, newest
//! first, each with the `bytes` it takes, and `total_bytes` of the whole
//! journal, and each run's `names_changed`), `undo` (turns the run's
//! renames back, `renames_undone`, and restores its files that are unchanged
//! since)
//! and `discard` (deletes a run with its encrypted backups and names the
//! bytes freed). Each works on the user's journal; the tests pass their own.
use super::super::jobs::{JobEnd, JobStatus};
use super::super::mask_layer_guard::{guard, Reach};
use super::super::project_guard::ProjectGuard;
use super::super::targets::{Resolved, Targets};
use crate::masks::MaskSet;
use crate::project::Change;
use crate::vfs::ReplaceJournal;
use serde_json::{json, Value};

/// `journal`, or the user's journal.
fn with<T>(
    journal: Option<&ReplaceJournal>,
    act: impl FnOnce(&ReplaceJournal) -> std::io::Result<T>,
) -> std::io::Result<T> {
    match journal {
        Some(journal) => act(journal),
        None => ReplaceJournal::open_default().and_then(|journal| act(&journal)),
    }
}

fn failed(error: String, result: Value) -> JobEnd {
    JobEnd {
        status: JobStatus::Failed,
        result,
        error: Some(error),
    }
}

/// The runs of the journal, newest first, with their sizes and the total.
pub(super) fn history(journal: Option<&ReplaceJournal>) -> JobEnd {
    let listed = with(journal, |journal| {
        Ok((journal.history()?, journal.total_bytes()))
    });
    match listed {
        Ok((runs, total)) => JobEnd {
            status: JobStatus::Completed,
            result: json!({
                "runs": runs
                    .iter()
                    .map(|run| json!({
                        "undo_id": run.id,
                        "created_ms": run.created_ms,
                        "target": run.location,
                        "root": run.root,
                        "pattern": run.pattern,
                        "replacement": run.replacement,
                        "mode": run.mode.key(),
                        "files_changed": run.files_changed,
                        "replacements": run.replacements,
                        "names_changed": run.names_changed,
                        "state": run.state.key(),
                        "bytes": run.bytes,
                    }))
                    .collect::<Vec<_>>(),
                "total_bytes": total,
            }),
            error: None,
        },
        Err(error) => failed(
            format!("cannot read the replace journal: {error}"),
            json!({}),
        ),
    }
}

/// Deletes run `id` with its backups.
pub(super) fn discard(id: &str, journal: Option<&ReplaceJournal>) -> JobEnd {
    match with(journal, |journal| journal.discard(id)) {
        Ok(bytes) => JobEnd {
            status: JobStatus::Completed,
            result: json!({ "undo_id": id, "discarded": true, "bytes_freed": bytes }),
            error: None,
        },
        Err(error) => failed(error.to_string(), json!({ "undo_id": id })),
    }
}

/// Restores the files of run `id` outside every project (the tests of the
/// journal).
#[cfg(test)]
pub(super) fn undo(
    id: &str,
    targets: &Targets,
    masks: &MaskSet,
    journal: Option<&ReplaceJournal>,
) -> JobEnd {
    let none = match tempfile::tempdir() {
        Ok(none) => none,
        Err(error) => return failed(error.to_string(), json!({ "undo_id": id })),
    };
    let store = crate::project::ProjectStore::at(none.path().join("projects"));
    let project = ProjectGuard::in_store(store, None);
    undo_guarded(id, targets, masks, &project, journal)
}

/// Restores the files of run `id`; its place is opened as this session
/// opens targets, and refused like a replacement there, also by the
/// Project Sync write rules (`project`). The result carries their hints.
pub(in crate::cli::mcp) fn undo_guarded(
    id: &str,
    targets: &Targets,
    masks: &MaskSet,
    project: &ProjectGuard,
    journal: Option<&ReplaceJournal>,
) -> JobEnd {
    let resolve = |location: &str| -> crate::vfs::VfsResult<crate::vfs::BackendHandle> {
        let target: Resolved = targets.resolve(location).map_err(std::io::Error::other)?;
        guard(masks, &target, Reach::Tree).map_err(std::io::Error::other)?;
        let fresh = project.fresh();
        let binding = fresh
            .bind_local(&target, Change::Tree)
            .map_err(std::io::Error::other)?;
        let guarded = fresh
            .guard_target(
                &target,
                binding.into_iter().collect(),
                target.view_binding.clone(),
            )
            .map_err(std::io::Error::other)?;
        Ok(guarded.backend)
    };
    match with(journal, |journal| journal.undo(id, &resolve)) {
        Ok(summary) => JobEnd {
            status: JobStatus::Completed,
            result: project.finish_value(json!({
                "undo_id": id,
                "restored": summary.restored,
                "renames_undone": summary
                    .renames_undone
                    .iter()
                    .map(|(after, before)| json!({ "rel_before": before, "rel_after": after }))
                    .collect::<Vec<_>>(),
                "skipped_items": summary
                    .skipped
                    .iter()
                    .map(|(rel, reason)| json!({ "rel": rel, "reason": reason }))
                    .collect::<Vec<_>>(),
            })),
            error: None,
        },
        Err(error) => failed(error.to_string(), json!({ "undo_id": id })),
    }
}
