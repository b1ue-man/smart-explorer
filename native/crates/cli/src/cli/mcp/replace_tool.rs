//! `replace` as a job: Notepad++'s Replace in Files below `target` (default:
//! the working root) over the replace core of `se replace`
//! (`vfs::content_replace`, plan docs/plaene/2026-11-28-ersetzen-masken-shell,
//! contract 2): the search runs where the files are, each changed file is
//! published whole and only when unchanged since it was read, its original
//! is kept encrypted in the user's replace journal (`undo`). The fields of
//! `grep` choose the matches, `files` or `hits` narrow them to files or hit
//! lines of an earlier `grep`; `dry_run` only previews. Changed files stream
//! into `changes` (with their new etag), previews into `previews`; the job
//! result carries the totals, the skipped files with their reason and the
//! `undo_id`. `file_names` and `folder_names` also replace in the names the
//! filters admit, after the contents (plan
//! docs/plaene/2026-11-29-namen-sperre-mcp, D2), `content: false` leaves the
//! contents alone; renamed entries stream into `renames`, with `dry_run`
//! also into `previews`, the result counts them in `names_changed`.
//! `history` lists the journal's runs with the bytes each takes
//! and the journal's total, `undo` restores one, `discard` deletes one
//! (`replace_tool_journal.rs`). A file whose backup does not fit on the
//! journal's volume beside the reserve is skipped as `journal_full`.
//!
//! With an active mask list all three streams are masked here (`PreMasked`):
//! paths (also both paths of a rename), and the preview lines from the
//! masked file (`grep_mask.rs`). The
//! `ranges` of `hits` then refer to masked lines and are not used: every
//! match of the named line is replaced (`ranges_ignored`).
//!
//! Project Sync: a replacement (not a preview) below `target` and an
//! `undo` at its run's place follow the write rules for a folder
//! (`project_guard.rs`).
use super::args::Args;
use super::grep_tool::mask::HitMasker;
use super::jobs::{spawn_worker, Job, JobControl, JobEnd, JobKind, JobStatus};
use super::mask_layer_guard::{guard, Reach};
use super::project_guard::ProjectGuard;
use super::session::Session;
use super::targets::Resolved;
use crate::agent_proto::{
    ContentQuery, HitRef, ReplaceEvent, ReplaceProgram, ReplaceRequest, ReplaceSelection,
    ReplaceTargets,
};
use crate::vfs::ReplaceSummary;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

#[path = "replace_tool_journal.rs"]
pub(super) mod journal;
#[path = "replace_tool_run.rs"]
mod run;

/// Skipped files and folders the result names one by one.
const SKIPPED_LISTED: usize = 50;

pub(super) const DESCRIPTION: &str = "Replaces text in files below the folder `target` (default: the working root), as Notepad++'s Replace in Files: the search criteria of `grep` (not context_lines, output, format or max_results; limit writes with files or hits) plus `replacement` (normal: the text; extended: with Notepad++ escapes; regex: `$0`/`$&`, `${n}`, `$+{name}`, `\\n`, `\\U…\\E`, `\\L`, `\\u`, `\\l`, `?1yes:no`). `files` (relative paths) or `hits` (`[{rel, line, ranges?}]` from `grep` with `format: json`) replace only there. `dry_run: true` changes nothing and streams `previews`. Each changed file is published whole only if unchanged since it was read (else skipped as `changed`); binary, read-only and too large files are skipped with their reason; encoding, BOM and line ends stay. Originals are kept encrypted (`journal_full` if the backup does not fit): `undo: <undo_id>` restores a run's files unchanged since, `history: true` lists runs with `bytes` and `total_bytes`, `discard: <undo_id>` deletes a run. Stream `changes` (`rel`, `replacements`, `size_before`, `size_after`, `etag`); result `files_searched`, `files_changed`, `replacements`, `skipped`, `skipped_items`, `undo_id`, `names_changed`. Names: `file_names`/`folder_names: true` also replace in the names of the admitted files and folders (never `target` itself), after the contents were written and read back, deepest first, never over an existing name, each folder listed again to check; skips name their reason (`name_invalid`, `name_exists`, `name_collision`, `rename_unsupported`, `rename_failed`, `verify_failed`). `content: false` replaces only names; names need neither `files` nor `hits`. Stream `renames` (`rel_before`, `rel_after`, `folder`, `replacements`, `etag`), in a dry run also `previews`; `undo` reports `renames_undone`. Use it instead of `sed -i` or editor-wide replace.";

