//! Staged upload and copy-upload tasks for `fs.uploadEdit` (`R2-4-018` #5).
use std::io::{Read, Write};
use std::path::Path;

use serde_json::{json, Value};

use crate::mobile::drive::{run_job, transfer_job};
use crate::mobile::edits_store::{self as store, EditRecord};
use crate::mobile::error::ApiError;
use crate::mobile::location::{parent_path, Loc};
use crate::mobile::runtime::{lock, Runtime, TaskCtx};
use crate::transfer::Endpoint;

const UPLOAD_CHUNK_BYTES: usize = 64 * 1024;

pub(super) fn run_overwrite(
    rt: &Runtime,
    ctx: &TaskCtx,
    loc: &Loc,
    record: EditRecord,
    force: bool,
) -> Result<Value, ApiError> {
    let (backend, path, current) = rt.stat_fresh(loc)?;
    let existing_mtime = match current {
        Ok(meta) => {
            if !force && record.remote_mtime_ms != 0 && meta.mtime_ms != record.remote_mtime_ms {
                ctx.set_failure_result(json!({ "conflict": true }));
                return Err(ApiError::new(
                    "conflict",
                    "Die Remote-Datei wurde seit dem Öffnen geändert",
                ));
            }
            Some(meta.mtime_ms)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            if !force {
                ctx.set_failure_result(json!({ "conflict": true }));
                return Err(ApiError::new(
                    "conflict",
                    "Die Remote-Datei wurde seit dem Öffnen gelöscht",
                ));
            }
            None
        }
        Err(error) => return Err(ApiError::from(error)),
    };
    if ctx.cancelled() {
        return Err(ApiError::canceled());
    }
    ctx.message("Lade hoch…");
    let local_path = Path::new(&record.local_path);
    let snapshot = store::file_state(local_path);
    upload_overwrite_staged(&*backend, ctx, local_path, &path, existing_mtime.is_none())?;
    let fallback_mtime = existing_mtime
        .unwrap_or(record.remote_mtime_ms)
        .max(record.remote_mtime_ms);
    let remote_mtime = match crate::vfs::sync_backend(backend.clone()).stat(&path) {
        Ok(meta) => meta.mtime_ms,
        Err(_) => fallback_mtime,
    };
    rebase(rt, &record.edit_id, snapshot, Some(remote_mtime));
    Ok(json!({ "location": loc.location() }))
}

pub(super) fn upload_overwrite_staged(
    backend: &dyn crate::vfs::Backend,
    ctx: &TaskCtx,
    local: &Path,
    destination: &str,
    was_missing: bool,
) -> Result<(), ApiError> {
    let mut reader = std::fs::File::open(local)
        .map_err(|error| ApiError::from(error).context("Lokale Kopie öffnen"))?;
    let total = reader.metadata().map(|m| m.len()).unwrap_or(0);
    ctx.progress(0, total, 0, 1);
    let staged = crate::vfs::unique_staging_path(backend, destination, "edit-upload")
        .map_err(|error| ApiError::from(error).context("Hochladen vorbereiten"))?;
    let outcome = (|| -> Result<(), ApiError> {
        let mut writer = backend
            .open_write(&staged)
            .map_err(|error| ApiError::from(error).context("Hochladen starten"))?;
        let mut buf = vec![0u8; UPLOAD_CHUNK_BYTES];
        let mut done = 0u64;
        loop {
            if ctx.cancelled() {
                return Err(ApiError::canceled());
            }
            let count = reader
                .read(&mut buf)
                .map_err(|error| ApiError::from(error).context("Lokale Kopie lesen"))?;
            if count == 0 {
                break;
            }
            writer
                .write_all(&buf[..count])
                .map_err(|error| ApiError::from(error).context("Hochladen"))?;
            done = done.saturating_add(count as u64);
            ctx.progress(done, total.max(done), 0, 1);
        }
        if ctx.cancelled() {
            return Err(ApiError::canceled());
        }
        writer
            .flush()
            .map_err(|error| ApiError::from(error).context("Hochladen abschließen"))?;
        drop(writer);
        let promoted = crate::vfs::promote_staged_replace(backend, &staged, destination);
        let promoted = match promoted {
            Err(err)
                if was_missing
                    && err.kind() == std::io::ErrorKind::NotFound
                    && backend.try_exists(&staged).unwrap_or(false) =>
            {
                crate::vfs::promote_staged_create(backend, &staged, destination)
            }
            other => other,
        };
        promoted.map_err(|error| ApiError::from(error).context("Hochgeladene Datei übernehmen"))?;
        ctx.progress(done, total.max(done), 1, 1);
        Ok(())
    })();
    if outcome.is_err() {
        let _ = backend.remove_file(&staged);
    }
    outcome
}

pub(super) fn run_upload_copy(
    rt: &Runtime,
    ctx: &TaskCtx,
    loc: &Loc,
    record: EditRecord,
) -> Result<Value, ApiError> {
    let (backend, _) = rt.resolve_live(loc)?;
    let parent = parent_path(&loc.path).unwrap_or("/").to_string();
    let snapshot = store::file_state(Path::new(&record.local_path));
    let job = transfer_job(
        Endpoint::Local,
        vec![record.local_path.clone()],
        Endpoint::Remote(backend),
        parent.clone(),
        record.local_path.clone(),
        loc.at(&parent),
    );
    run_job(ctx, job)?.into_result(ctx)?;
    rebase(rt, &record.edit_id, snapshot, None);
    Ok(json!({ "location": loc.at(&parent) }))
}

fn rebase(rt: &Runtime, edit_id: &str, snapshot: Option<(i64, u64)>, remote: Option<i64>) {
    lock(&rt.inner.announced_edits).remove(edit_id);
    let rebased = store::update(rt, |records| {
        if let Some(record) = records.iter_mut().find(|record| record.edit_id == edit_id) {
            record.rebase_to(snapshot);
            if let Some(mtime) = remote {
                record.remote_mtime_ms = mtime;
            }
        }
    });
    if let Err(error) = rebased {
        rt.record_error("Hochladen", &error.message);
    }
}
