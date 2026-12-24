//! `fs.mkdir`, `fs.newFile`, `fs.rename`, `fs.conflicts` (api.md §4.3).
//! Nothing here replaces an existing entry: an occupied name is `exists`.
use super::args::{nonempty_list, str_arg};
use super::error::ApiError;
use super::fs_list::{meta_entry, require_writable, stat_entry};
use super::location::{join, parent_path, validate_name, Loc};
use super::runtime::Runtime;
use crate::vfs::Backend;
use serde_json::{json, Value};
use std::io::{self, Write};

fn exists_error(name: &str) -> ApiError {
    ApiError::new("exists", format!("„{name}“ existiert bereits"))
}

fn target(args: &Value) -> Result<(Loc, String, String), ApiError> {
    let parent = Loc::parse(str_arg(args, "parent")?)?;
    require_writable(&parent)?;
    let name = validate_name(str_arg(args, "name")?)?.to_string();
    let path = join(&parent.path, &name);
    Ok((parent, name, path))
}

pub(crate) fn mkdir(rt: &Runtime, args: &Value) -> Result<Value, ApiError> {
    let (parent, name, path) = target(args)?;
    let (backend, _) = rt.resolve_live(&parent)?;
    if parent.is_local() {
        std::fs::create_dir(&path).map_err(|error| match error.kind() {
            io::ErrorKind::AlreadyExists => exists_error(&name),
            _ => ApiError::from(error).context("Ordner anlegen"),
        })?;
    } else {
        if backend.try_exists(&path)? {
            return Err(exists_error(&name));
        }
        backend
            .mkdir_all(&path)
            .map_err(|error| ApiError::from(error).context("Ordner anlegen"))?;
    }
    created_entry(&*backend, &parent, &path)
}

pub(crate) fn new_file(rt: &Runtime, args: &Value) -> Result<Value, ApiError> {
    let (parent, name, path) = target(args)?;
    let (backend, _) = rt.resolve_live(&parent)?;
    if parent.is_local() {
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|error| match error.kind() {
                io::ErrorKind::AlreadyExists => exists_error(&name),
                _ => ApiError::from(error).context("Datei anlegen"),
            })?;
    } else {
        if backend.try_exists(&path)? {
            return Err(exists_error(&name));
        }
        create_remote_empty(&*backend, &path).map_err(|error| match error.kind() {
            io::ErrorKind::AlreadyExists => exists_error(&name),
            _ => ApiError::from(error).context("Datei anlegen"),
        })?;
    }
    created_entry(&*backend, &parent, &path)
}

/// An empty remote file, published create-only from a private stage.
fn create_remote_empty(backend: &dyn Backend, path: &str) -> io::Result<()> {
    let staged = crate::vfs::unique_staging_path(backend, path, "new-file")?;
    let result = (|| {
        let mut writer = backend.open_write(&staged)?;
        writer.flush()?;
        drop(writer);
        crate::vfs::promote_staged_create(backend, &staged, path)
    })();
    if result.is_err() {
        let _ = backend.remove_file(&staged);
    }
    result
}

fn created_entry(backend: &dyn Backend, parent: &Loc, path: &str) -> Result<Value, ApiError> {
    let loc = Loc::parse(&parent.at(path))?;
    let meta = backend.stat(path)?;
    Ok(meta_entry(&loc, meta))
}

pub(crate) fn rename(rt: &Runtime, args: &Value) -> Result<Value, ApiError> {
    let loc = Loc::parse(str_arg(args, "location")?)?;
    require_writable(&loc)?;
    if loc.is_root() {
        return Err(ApiError::invalid("Die Wurzel kann nicht umbenannt werden"));
    }
    let name = validate_name(str_arg(args, "newName")?)?;
    if name == loc.name() {
        return stat_entry(rt, &loc);
    }
    let parent = parent_path(&loc.path).unwrap_or("/");
    let destination = join(parent, name);
    let (backend, _) = rt.resolve_live(&loc)?;
    backend
        .rename_no_replace(&loc.path, &destination)
        .map_err(|error| match error.kind() {
            io::ErrorKind::AlreadyExists => exists_error(name),
            _ => ApiError::from(error).context("Umbenennen"),
        })?;
    let renamed = Loc::parse(&loc.at(&destination))?;
    let meta = backend.stat(&destination)?;
    Ok(meta_entry(&renamed, meta))
}

