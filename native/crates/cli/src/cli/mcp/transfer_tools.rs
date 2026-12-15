//! `copy` and `move` as jobs over the `se cp`/`se mv` pipeline: the same
//! destination rules and guards, plus cancellation and progress. Project
//! Sync checks the destination, and for a move also the source, before
//! the job starts (`project_guard.rs`).
use super::args::Args;
use super::jobs::{spawn_worker, Job, JobControl, JobEnd, JobKind, JobStatus};
use super::mask_layer_guard::{check, Reach};
use super::project_guard::{LocalBinding, ProjectGuard};
use super::session::Session;
use crate::cli::tree_observer::TreeObserver;
use crate::project::{AccessReach, Change};
use serde_json::{json, Value};
use std::path::Path;
use std::sync::Arc;

struct TransferControl(Arc<TreeObserver>);

impl JobControl for TransferControl {
    fn cancel(&self) {
        self.0.cancel();
    }

    fn progress(&self) -> Value {
        progress_value(&self.0)
    }
}

pub(super) fn start(
    session: &Session,
    kind: JobKind,
    args: &Args<'_>,
    project: &ProjectGuard,
) -> Result<Arc<Job>, String> {
    // The source is always named (`.` = the working root); an empty one
    // silently meant the whole root and failed with an unrelated error. The
    // destination may be empty (= the working root).
    let source_spec = args.opt_string("source")?.unwrap_or_default();
    if source_spec.trim().is_empty() {
        return Err(format!(
            "`source` is {}: name the file or folder to {} (relative to the working root, \
             absolute, @remote:path or a peer path; `.` is the working root itself); \
             `destination` is where it goes",
            if args.value("source").is_some() {
                "empty"
            } else {
                "missing"
            },
            kind.label()
        ));
    }
    let destination_spec = args.opt_string("destination")?.unwrap_or_default();
    let recursive = args.flag("recursive")?;
    let overwrite = args.flag("overwrite")?;
    let folders = match args
        .opt_string("folder_conflict")?
        .as_deref()
        .unwrap_or("merge")
    {
        "merge" => crate::transfer::FolderConflict::Merge,
        "keep-both" => crate::transfer::FolderConflict::KeepBoth,
        "fail" => crate::transfer::FolderConflict::Fail,
        _ => return Err("folder_conflict must be merge, keep-both or fail".into()),
    };
    let update = match args.opt_string("file_conflict")?.as_deref() {
        None => false,
        Some("update") => true,
        Some(_) => return Err("file_conflict must be update".into()),
    };
    if update && (overwrite || folders != crate::transfer::FolderConflict::Merge) {
        return Err(
            "file_conflict update cannot be combined with overwrite or another folder_conflict"
                .into(),
        );
    }
    // Resolve both ends before a job exists, so a typo fails immediately.
    // The copy engine's own operations are no presence (E4).
    let job_origin = crate::share::OperationOrigin::Job;
    let source = session.targets.resolve_for(&source_spec, job_origin)?;
    let destination = session.targets.resolve_for(&destination_spec, job_origin)?;
    // Neither end may hold or contain se's own data while lists are active.
    check(session, &source, Reach::Tree)?;
    check(session, &destination, Reach::Tree)?;
    // A copy only reads its source; a move also removes it.
    let moving = kind == JobKind::Move;
    project.check_transfer(&source, &destination, moving)?;
    let src_binding = if moving {
        project.bind_local(&source, Change::Tree)?
    } else {
        None
    };
    let (resolved_dst, dst_bindings) = bind_transfer_destination(project, &source, &destination)?;
    let worker_project = project.fresh();
    let targets = session.targets.clone();
    let job = session.jobs.create(
        kind,
        format!("{} {source_spec} -> {destination_spec}", kind.label()),
        &[],
    )?;
    let observer = Arc::new(TreeObserver::default());
    job.set_control(Arc::new(TransferControl(observer.clone())));
    spawn_worker(job.clone(), move |_| {
        let prepare =
            || -> Result<(crate::cli::target::Target, crate::cli::target::Target), String> {
                worker_project.check_transfer(&source, &destination, moving)?;
                for bound in &dst_bindings {
                    bound.reverify(&worker_project)?;
                }
                if let Some(bound) = src_binding.as_ref() {
                    bound.reverify(&worker_project)?;
                }
                let raw_dst = resolved_dst.as_ref().unwrap_or(&destination);
                let mut combined_bindings = dst_bindings.clone();
                if let Some(src_b) = src_binding.clone() {
                    combined_bindings.push(src_b);
                }
                let guarded_dst = worker_project.guard_target(
                    raw_dst,
                    if moving {
                        combined_bindings.clone()
                    } else {
                        dst_bindings.clone()
                    },
                    destination.view_binding.clone(),
                )?;
                let guarded_src = if moving {
                    worker_project.guard_target(
                        &source,
                        combined_bindings,
                        source.view_binding.clone(),
                    )?
                } else {
                    source.with_backend(source.backend.clone())
                };
                Ok((guarded_src, guarded_dst))
            };
        let outcome = match prepare() {
            Err(error) => Err(error),
            Ok((guarded_src, guarded_dst)) => {
                let source_guard = || -> Result<(), String> {
                    if let Some(bound) = src_binding.as_ref() {
                        bound.reverify(&worker_project)?;
                    }
                    Ok(())
                };
                match kind {
                    _ if update => crate::cli::update_copy::run(
                        &guarded_src,
                        &guarded_dst,
                        recursive,
                        if moving {
                            crate::types::CopyMode::Move
                        } else {
                            crate::types::CopyMode::Copy
                        },
                        &observer,
                        Some(folders),
                    ),
                    JobKind::Move => crate::cli::ops::move_observed_with_folders_guarded(
                        &guarded_src,
                        &guarded_dst,
                        recursive,
                        overwrite,
                        &observer,
                        folders,
                        Some(&source_guard),
                    ),
                    _ => crate::cli::ops::copy_observed_with_folders(
                        &guarded_src,
                        &guarded_dst,
                        recursive,
                        overwrite,
                        &observer,
                        folders,
                    ),
                }
            }
        };
        let progress = progress_value(&observer);
        match outcome {
            Ok(outcome) => JobEnd {
                status: JobStatus::Completed,
                result: json!({
                    "destination": outcome.destination,
                    "omitted": outcome
                        .omitted
                        .iter()
                        .map(|omission| json!({
                            "path": omission.path,
                            "type": omission.kind.label(),
                            // Why a file was not copied (a name or size the
                            // destination cannot store, U7); null for links.
                            "reason": omission.reason,
                        }))
                        .collect::<Vec<_>>(),
                    "kept_directories": outcome.kept,
                    "update": outcome.update.map(|counts| json!({
                        "replaced": counts.replaced,
                        "skipped_equal": counts.skipped_equal,
                        "kept_newer": counts.kept_newer,
                        "kept_both": counts.kept_both,
                    })),
                    "progress": progress,
                }),
                error: None,
            },
            Err(error) => {
                let cancelled = observer.is_cancelled();
                if !cancelled {
                    // A broken kept connection is opened again by the next call.
                    targets.after_failure(&source);
                    targets.after_failure(&destination);
                }
                JobEnd {
                    status: if cancelled {
                        JobStatus::Cancelled
                    } else {
                        JobStatus::Failed
                    },
                    result: json!({ "progress": progress }),
                    error: Some(error),
                }
            }
        }
    })?;
    Ok(job)
}