pub(super) fn properties() -> Value {
    let flag = |text: &str| json!({"type": "boolean", "description": text});
    json!({
        "target": {"type": "string", "description": "Folder (or file) to replace in; relative to the working root; default: the working root."},
        "pattern": {"type": "string", "description": "What to find; never empty."},
        "replacement": {"type": "string", "description": "What replaces each match (may be empty)."},
        "mode": {"type": "string", "enum": ["normal", "extended", "regex"], "description": "normal (default), extended or regex."},
        "match_case": flag("Match case (default false)."),
        "whole_word": flag("Whole words only (normal and extended)."),
        "dot_matches_newline": flag("With regex: `.` also matches line ends."),
        "filters": {"type": "string", "description": "Notepad++ filters, space-separated; empty = every file."},
        "folders": {"type": "string", "description": "Regex on the relative folder path: replace only there."},
        "exclude_folders": {"type": "string", "description": "Regex: leave out matching folders with everything below."},
        "subfolders": flag("Also below the folder (default true)."),
        "hidden": flag("Also enter hidden folders (default false)."),
        "gitignore": flag("Leave out what .gitignore, .ignore, .git/info/exclude and Git's global excludes file (core.excludesFile) exclude (default false)."),
        "files": {"type": "array", "items": {"type": "string"}, "description": "Only these files (paths relative to `target`)."},
        "hits": {"type": "array", "items": {"type": "object", "properties": {
            "rel": {"type": "string"},
            "line": {"type": "integer", "minimum": 1},
            "ranges": {"type": "array", "items": {"type": "array", "items": {"type": "integer"}}},
            "size": {"type": "integer"},
            "mtime_ms": {"type": "integer"}
        }, "required": ["rel", "line"]}, "description": "Only these hit lines (from `grep` with `format: json`); `size`/`mtime_ms` default to the file as it is now."},
        "content": flag("Replace in the contents of the files (default true); `false` with `file_names` or `folder_names` replaces only in names."),
        "file_names": flag("Also replace in the names of the files the filters admit, after the contents (default false; not with `files` or `hits`)."),
        "folder_names": flag("Also replace in the names of the folders below `target` the search enters, after the contents; `target` keeps its name (default false; not with `files` or `hits`)."),
        "dry_run": flag("Only preview: change nothing, stream `previews` (and the renames that would happen into `renames`)."),
        "undo": {"type": "string", "description": "The `undo_id` of a run: restore its files (those unchanged since)."},
        "history": flag("List the runs of the replace journal (newest first) with the bytes each takes and the total."),
        "discard": {"type": "string", "description": "The `undo_id` of a run: delete it with its encrypted backups (no undo afterwards)."},
        "wait_seconds": {"type": "integer", "minimum": 0, "description": "Seconds to wait for the end of the job before answering (default: a short wait)."},
        "max_bytes": {"type": "integer", "minimum": 1024, "description": "Largest page of output in the answer."}
    })
}

/// One hit line of `hits` before its file state is known.
#[derive(Debug)]
pub(super) struct HitArg {
    rel: String,
    line: u64,
    ranges: Vec<(u32, u32)>,
    state: Option<(u64, i64)>,
}

/// Which matches a call replaces.
#[derive(Debug)]
pub(super) enum Choice {
    All,
    Files(Vec<String>),
    Hits(Vec<HitArg>),
}

