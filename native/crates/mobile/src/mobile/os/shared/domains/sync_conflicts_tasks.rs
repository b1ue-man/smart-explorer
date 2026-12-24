//! Background tasks of `sync.checkConflicts` and `sync.resolve` (`R2-4-004`).
use serde_json::{json, Value};

use super::super::args::{canceled, invalid, str_arg};
use super::super::sync_jobs::find_job;
use super::super::sync_run::{open_pair_for, report_errors, run_bisync, spawn_for_snapshot};
use super::{
    apply_resolution, lookup, open_verified_pair_for, recorded_state, settle_before_run,
    store_with_pending, vault_sites_of_job,
};
use crate::bisync::ResolvePhase;
use crate::mobile::{ApiError, Runtime};

pub(in super::super) fn check(rt: &Runtime, args: &Value) -> Result<Value, ApiError> {
    let job = find_job(str_arg(args, "id")?)?;
    super::super::args::reject_app_internal(&job.source)?;
    super::super::args::reject_app_internal(&job.target)?;
    settle_before_run(&job.id)?;
    let title = format!("Konflikte prüfen: {}", job.name);
    let task = spawn_for_snapshot(rt, job.clone(), title, move |ctx| {
        ctx.message("Verbinde…");
        let pair = open_pair_for(ctx, &job)?;
        ctx.message("Probelauf…");
        let out = run_bisync(ctx, &job, &pair, true)?;
        if ctx.cancelled() {
            return Err(canceled("Abgebrochen"));
        }
        report_errors(ctx, &out.errors);
        if out.conflicts.is_empty() {
            if let Some((path, message)) = out.errors.first() {
                return Err(ApiError::new("internal", format!("{path}: {message}")));
            }
        }
        let first_error = out
            .errors
            .first()
            .map(|(path, message)| format!("{path}: {message}"));
        let block = out.blocked.as_ref().map(|block| crate::syncjobs::Blocked {
            kind: crate::syncjobs::block_kind(block),
            detail: block.message(),
            since: super::super::args::now_secs(),
            confirmed: false,
        });
        if out.busy {
            return Err(ApiError::new("busy", "Das Paar läuft bereits."));
        }
        let pending = if out.errors.is_empty() && !out.canceled {
            match out.state.as_ref() {
                Some(key) => {
                    super::super::sync_merge::recovery::conflicts(&pair, key, &ctx.cancel_flag())?
                }
                None => Vec::new(),
            }
        } else {
            Vec::new()
        };
        if out.errors.is_empty() && !out.canceled {
            crate::syncjobs::update_job_state(&job.id, |state| {
                state.blocked = block;
            })
            .map_err(|e| ApiError::new("internal", format!("Prüfergebnis speichern: {e}")))?;
        }
        let count = store_with_pending(
            &job.id,
            &pair,
            &job.source,
            &job.target,
            vault_sites_of_job(&job),
            out.conflicts,
            out.state,
            pending,
        );
        drop(pair);
        if let Some(error) = first_error {
            ctx.set_failure_result(json!({ "conflicts": count, "errors": out.errors.len() }));
            return Err(ApiError::new("internal", error));
        }
        ctx.message(&format!("{count} Konflikte gefunden"));
        Ok(json!({ "conflicts": count, "errors": out.errors.len() }))
    })?;
    Ok(json!({ "taskId": task }))
}

fn phase_label(phase: ResolvePhase) -> &'static str {
    match phase {
        ResolvePhase::Preparing => "prüft beide Seiten",
        ResolvePhase::BackingUp => "sichert die ersetzte Version",
        ResolvePhase::Copying => "überträgt die gewählte Version",
        ResolvePhase::Deleting => "übernimmt die Löschung",
        ResolvePhase::ReadingSignatures => "prüft das Ergebnis",
    }
}

pub(in super::super) fn resolve(rt: &Runtime, args: &Value) -> Result<Value, ApiError> {
    let job_id = str_arg(args, "id")?.to_string();
    let cid = str_arg(args, "cid")?.to_string();
    let keep_a = match str_arg(args, "choice")? {
        "a" => true,
        "b" => false,
        other => return Err(invalid(format!("Unbekannte Wahl „{other}“."))),
    };
    let (expected_pair_id, conflict) = lookup(&job_id, &cid)?;
    let state = recorded_state(&job_id)?;
    let variant_id = args
        .get("variantId")
        .filter(|v| !v.is_null())
        .map(|v| {
            v.as_str()
                .map(str::to_owned)
                .ok_or_else(|| invalid("Ungültige Datei-ID"))
        })
        .transpose()?;
    let title = format!("Konflikt lösen: {}", conflict.rel);
    let job = find_job(&job_id)?;
    let worker_job = job.clone();
    let task = spawn_for_snapshot(rt, job, title, move |ctx| {
        let pair = open_verified_pair_for(ctx, &worker_job, &expected_pair_id)?;
        let cancel = ctx.cancel_flag();
        if super::super::sync_merge::recovery::load(&pair, &state, &conflict.rel, &cancel)?
            .is_some()
        {
            return Err(invalid("Hier ist eine Zusammenführung offen. Bitte den gespeicherten Auftrag unverändert wiederholen."));
        }
        let signatures = crate::bisync::resolve_recorded(
            &*pair.a,
            &pair.root_a,
            &*pair.b,
            &pair.root_b,
            &conflict,
            keep_a,
            variant_id.as_deref(),
            &state,
            &cancel,
            |phase| ctx.message(phase_label(phase)),
        )
        .map_err(|error| {
            super::super::args::io_error("Konflikt konnte nicht gelöst werden", error)
        })?;
        let remaining = apply_resolution(&job_id, &cid, &conflict.rel, signatures)?;
        Ok(json!({ "remaining": remaining }))
    })?;
    Ok(json!({ "taskId": task }))
}