/// Names of `sources` that already exist in `targetDir`.
pub(crate) fn conflicts(rt: &Runtime, args: &Value) -> Result<Value, ApiError> {
    let sources = nonempty_list(args, "sources")?;
    let target = Loc::parse(str_arg(args, "targetDir")?)?;
    require_writable(&target)?;
    let mut all_local = target.is_local();
    let mut names = Vec::new();
    for source in &sources {
        let source = Loc::parse(source)?;
        all_local &= source.is_local();
        let name = source.name().to_string();
        if name.is_empty() || names.contains(&name) {
            continue;
        }
        let path = join(&target.path, &name);
        if rt.with_read(&target, |backend, _| backend.try_exists(&path))? {
            names.push(name);
        }
    }
    let job = super::transfer::preview_job(rt, args)?;
    let stop = std::sync::atomic::AtomicBool::new(false);
    let folders = crate::transfer::folder_conflicts(&job, &stop)?;
    let rule = job.applies_update_rule();
    Ok(
        json!({ "names": names, "choosable": all_local, "folders": folder_rows(args, &folders, rule)? }),
    )
}

/// `rule`: the previewed job applies the file rule "neuere ersetzen ältere"
/// to merged folders (`TransferJob::applies_update_rule`); only then do the
/// four counts of newer, equal, target newer and conflict say what it will do.
fn folder_rows(
    args: &Value,
    folders: &[crate::transfer::FolderConflictPreview],
    rule: bool,
) -> Result<Vec<Value>, ApiError> {
    let sources = nonempty_list(args, "sources")?;
    folders.iter().map(|folder| {
        let source = sources.iter().find_map(|value| {
            let loc = Loc::parse(value).ok()?;
            (loc.path == folder.source).then_some(value.clone())
        }).ok_or_else(|| ApiError::invalid("Vorschauquelle gehört nicht zur Auswahl"))?;
        Ok(json!({ "source": source, "relative": folder.relative, "keepBoth": folder.keep_both, "keepBothSupported": folder.keep_both_supported, "existing": folder.existing,
            "rule": rule, "newFiles": folder.new_files, "collidingFiles": folder.colliding_files,
            "newerFiles": folder.newer_files, "equalFiles": folder.equal_files,
            "targetNewerFiles": folder.target_newer_files, "conflictFiles": folder.conflict_files,
            "samples": folder.samples, "omitted": folder.omitted, "omittedPaths": folder.omitted_paths, "note": folder.note, "complete": folder.complete, "counted": folder.counted }))
    }).collect()
}

pub(crate) fn preview_touches_vault(args: &Value) -> bool {
    let is_vault = |raw: &str| Loc::parse(raw).is_ok_and(|loc| loc.is_vault());
    if args
        .get("targetDir")
        .and_then(Value::as_str)
        .is_some_and(is_vault)
        || args
            .get("baseDir")
            .and_then(Value::as_str)
            .is_some_and(is_vault)
    {
        return true;
    }
    args.get("sources")
        .and_then(Value::as_array)
        .is_some_and(|items| items.iter().filter_map(Value::as_str).any(is_vault))
}

/// A cancellable background count; the first conflict check remains fast.
pub(crate) fn folder_preview(rt: &Runtime, args: &Value) -> Result<Value, ApiError> {
    let private = preview_touches_vault(args);
    let job = super::transfer::preview_job(rt, args)?;
    let rule = job.applies_update_rule();
    let args = args.clone();
    let id = rt.spawn_task(
        "folder-preview",
        "Ordnerkonflikte zählen".to_string(),
        move |ctx| {
            if private {
                ctx.keep_names_private();
            }
            let scan = crate::transfer::FolderPreviewScan::start(job)?;
            loop {
                if ctx.cancelled() {
                    scan.cancel();
                    return Err(ApiError::canceled());
                }
                let state = scan.snapshot();
                if let Some(error) = state.error {
                    return Err(ApiError::internal(error));
                }
                if state.ready && state.folders.iter().all(|folder| folder.counted) {
                    return Ok(json!({ "folders": folder_rows(&args, &state.folders, rule)? }));
                }
                let total = |count: fn(&crate::transfer::FolderConflictPreview) -> u64| -> u64 {
                    state.folders.iter().map(count).sum()
                };
                ctx.message(&if rule {
                    format!(
                        "Bisher {} neu, {} neuer, {} gleich, {} Ziel neuer, {} Konflikt",
                        total(|folder| folder.new_files),
                        total(|folder| folder.newer_files),
                        total(|folder| folder.equal_files),
                        total(|folder| folder.target_newer_files),
                        total(|folder| folder.conflict_files),
                    )
                } else {
                    format!(
                        "Bisher {} neu, {} gleichnamig",
                        total(|folder| folder.new_files),
                        total(|folder| folder.colliding_files),
                    )
                });
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        },
    );
    Ok(json!({ "taskId": id }))
}