/// What a call does.
#[derive(Debug)]
pub(super) enum Call {
    History,
    Undo(String),
    Discard(String),
    Replace {
        query: ContentQuery,
        replacement: String,
        choice: Choice,
        dry_run: bool,
        targets: ReplaceTargets,
    },
}

/// The `content`, `file_names` and `folder_names` of a call; names only
/// without `files` and `hits`, and at least one of the three.
fn targets(args: &Args<'_>, choice: &Choice) -> Result<ReplaceTargets, String> {
    let content = match args.value("content") {
        None => true,
        Some(_) => args.flag("content")?,
    };
    let targets = ReplaceTargets {
        content,
        file_names: args.flag("file_names")?,
        folder_names: args.flag("folder_names")?,
    };
    if targets.names() && !matches!(choice, Choice::All) {
        return Err(
            "`file_names` and `folder_names` replace in every admitted name: not with `files` or `hits`"
                .to_string(),
        );
    }
    if !targets.content && !targets.names() {
        return Err(
            "nothing to replace: `content: false` needs `file_names` or `folder_names`".to_string(),
        );
    }
    Ok(targets)
}

fn hits(value: &Value, masked: bool) -> Result<(Vec<HitArg>, bool), String> {
    let items = value
        .as_array()
        .filter(|items| !items.is_empty())
        .ok_or_else(|| "`hits` must be a non-empty list".to_string())?;
    let mut ignored = false;
    let mut out = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let field = |name: &str| item.get(name);
        let rel = field("rel")
            .and_then(Value::as_str)
            .filter(|rel| !rel.is_empty())
            .ok_or_else(|| format!("hit {}: `rel` must be a non-empty string", index + 1))?;
        let line = field("line")
            .and_then(Value::as_u64)
            .filter(|line| *line >= 1)
            .ok_or_else(|| {
                format!(
                    "hit {}: `line` must be a line number (1 or more)",
                    index + 1
                )
            })?;
        let mut ranges = Vec::new();
        if let Some(list) = field("ranges").and_then(Value::as_array) {
            for range in list {
                let pair = range.as_array().filter(|pair| pair.len() == 2);
                let bound = |at: usize| {
                    pair.and_then(|pair| pair[at].as_u64())
                        .and_then(|bound| u32::try_from(bound).ok())
                };
                match (bound(0), bound(1)) {
                    (Some(start), Some(end)) if start <= end => ranges.push((start, end)),
                    _ => {
                        return Err(format!(
                            "hit {}: `ranges` are [start, end] pairs",
                            index + 1
                        ))
                    }
                }
            }
        }
        // Ranges from a masked grep point into masked lines.
        if masked && !ranges.is_empty() {
            ranges.clear();
            ignored = true;
        }
        let state = match (
            field("size").and_then(Value::as_u64),
            field("mtime_ms").and_then(Value::as_i64),
        ) {
            (Some(size), Some(mtime)) => Some((size, mtime)),
            _ => None,
        };
        out.push(HitArg {
            rel: rel.to_string(),
            line,
            ranges,
            state,
        });
    }
    Ok((out, ignored))
}

