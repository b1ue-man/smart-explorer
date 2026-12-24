//! `fs.open`, `fs.fetch`, `fs.materialize`, `fs.edits`, `fs.uploadEdit`,
//! `fs.discardEdit` (api.md §4.3). Remote files open from a downloaded copy
//! under `<cache>/open/<editId>/`; the register survives restarts, and a
//! changed copy is announced with an `edits` event.
use super::args::{bool_or, nonempty_list, opt_str, str_arg};
use super::drive::{run_job, transfer_job};
use super::edits_store::{self as store, EditRecord, MAX_EDITS};
use super::entry::mime_of;
use super::error::ApiError;
use super::fs_list::{reject_trash, require_writable};
use super::location::Loc;
use super::runtime::{lock, Runtime, TaskCtx};
use crate::transfer::Endpoint;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[path = "edits_upload.rs"]
mod edits_upload;
use edits_upload::{run_overwrite, run_upload_copy};

/// Copy folders without a register entry are removed once this old.
const ORPHAN_MIN_AGE: Duration = Duration::from_secs(10 * 60);

pub(crate) fn handle(rt: &Runtime, method: &str, args: &Value) -> Option<Result<Value, ApiError>> {
    Some(match method {
        "fs.open" => open(rt, args),
        "fs.fetch" => fetch(rt, args),
        "fs.materialize" => materialize(rt, args),
        "fs.edits" => edits(rt),
        "fs.uploadEdit" => upload_edit(rt, args),
        "fs.discardEdit" => discard_edit(rt, args),
        _ => return None,
    })
}

/// K44 of the vault plan: vault files never get a cleartext copy below
/// `<cache>/open/`; other apps open them through the document provider.
fn reject_vault(loc: &Loc) -> Result<(), ApiError> {
    if loc.kind == super::location::LocKind::Vault {
        return Err(ApiError::new(
            crate::vault::USE_PROVIDER_CODE,
            crate::vault::USE_PROVIDER_TEXT,
        ));
    }
    Ok(())
}

fn open(rt: &Runtime, args: &Value) -> Result<Value, ApiError> {
    let loc = Loc::parse(str_arg(args, "location")?)?;
    reject_vault(&loc)?;
    if !loc.is_local() {
        return Err(ApiError::unsupported(
            "Remote-Dateien werden vor dem Öffnen geladen (fs.fetch)",
        ));
    }
    let meta = rt.with_read(&loc, |backend, path| backend.stat(path))?;
    if meta.is_dir {
        return Err(ApiError::invalid(
            "Ordner werden nicht mit einer App geöffnet",
        ));
    }
    Ok(json!({ "localPath": loc.path, "mime": mime_of(loc.name()) }))
}

fn fetch(rt: &Runtime, args: &Value) -> Result<Value, ApiError> {
    let loc = Loc::parse(str_arg(args, "location")?)?;
    reject_vault(&loc)?;
    reject_trash(&loc)?;
    if loc.is_local() {
        return Err(ApiError::invalid("Lokale Dateien direkt öffnen (fs.open)"));
    }
    make_room(rt)?;
    let title = format!("Laden: {}", loc.name());
    let runtime = rt.clone();
    let id = rt.spawn_task("open", title, move |ctx| run_fetch(&runtime, ctx, &loc));
    Ok(json!({ "taskId": id }))
}

/// Keeps the register below `MAX_EDITS`: the oldest unchanged copies are
/// forgotten and removed; changed copies are never touched.
fn make_room(rt: &Runtime) -> Result<(), ApiError> {
    let (evicted, full) = store::update(rt, |records| {
        records.retain(|record| record.modified().is_some());
        let mut evicted = Vec::new();
        while records.len() >= MAX_EDITS {
            let unchanged = records
                .iter()
                .position(|record| record.modified() == Some(false));
            match unchanged {
                Some(index) => evicted.push(records.remove(index).edit_id),
                None => break,
            }
        }
        (evicted, records.len() >= MAX_EDITS)
    })?;
    let root = store::open_root(rt);
    let mut announced = lock(&rt.inner.announced_edits);
    for edit_id in evicted {
        announced.remove(&edit_id);
        let dir = root.join(&edit_id);
        if let Err(error) = crate::transfer::remove_owned_tree(&root, &dir) {
            rt.record_error("Alte Kopien aufräumen", &error.to_string());
        }
    }
    drop(announced);
    if full {
        return Err(ApiError::new(
            "busy",
            "Zu viele geänderte Remote-Dateien – bitte erst hochladen oder verwerfen",
        ));
    }
    Ok(())
}

