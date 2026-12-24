//! One `replace` run of the MCP tool: the replace core on its own thread,
//! its events on the job's thread into the `changes` and `previews` streams
//! (masked with the active lists), the totals into the job result. With an
//! active list the previews of a file come from its whole masked old and new
//! content once the file is reported (`replace_tool_preview.rs`); without
//! one every record is written as it comes, as before. A renamed entry goes
//! into `renames` (and with `dry_run` also into `previews`), both of its
//! paths masked as paths with the active lists. The etag of a changed or
//! renamed file is read on the core's thread when it reports the file,
//! before a later rename can move it.
use super::{event_rel, listed, selection, skipped_value, totals, Choice, ReplaceControl};
use crate::agent_proto::{ReplaceEvent, ReplacePreview, ReplaceRequest};
use crate::cli::mcp::file_tools::etag;
use crate::cli::mcp::grep_tool::mask::HitMasker;
use crate::cli::mcp::jobs::{Job, JobEnd, JobStatus};
use crate::cli::mcp::targets::{Resolved, Targets};
use crate::vfs::{BackendHandle, ReplaceJournal};
use serde_json::{json, Value};
use std::sync::atomic::Ordering;
use std::sync::Arc;

#[path = "replace_tool_preview.rs"]
mod preview;
use preview::PreviewMasker;

/// Events the core may queue ahead of the job's thread.
const BACKLOG: usize = 1_024;

/// The etag of the changed file `rel` (the root itself for a one-file run).
fn changed_etag(backend: &BackendHandle, root: &str, rel: &str) -> Option<String> {
    let joined = crate::cli::ops::join(root, rel);
    backend
        .stat(&joined)
        .or_else(|_| backend.stat(root))
        .ok()
        .filter(|meta| !meta.is_dir)
        .map(|meta| etag(&meta))
}

/// The etag of the file an event reports as changed or renamed (none in a
/// dry run and for a folder). Read on the core's thread, while the file is
/// still where the event names it.
fn event_etag(
    backend: &BackendHandle,
    root: &str,
    event: &ReplaceEvent,
    dry_run: bool,
) -> Option<String> {
    match event {
        _ if dry_run => None,
        ReplaceEvent::File { rel, .. } => changed_etag(backend, root, rel),
        ReplaceEvent::Renamed {
            rel_after,
            folder: false,
            ..
        } => backend
            .stat(&crate::cli::ops::join(root, rel_after))
            .ok()
            .filter(|meta| !meta.is_dir)
            .map(|meta| etag(&meta)),
        ReplaceEvent::Renamed { .. }
        | ReplaceEvent::Skipped { .. }
        | ReplaceEvent::Progress { .. }
        | ReplaceEvent::Preview { .. } => None,
    }
}

/// A record as its JSON line.
fn json_line(value: &Value) -> Vec<u8> {
    let mut line = value.to_string().into_bytes();
    line.push(b'\n');
    line
}

/// The lines one event adds to the streams. With an active list
/// (`masker`, `previews`) a preview is held and the previews of a file are
/// written, masked from the whole file, before its `changes` record.
fn records(
    target: &Resolved,
    masker: Option<&HitMasker>,
    previews: Option<&mut PreviewMasker>,
    (event, tag): (&ReplaceEvent, Option<String>),
    dry_run: bool,
) -> Vec<(&'static str, Vec<u8>)> {
    let mut out = Vec::new();
    if let ReplaceEvent::Renamed {
        rel_before,
        rel_after,
        folder,
        replacements,
    } = event
    {
        let rename = Rename {
            rels: (rel_before, rel_after),
            folder: *folder,
            replacements: *replacements,
        };
        return rename_records(masker, &rename, tag, dry_run);
    }
    if let (Some(masker), Some(previews)) = (masker, previews) {
        match event {
            ReplaceEvent::Preview {
                rel,
                line,
                before,
                after,
                truncated,
            } => {
                previews.hold(
                    rel,
                    ReplacePreview {
                        line: *line,
                        before: before.clone(),
                        after: after.clone(),
                        truncated: *truncated,
                    },
                );
                return out;
            }
            ReplaceEvent::File { rel, .. } => {
                let held = previews.release(masker.set(), target, rel);
                out.extend(held.iter().map(|value| ("previews", json_line(value))));
            }
            ReplaceEvent::Skipped { .. }
            | ReplaceEvent::Progress { .. }
            | ReplaceEvent::Renamed { .. } => {}
        }
    }
    out.extend(record(masker, event, tag));
    out
}

/// One renamed (dry run: to be renamed) entry.
struct Rename<'a> {
    /// The path before and after, relative to the root.
    rels: (&'a str, &'a str),
    folder: bool,
    replacements: u64,
}