/// The call's action; invalid arguments fail before a job starts.
pub(super) fn call(args: &Args<'_>, masked: bool) -> Result<(Call, bool), String> {
    if args.flag("history")? {
        return Ok((Call::History, false));
    }
    if let Some(id) = args.opt_string("undo")? {
        return Ok((Call::Undo(id), false));
    }
    if let Some(id) = args.opt_string("discard")? {
        return Ok((Call::Discard(id), false));
    }
    for field in ["context_lines", "output", "format", "max_results"] {
        if args.value(field).is_some() {
            return Err(format!(
                "replace does not support {field}; select files or hits instead"
            ));
        }
    }
    let query = super::grep_tool::query(args)?;
    let replacement = args
        .opt_string("replacement")?
        .ok_or_else(|| "missing required argument `replacement`".to_string())?;
    // An invalid pattern, filter, folder regex or replacement fails here.
    crate::agent_proto::prepare_content_search(&query)
        .map_err(|error| format!("invalid search: {error}"))?;
    ReplaceProgram::new(&query, &replacement)
        .map_err(|error| format!("invalid replacement: {error}"))?;
    let mut ignored = false;
    let choice = match (args.opt_strings("files")?, args.value("hits")) {
        (Some(_), Some(_)) => return Err("pass either `files` or `hits`, not both".to_string()),
        (Some(files), None) if files.is_empty() => {
            return Err("`files` must be a non-empty list".to_string())
        }
        (Some(files), None) => Choice::Files(files),
        (None, Some(value)) => {
            let (list, dropped) = hits(value, masked)?;
            ignored = dropped;
            Choice::Hits(list)
        }
        (None, None) => Choice::All,
    };
    let targets = targets(args, &choice)?;
    Ok((
        Call::Replace {
            query,
            replacement,
            choice,
            dry_run: args.flag("dry_run")?,
            targets,
        },
        ignored,
    ))
}

pub(super) struct ReplaceControl {
    pub(super) cancel: Arc<AtomicBool>,
    pub(super) files: Arc<AtomicU64>,
    pub(super) changed: Arc<AtomicU64>,
    pub(super) replacements: Arc<AtomicU64>,
}

impl JobControl for ReplaceControl {
    fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }

    fn progress(&self) -> Value {
        json!({
            "files_searched": self.files.load(Ordering::SeqCst),
            "files_changed": self.changed.load(Ordering::SeqCst),
            "replacements": self.replacements.load(Ordering::SeqCst),
        })
    }
}

pub(super) fn start(
    session: &Session,
    args: &Args<'_>,
    project: &ProjectGuard,
) -> Result<Arc<Job>, String> {
    let masks = session.masks.set()?;
    let (call, ranges_ignored) = call(args, !masks.is_empty())?;
    let targets = session.targets.clone();
    let mut bindings = Vec::new();
    let target = match &call {
        Call::Replace {
            dry_run, choice, ..
        } => {
            let target = session
                .targets
                .resolve(&super::file_tools::target_spec(args)?)?;
            guard(&masks, &target, Reach::Tree)?;
            if !*dry_run {
                bindings = run::check_and_bind_replace(project, &target, choice)?;
            }
            Some(target)
        }
        Call::History | Call::Undo(_) | Call::Discard(_) => None,
    };
    let summary = match (&call, &target) {
        (Call::History, _) => "replace history".to_string(),
        (Call::Undo(id), _) => format!("replace undo {id}"),
        (Call::Discard(id), _) => format!("replace discard {id}"),
        (Call::Replace { query, .. }, Some(target)) => {
            format!(
                "replace {} in {}",
                super::mask_layer::quoted(&masks, &query.pattern),
                target.spec
            )
        }
        (Call::Replace { .. }, None) => "replace".to_string(),
    };
    let job = session.jobs.create(
        JobKind::Replace,
        summary,
        &["changes", "previews", "renames"],
    )?;
    let control = Arc::new(ReplaceControl {
        cancel: Arc::new(AtomicBool::new(false)),
        files: Arc::default(),
        changed: Arc::default(),
        replacements: Arc::default(),
    });
    job.set_control(control.clone());
    // `undo` and `replace` re-verify protection & parent identities in the worker.
    let undo_project = project.fresh();
    let worker_project = project.fresh();
    spawn_worker(job.clone(), move |job| match (call, target) {
        (Call::History, _) => journal::history(None),
        (Call::Undo(id), _) => journal::undo_guarded(&id, &targets, &masks, &undo_project, None),
        (Call::Discard(id), _) => journal::discard(&id, None),
        (Call::Replace { .. }, None) => JobEnd {
            status: JobStatus::Failed,
            result: json!({}),
            error: Some("replace without a target".to_string()),
        },
        (
            Call::Replace {
                query,
                replacement,
                choice,
                dry_run,
                targets: replace_targets,
            },
            Some(target),
        ) => {
            let guarded_backend = if !dry_run {
                for bound in &bindings {
                    if let Err(error) = bound.reverify(&worker_project) {
                        return JobEnd {
                            status: JobStatus::Failed,
                            result: json!({ "root": target.path, "target": target.spec }),
                            error: Some(error),
                        };
                    }
                }
                match worker_project.guard_target(&target, bindings, target.view_binding.clone()) {
                    Ok(guarded) => Some(guarded.backend),
                    Err(error) => {
                        return JobEnd {
                            status: JobStatus::Failed,
                            result: json!({ "root": target.path, "target": target.spec }),
                            error: Some(error),
                        };
                    }
                }
            } else {
                None
            };
            let request = ReplaceRequest {
                query,
                replacement,
                selection: ReplaceSelection::All,
                dry_run,
                targets: replace_targets,
            };
            let masker = HitMasker::new(masks, target.backend.clone(), &target.path);
            let mut end = run::replace_guarded(
                job,
                (&target, guarded_backend, masker, None),
                request,
                choice,
                &control,
                &targets,
            );
            if ranges_ignored {
                if let Value::Object(fields) = &mut end.result {
                    fields.insert("ranges_ignored".into(), json!(true));
                }
            }
            end
        }
    })?;
    Ok(job)
}