/// Downloads one remote file into a fresh folder below `root`.
fn download_one(
    rt: &Runtime,
    ctx: &TaskCtx,
    loc: &Loc,
    root: &Path,
) -> Result<(PathBuf, PathBuf, i64), ApiError> {
    let (backend, path, meta) = rt.stat_fresh(loc)?;
    let meta = meta?;
    if meta.is_dir {
        return Err(ApiError::invalid(format!(
            "„{}“ ist ein Ordner",
            loc.name()
        )));
    }
    let dir = root.join(store::new_id());
    std::fs::create_dir_all(&dir)
        .map_err(|error| ApiError::from(error).context("Zwischenspeicher anlegen"))?;
    let result = (|| -> Result<PathBuf, ApiError> {
        let job = transfer_job(
            Endpoint::Remote(backend),
            vec![path],
            Endpoint::Local,
            dir.to_string_lossy().into_owned(),
            loc.location(),
            "Zwischenspeicher".to_string(),
        );
        run_job(ctx, job)?.into_result(ctx)?;
        single_file(&dir)
    })();
    match result {
        Ok(file) => Ok((dir, file, meta.mtime_ms)),
        Err(error) => {
            let _ = crate::transfer::remove_owned_tree(root, &dir);
            Err(error)
        }
    }
}

fn single_file(dir: &Path) -> Result<PathBuf, ApiError> {
    std::fs::read_dir(dir)?
        .flatten()
        .map(|entry| entry.path())
        .find(|path| path.is_file())
        .ok_or_else(|| ApiError::internal("Die geladene Datei fehlt"))
}

fn run_fetch(rt: &Runtime, ctx: &TaskCtx, loc: &Loc) -> Result<Value, ApiError> {
    let root = store::open_root(rt);
    let (dir, file, remote_mtime) = download_one(rt, ctx, loc, &root)?;
    let edit_id = dir
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let name = file
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| loc.name().to_string());
    let mut record = EditRecord {
        edit_id: edit_id.clone(),
        name: name.clone(),
        location: loc.location(),
        local_path: file.to_string_lossy().into_owned(),
        remote_mtime_ms: remote_mtime,
        ..EditRecord::default()
    };
    record.rebase_local();
    if let Err(error) = store::update(rt, |records| records.push(record)) {
        // An unreadable or unwritable register never hands out an unregistered copy.
        let _ = crate::transfer::remove_owned_tree(&root, &dir);
        return Err(error);
    }
    Ok(json!({
        "localPath": file.to_string_lossy(),
        "mime": mime_of(&name),
        "editId": edit_id,
    }))
}

fn materialize(rt: &Runtime, args: &Value) -> Result<Value, ApiError> {
    let mut locations = Vec::new();
    for location in nonempty_list(args, "locations")? {
        let loc = Loc::parse(&location)?;
        reject_vault(&loc)?;
        reject_trash(&loc)?;
        locations.push(loc);
    }
    let title = format!("Zum Teilen vorbereiten: {} Element(e)", locations.len());
    let runtime = rt.clone();
    let id = rt.spawn_task("materialize", title, move |ctx| {
        let root = runtime.config().cache_subdir("share");
        let mut paths = Vec::new();
        for (index, loc) in locations.iter().enumerate() {
            if ctx.cancelled() {
                return Err(ApiError::canceled());
            }
            if loc.is_local() {
                paths.push(loc.path.clone());
            } else {
                let (_, file, _) = download_one(&runtime, ctx, loc, &root)?;
                paths.push(file.to_string_lossy().into_owned());
            }
            ctx.progress(0, 0, index as u64 + 1, locations.len() as u64);
        }
        Ok(json!({ "paths": paths }))
    });
    Ok(json!({ "taskId": id }))
}

/// Inspects `records` against disk and updates in-memory announcement state so
/// a failed `edits.json` write cannot trigger an endless `"edits"` event loop.
fn evaluate_records(
    rt: &Runtime,
    records: &mut Vec<EditRecord>,
) -> (Vec<Value>, Vec<String>, bool) {
    let mut announced = lock(&rt.inner.announced_edits);
    let mut live_ids = HashSet::new();
    let mut announce = false;
    let mut listing = Vec::new();
    let mut known = Vec::new();
    records.retain_mut(|record| {
        let Some(state) = store::file_state(Path::new(&record.local_path)) else {
            announced.remove(&record.edit_id);
            return false;
        };
        live_ids.insert(record.edit_id.clone());
        known.push(record.edit_id.clone());
        let modified = state.0 != record.local_mtime_ms || state.1 != record.local_size;
        if !modified {
            announced.remove(&record.edit_id);
        } else {
            let already_mem = announced.get(&record.edit_id) == Some(&state);
            if !record.notified && !already_mem {
                record.notified = true;
                announced.insert(record.edit_id.clone(), state);
                announce = true;
            } else if record.notified && !already_mem {
                announced.insert(record.edit_id.clone(), state);
            }
        }
        listing.push(json!({
            "editId": record.edit_id,
            "name": record.name,
            "location": record.location,
            "localPath": record.local_path,
            "modified": modified,
        }));
        true
    });
    announced.retain(|id, _| live_ids.contains(id));
    (listing, known, announce)
}