/// The lines of one rename: its `renames` record (with the etag of a renamed
/// file) and, in a dry run, its `previews` record; both paths masked as
/// paths with `masker`'s lists.
fn rename_records(
    masker: Option<&HitMasker>,
    rename: &Rename<'_>,
    tag: Option<String>,
    dry_run: bool,
) -> Vec<(&'static str, Vec<u8>)> {
    let path = |rel: &str| match masker {
        Some(masker) => masker.set().mask_path(rel),
        None => rel.to_string(),
    };
    let (before, after) = (path(rename.rels.0), path(rename.rels.1));
    let mut value = json!({
        "rel_before": before,
        "rel_after": after,
        "folder": rename.folder,
        "replacements": rename.replacements,
    });
    if let (Some(tag), Value::Object(fields)) = (tag, &mut value) {
        fields.insert("etag".into(), json!(tag));
    }
    let mut out = vec![("renames", json_line(&value))];
    if dry_run {
        let preview = json!({
            "rel": before,
            "rename": true,
            "folder": rename.folder,
            "before": before,
            "after": after,
        });
        out.push(("previews", json_line(&preview)));
    }
    out
}

/// The JSON line of one event for its stream, its path masked with
/// `masker` and a changed file with its etag `tag`; a preview only without
/// an active list (else `records` holds it).
fn record(
    masker: Option<&HitMasker>,
    event: &ReplaceEvent,
    tag: Option<String>,
) -> Option<(&'static str, Vec<u8>)> {
    let path = |rel: &str| match masker {
        Some(masker) => masker.set().mask_path(rel),
        None => rel.to_string(),
    };
    let (stream, value) = match event {
        ReplaceEvent::File {
            rel,
            replacements,
            size_before,
            size_after,
        } => {
            let mut value = json!({
                "rel": path(rel),
                "replacements": replacements,
                "size_before": size_before,
                "size_after": size_after,
            });
            if let (Some(tag), Value::Object(fields)) = (tag, &mut value) {
                fields.insert("etag".into(), json!(tag));
            }
            ("changes", value)
        }
        ReplaceEvent::Preview {
            rel,
            line,
            before,
            after,
            truncated,
        } => {
            if masker.is_some() {
                return None;
            }
            let mut value = json!({
                "rel": path(rel),
                "line": line,
                "before": before,
                "after": after,
            });
            if let (true, Value::Object(fields)) = (*truncated, &mut value) {
                fields.insert("truncated".into(), json!(true));
            }
            ("previews", value)
        }
        ReplaceEvent::Skipped { .. }
        | ReplaceEvent::Progress { .. }
        | ReplaceEvent::Renamed { .. } => return None,
    };
    Some((stream, json_line(&value)))
}

/// Pre-checks and captures `ConfinedDirectory`-bound parent identities for a
/// non-dry-run `replace` call (`Choice::All` = `Tree`, `Files`/`Hits` =
/// concrete files under `target`; plan R2-C).
pub(super) fn check_and_bind_replace(
    project: &crate::cli::mcp::project_guard::ProjectGuard,
    target: &Resolved,
    choice: &Choice,
) -> Result<Vec<crate::cli::mcp::project_guard::LocalBinding>, String> {
    use crate::project::{AccessReach, Change};
    let mut out = Vec::new();
    match choice {
        Choice::All => {
            if let Some(bound) = project.bind_local(target, Change::Tree)? {
                out.push(bound);
            }
        }
        Choice::Files(files) => {
            if let Some(bound) = project.bind_local(target, Change::Entry)? {
                out.push(bound);
            }
            if target.backend.is_local() && !target.in_agent_view {
                let mut seen = std::collections::BTreeSet::new();
                for rel in files {
                    if !seen.insert(rel.as_str()) {
                        continue;
                    }
                    let p = std::path::Path::new(&target.path).join(rel);
                    out.push(project.bind_local_path(&p, Change::Entry, AccessReach::Entry)?);
                }
            }
        }
        Choice::Hits(hits) => {
            if let Some(bound) = project.bind_local(target, Change::Entry)? {
                out.push(bound);
            }
            if target.backend.is_local() && !target.in_agent_view {
                let mut seen = std::collections::BTreeSet::new();
                for hit in hits {
                    if seen.insert(hit.rel.as_str()) {
                        let p = std::path::Path::new(&target.path).join(&hit.rel);
                        out.push(project.bind_local_path(&p, Change::Entry, AccessReach::Entry)?);
                    }
                }
            }
        }
    }
    Ok(out)
}

/// The run of `request` over `target`; the originals go into `journal`, or
/// the user's journal when it is `None`.
#[cfg(test)]
pub(super) fn replace(
    job: &Arc<Job>,
    (target, masker, journal): (&Resolved, Option<HitMasker>, Option<&ReplaceJournal>),
    request: ReplaceRequest,
    choice: Choice,
    control: &ReplaceControl,
    targets: &Targets,
) -> JobEnd {
    replace_guarded(
        job,
        (target, None, masker, journal),
        request,
        choice,
        control,
        targets,
    )
}