/// `choice` as the core's selection: hit lines get the size and time of
/// their file as `stat` reads it now when the call did not name them.
pub(super) fn selection(target: &Resolved, choice: Choice) -> ReplaceSelection {
    match choice {
        Choice::All => ReplaceSelection::All,
        Choice::Files(files) => ReplaceSelection::Files(files),
        Choice::Hits(list) => {
            let mut states: HashMap<String, (u64, i64)> = HashMap::new();
            let hits = list
                .into_iter()
                .map(|hit| {
                    let (size, mtime_ms) = hit.state.unwrap_or_else(|| {
                        *states.entry(hit.rel.clone()).or_insert_with(|| {
                            target
                                .backend
                                .stat(&crate::cli::ops::join(&target.path, &hit.rel))
                                .map_or((0, 0), |meta| (meta.size, meta.mtime_ms))
                        })
                    });
                    HitRef {
                        rel: hit.rel,
                        line: hit.line,
                        ranges: hit.ranges,
                        size,
                        mtime_ms,
                    }
                })
                .collect();
            ReplaceSelection::Hits(hits)
        }
    }
}

/// The totals of a finished run as the job result's fields.
pub(super) fn totals(summary: &ReplaceSummary) -> Vec<(&'static str, Value)> {
    vec![
        ("files_searched", json!(summary.files_searched)),
        ("files_changed", json!(summary.files_changed)),
        ("replacements", json!(summary.replacements)),
        ("skipped", json!(summary.skipped)),
        ("names_changed", json!(summary.names_changed)),
        ("undo_id", json!(summary.undo_id)),
        ("canceled", json!(summary.canceled)),
    ]
}

/// A skipped file or folder as the result lists it.
pub(super) fn skipped_value(rel: &str, reason: &crate::agent_proto::ReplaceSkip) -> Value {
    json!({ "rel": rel, "reason": reason.key(), "detail": reason.message() })
}

pub(super) fn listed(skipped: &[Value]) -> bool {
    skipped.len() < SKIPPED_LISTED
}

/// The event's file, for the masker to forget it.
pub(super) fn event_rel(event: &ReplaceEvent) -> Option<&str> {
    match event {
        ReplaceEvent::File { rel, .. } | ReplaceEvent::Skipped { rel, .. } => Some(rel),
        ReplaceEvent::Progress { .. }
        | ReplaceEvent::Preview { .. }
        | ReplaceEvent::Renamed { .. } => None,
    }
}

#[cfg(test)]
#[path = "replace_tool_tests.rs"]
mod tests;