/// The register with a `modified` flag; copies that vanished are dropped and
/// newly changed ones announced at most once per `(edit_id, mtime, size)`.
fn edits(rt: &Runtime) -> Result<Value, ApiError> {
    let (listing, announce) = {
        let _serialized = lock(&rt.inner.edits_lock);
        let mut records = store::load(rt)?;
        let before = records.clone();
        let (listing, _, announce) = evaluate_records(rt, &mut records);
        if records != before {
            // `save` logs any write error; `announced_edits` keeps the
            // deduplicated announcement state in memory even on ENOSPC.
            let _ = store::save(rt, &records);
        }
        (listing, announce)
    };
    if announce {
        rt.emit(json!({ "type": "edits" }));
    }
    Ok(Value::Array(listing))
}

/// At start: forget copies that vanished, remove orphaned copy folders and
/// announce changed copies once.
pub(crate) fn check_on_start(rt: &Runtime) {
    let (known, changed) = {
        let _serialized = lock(&rt.inner.edits_lock);
        let mut records = match store::load(rt) {
            Ok(records) => records,
            Err(error) => {
                rt.record_error("Alte Kopien aufräumen", &error.message);
                return;
            }
        };
        let before = records.clone();
        let (_, known, announce) = evaluate_records(rt, &mut records);
        let any_modified = records.iter().any(|record| record.modified() == Some(true));
        if records != before {
            let _ = store::save(rt, &records);
        }
        let changed = announce || any_modified;
        (known, changed)
    };
    let root = store::open_root(rt);
    if let Ok(entries) = std::fs::read_dir(&root) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let settled = entry
                .metadata()
                .and_then(|metadata| metadata.modified())
                .ok()
                .and_then(|modified| modified.elapsed().ok())
                .is_some_and(|age| age > ORPHAN_MIN_AGE);
            if known.contains(&name) || !settled {
                continue;
            }
            if let Err(error) = crate::transfer::remove_owned_tree(&root, &entry.path()) {
                rt.record_error("Alte Kopien aufräumen", &error.to_string());
            }
        }
    }
    if changed {
        rt.emit(json!({ "type": "edits" }));
    }
}

fn find(rt: &Runtime, edit_id: &str) -> Result<EditRecord, ApiError> {
    store::load(rt)?
        .into_iter()
        .find(|record| record.edit_id == edit_id)
        .ok_or_else(|| ApiError::not_found("Diese geöffnete Datei ist nicht mehr registriert"))
}

fn upload_edit(rt: &Runtime, args: &Value) -> Result<Value, ApiError> {
    let record = find(rt, str_arg(args, "editId")?)?;
    let overwrite = match opt_str(args, "mode").unwrap_or("overwrite") {
        "overwrite" => true,
        "copy" => false,
        other => return Err(ApiError::invalid(format!("Unbekannter Modus: {other}"))),
    };
    let force = bool_or(args, "force", false);
    let loc = Loc::parse(&record.location)?;
    require_writable(&loc)?;
    let title = format!("Hochladen: {}", record.name);
    let runtime = rt.clone();
    let id = rt.spawn_task("upload", title, move |ctx| {
        if overwrite {
            run_overwrite(&runtime, ctx, &loc, record, force)
        } else {
            run_upload_copy(&runtime, ctx, &loc, record)
        }
    });
    Ok(json!({ "taskId": id }))
}

fn discard_edit(rt: &Runtime, args: &Value) -> Result<Value, ApiError> {
    let edit_id = str_arg(args, "editId")?.to_string();
    let removed = store::update(rt, |records| {
        let before = records.len();
        records.retain(|record| record.edit_id != edit_id);
        before != records.len()
    })?;
    lock(&rt.inner.announced_edits).remove(&edit_id);
    let root = store::open_root(rt);
    let dir = root.join(&edit_id);
    if removed && dir.exists() {
        crate::transfer::remove_owned_tree(&root, &dir)
            .map_err(|error| ApiError::from(error).context("Kopie löschen"))?;
    }
    Ok(json!({}))
}

#[cfg(test)]
#[path = "edits_vault_tests.rs"]
mod vault_tests;