fn bind_transfer_destination(
    project: &ProjectGuard,
    source: &super::targets::Resolved,
    destination: &super::targets::Resolved,
) -> Result<(Option<crate::cli::target::Target>, Vec<LocalBinding>), String> {
    if !destination.backend.is_local() || destination.in_agent_view {
        return Ok((None, Vec::new()));
    }
    let resolved_dst = crate::cli::link_paths::resolve_destination(destination)?;
    let mut bindings = Vec::new();
    let bind_for = |raw: &str| -> Result<LocalBinding, String> {
        let dst_path = Path::new(raw);
        let final_path = if dst_path.is_dir() {
            match Path::new(&source.path).file_name() {
                Some(name) => dst_path.join(name),
                None => dst_path.to_path_buf(),
            }
        } else {
            dst_path.to_path_buf()
        };
        project.bind_local_path(&final_path, Change::Entry, AccessReach::Entry)
    };
    bindings.push(bind_for(&destination.path)?);
    if let Some(res) = resolved_dst.as_ref() {
        bindings.push(bind_for(&res.path)?);
    }
    Ok((resolved_dst, bindings))
}

fn progress_value(observer: &TreeObserver) -> Value {
    let progress = observer.progress();
    json!({
        "phase": progress.phase.label(),
        "files_total": progress.files_total,
        "directories_total": progress.directories_total,
        "bytes_total": progress.bytes_total,
        "files_read": progress.files_read,
        "bytes_read": progress.bytes_read,
        "files_written": progress.files_written,
        "bytes_written": progress.bytes_written,
        // Engine copies only; `none`/0/`null` on the older path. The text
        // names drives and rates, never a file or folder.
        "rate_bps": progress.rate_bps,
        "limiter": progress.limiter,
        "limiter_text": progress.limiter_text,
        "segments": progress.segments,
        // A hint about the connection, such as the number of SSH
        // connections or why no further one opens; `null` without one.
        "note": progress.note,
        "optical_readers_scope": "process",
        "optical_readers": progress.optical_readers,
    })
}

#[cfg(test)]
mod tests {
    use super::progress_value;
    use crate::cli::tree_observer::{TreeObserver, TreePhase};

    #[test]
    fn speed_task_mcp_copy_progress_has_rate_and_limiter() {
        let observer = TreeObserver::default();
        // Before any verdict: the fields exist with neutral values.
        let idle = progress_value(&observer);
        assert_eq!(idle["rate_bps"], 0);
        assert_eq!(idle["limiter"], "none");
        assert!(idle["limiter_text"].is_null());
        assert_eq!(idle["segments"], 0);
        assert!(idle["note"].is_null());

        observer.begin_engine();
        observer.set_phase(TreePhase::Writing);
        observer.set_engine_totals(3, 0, 3_000);
        observer.set_engine_done(2, 2_000);
        observer.set_engine_stats(1_000_000, "target", Some("Ziellaufwerk sda".to_string()), 2);
        let value = progress_value(&observer);
        assert_eq!(value["rate_bps"], 1_000_000);
        assert_eq!(value["limiter"], "target");
        assert_eq!(value["limiter_text"], "Ziellaufwerk sda");
        assert_eq!(value["segments"], 2);
        observer.set_engine_note(Some("2 Verbindungen zu files.example".to_string()));
        assert_eq!(
            progress_value(&observer)["note"],
            "2 Verbindungen zu files.example"
        );
        // The fields of the older progress stay as they were.
        assert_eq!(value["phase"], "writing");
        assert_eq!(value["files_total"], 3);
        assert_eq!(value["directories_total"], 0);
        assert_eq!(value["bytes_total"], 3_000);
        assert_eq!(value["files_read"], 2);
        assert_eq!(value["bytes_read"], 2_000);
        assert_eq!(value["files_written"], 2);
        assert_eq!(value["bytes_written"], 2_000);
    }
}