/// Guarded variant taking an optional handle-bound [`GuardedBackend`] for live
/// project-protection enforcement on every file write & rename (Tor 2 T2-03).
pub(super) fn replace_guarded(
    job: &Arc<Job>,
    (target, guarded_backend, mut masker, journal): (
        &Resolved,
        Option<crate::vfs::BackendHandle>,
        Option<HitMasker>,
        Option<&ReplaceJournal>,
    ),
    mut request: ReplaceRequest,
    choice: Choice,
    control: &ReplaceControl,
    targets: &Targets,
) -> JobEnd {
    request.selection = selection(target, choice);
    let mut previews = masker.as_ref().map(|_| PreviewMasker::new(&request));
    let mut result = json!({
        "root": target.path,
        "target": target.spec,
        "pattern": request.query.pattern,
        "mode": request.query.mode.key(),
        "dry_run": request.dry_run,
    });
    let mut skipped = Vec::new();
    let mut write_error = None;
    let (tx, rx) = crossbeam_channel::bounded::<(ReplaceEvent, Option<String>)>(BACKLOG);
    let backend = guarded_backend.unwrap_or_else(|| target.backend.clone());
    let (root, location) = (target.path.clone(), target.spec.clone());
    let cancel = control.cancel.clone();
    let outcome = std::thread::scope(|scope| {
        let request = &request;
        let worker = scope.spawn(move || {
            let emit = |event: ReplaceEvent| {
                let tag = event_etag(&backend, &root, &event, request.dry_run);
                tx.send((event, tag)).is_ok()
            };
            match journal {
                Some(journal) => crate::vfs::content_replace_with(
                    journal, &*backend, &root, request, &location, &emit, &cancel,
                ),
                None => crate::vfs::content_replace(
                    &*backend, &root, request, &location, &emit, &cancel,
                ),
            }
        });
        for (event, tag) in rx.iter() {
            if let ReplaceEvent::Progress {
                files_searched,
                files_changed,
                replacements,
            } = &event
            {
                control.files.store(*files_searched, Ordering::SeqCst);
                control.changed.store(*files_changed, Ordering::SeqCst);
                control.replacements.store(*replacements, Ordering::SeqCst);
                job.changed();
                continue;
            }
            if let ReplaceEvent::Skipped { rel, reason } = &event {
                if listed(&skipped) {
                    skipped.push(skipped_value(rel, reason));
                }
            }
            if write_error.is_none() {
                let lines = records(
                    target,
                    masker.as_ref(),
                    previews.as_mut(),
                    (&event, tag),
                    request.dry_run,
                );
                write_error = append_all(job, lines, control);
            }
            if let (Some(masker), Some(rel)) = (masker.as_mut(), event_rel(&event)) {
                masker.forget(rel);
            }
        }
        // Previews of files the run did not report (it ended early).
        if let (Some(masker), Some(previews)) = (masker.as_ref(), previews.as_mut()) {
            for rel in previews.pending() {
                let held = previews.release(masker.set(), target, &rel);
                if write_error.is_none() {
                    let lines = held.iter().map(|value| ("previews", json_line(value)));
                    write_error = append_all(job, lines.collect(), control);
                }
            }
        }
        worker
            .join()
            .unwrap_or_else(|_| Err(std::io::Error::other("the replacement panicked")))
    });
    if let Value::Object(fields) = &mut result {
        fields.insert("skipped_items".into(), json!(skipped));
    }
    match (outcome, write_error) {
        (_, Some(error)) => JobEnd {
            status: JobStatus::Failed,
            result,
            error: Some(error),
        },
        (Ok(summary), None) => {
            if let Value::Object(fields) = &mut result {
                for (key, value) in totals(&summary) {
                    fields.insert(key.into(), value);
                }
            }
            JobEnd {
                status: if summary.canceled || job.cancel_requested() {
                    JobStatus::Cancelled
                } else {
                    JobStatus::Completed
                },
                result,
                error: None,
            }
        }
        (Err(error), None) => {
            let cancelled = job.cancel_requested();
            let text = targets.io_error(target, error);
            JobEnd {
                status: if cancelled {
                    JobStatus::Cancelled
                } else {
                    JobStatus::Failed
                },
                result,
                error: Some(text),
            }
        }
    }
}

/// Appends `lines`; the first failing write stops the run.
fn append_all(
    job: &Arc<Job>,
    lines: Vec<(&'static str, Vec<u8>)>,
    control: &ReplaceControl,
) -> Option<String> {
    for (stream, line) in lines {
        if let Err(error) = job.append(stream, &line) {
            control.cancel.store(true, Ordering::SeqCst);
            return Some(error);
        }
    }
    None
}
