//! Conflict context per job (in memory, without holding open `BackendHandle`s):
//! the pair id and open conflicts of the last run or dry run, plus resolved
//! entries whose baseline update is not saved yet. Fresh backend pairs are
//! opened only for the duration of `sync.resolve` or `sync.merge*` (`R2-4-004`).
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::{json, Value};

use super::args::{invalid, str_arg};
use super::sync_run::{job_owned, open_pair, open_pair_for};
use crate::bisync::{Baseline, Conflict, Sig};
use crate::linemerge::Row;
use crate::mobile::location::Loc;
use crate::mobile::runtime::{canonical_vault_site, location_matches_vault_site};
use crate::mobile::{ApiError, TaskCtx};
use crate::syncjobs::SyncJob;
use crate::vfs::BackendHandle;

#[path = "sync_conflicts_tasks.rs"]
mod tasks;
pub(super) use tasks::{check, resolve};

/// Largest text side the line merge accepts through its regular-file reader.
const MAX_MERGE_BYTES: u64 = 16 * 1024 * 1024;

pub(super) struct PairContext {
    pub a: BackendHandle,
    pub root_a: String,
    pub b: BackendHandle,
    pub root_b: String,
    pub pair: String,
}

/// Loaded line-merge rows of one conflict plus the file states and texts they
/// came from (the rows lose line endings; "keep both" writes the texts as read).
pub(super) struct MergeDraft {
    pub cid: String,
    pub rows: Vec<Row>,
    pub state_a: (u64, i64),
    pub state_b: (u64, i64),
    pub text_a: String,
    pub text_b: String,
    pub retry: bool,
    pub pending: Option<crate::bisync::PendingMerge>,
}

struct JobConflicts {
    pair_id: String,
    source: String,
    target: String,
    vault_sites: Vec<String>,
    items: Vec<(String, Conflict)>,
    resolved: Baseline,
    merge: Option<MergeDraft>,
    state: Option<crate::bisync::StateKey>,
    pending: BTreeSet<String>,
}

static CONFLICTS: Mutex<BTreeMap<String, JobConflicts>> = Mutex::new(BTreeMap::new());
/// Serializes load-merge-save of baselines.
static SAVING: Mutex<()> = Mutex::new(());
static NEXT_CID: AtomicU64 = AtomicU64::new(1);

fn with_state<T>(work: impl FnOnce(&mut BTreeMap<String, JobConflicts>) -> T) -> T {
    let mut guard: MutexGuard<'_, _> = CONFLICTS.lock().unwrap_or_else(PoisonError::into_inner);
    work(&mut guard)
}

pub(super) fn vault_sites_of_job(job: &SyncJob) -> Vec<String> {
    let mut sites = Vec::new();
    let mut push = |site: String| {
        if !site.is_empty() && !sites.contains(&site) {
            sites.push(site);
        }
    };
    push(job.vault_site_a.clone());
    push(job.vault_site_b.clone());
    for endpoint in [&job.source, &job.target] {
        if let Ok(loc) = Loc::parse(endpoint) {
            if let Some(site) = canonical_vault_site(&loc) {
                push(site);
            }
        }
    }
    sites
}

/// Replaces the job's context with the result of a run or dry run (test helper
/// and non-recorded runs). Drops `pair` immediately so no `BackendHandle` stays open.
#[allow(dead_code)]
pub(super) fn store_run(job_id: &str, pair: PairContext, conflicts: Vec<Conflict>) {
    if conflicts.is_empty() {
        forget(job_id);
        return;
    }
    let source = pair.root_a.clone();
    let target = pair.root_b.clone();
    store_with_pending(job_id, &pair, &source, &target, Vec::new(), conflicts, None, Vec::new());
}

/// Records conflicts left by a real `sync.run`. When `conflicts` is empty, any
/// previous conflict entry for `job.id` is removed instead of retained.
pub(super) fn store_recorded_run_for_job(
    job: &SyncJob,
    pair: &PairContext,
    conflicts: Vec<Conflict>,
    state: Option<crate::bisync::StateKey>,
) {
    if conflicts.is_empty() {
        forget(&job.id);
        return;
    }
    store_with_pending(
        &job.id,
        pair,
        &job.source,
        &job.target,
        vault_sites_of_job(job),
        conflicts,
        state,
        Vec::new(),
    );
}

#[allow(clippy::too_many_arguments)]
fn store_with_pending(
    job_id: &str,
    pair: &PairContext,
    source: &str,
    target: &str,
    vault_sites: Vec<String>,
    mut conflicts: Vec<Conflict>,
    state: Option<crate::bisync::StateKey>,
    pending: Vec<Conflict>,
) -> usize {
    let pending_names = pending
        .iter()
        .map(|conflict| conflict.rel.clone())
        .collect();
    if !pending.is_empty() {
        let keys = crate::bisync::pair_key_policy(&*pair.a, &pair.root_a, &*pair.b, &pair.root_b);
        let protected: BTreeSet<_> = pending
            .iter()
            .map(|conflict| keys.key(&conflict.rel).into_owned())
            .collect();
        conflicts.retain(|conflict| !protected.contains(keys.key(&conflict.rel).as_ref()));
        conflicts.extend(pending);
    }
    let items: Vec<_> = conflicts
        .into_iter()
        .map(|conflict| {
            let cid = format!("c{}", NEXT_CID.fetch_add(1, Ordering::Relaxed));
            (cid, conflict)
        })
        .collect();
    let count = items.len();
    let context = JobConflicts {
        pair_id: pair.pair.clone(),
        source: source.to_string(),
        target: target.to_string(),
        vault_sites,
        items,
        resolved: Baseline::new(),
        merge: None,
        state,
        pending: pending_names,
    };
    with_state(|map| map.insert(job_id.to_string(), context));
    count
}

pub(super) fn recorded_state(job_id: &str) -> Result<crate::bisync::StateKey, ApiError> {
    with_state(|state| state.get(job_id).and_then(|context| context.state.clone())).ok_or_else(
        || invalid("Bitte Konflikte neu prüfen; der aufgezeichnete Sync-Zustand fehlt."),
    )
}

pub(super) fn forget(job_id: &str) {
    with_state(|state| state.remove(job_id));
}

pub(super) fn forget_vault_site(site: &str) {
    with_state(|state| {
        state.retain(|_, context| {
            if context.vault_sites.iter().any(|s| s == site) {
                return false;
            }
            let src_loc = Loc::parse(&context.source).ok();
            let dst_loc = Loc::parse(&context.target).ok();
            !location_matches_vault_site(None, src_loc.as_ref(), site)
                && !location_matches_vault_site(None, dst_loc.as_ref(), site)
        });
    });
}

pub(super) fn forget_matching(matches_endpoint: &dyn Fn(&str) -> bool) {
    with_state(|state| {
        state.retain(|_, context| {
            !matches_endpoint(&context.source) && !matches_endpoint(&context.target)
        });
    });
}

/// Expected pair id and conflict of `cid`, without holding open backends.
pub(super) fn lookup(job_id: &str, cid: &str) -> Result<(String, Conflict), ApiError> {
    with_state(|state| {
        let context = state.get(job_id).ok_or_else(not_loaded)?;
        let conflict = context
            .items
            .iter()
            .find(|(id, _)| id == cid)
            .map(|(_, conflict)| conflict.clone())
            .ok_or_else(|| ApiError::new("not_found", "Konflikt ist nicht mehr offen."))?;
        Ok((context.pair_id.clone(), conflict))
    })
}

pub(super) fn open_verified_pair(job: &SyncJob, expected_pair_id: &str) -> Result<PairContext, ApiError> {
    let pair = open_pair(job)?;
    if pair.pair != expected_pair_id {
        return Err(invalid(
            "Der Sync-Job hat sich geändert – bitte Konflikte neu prüfen.",
        ));
    }
    Ok(pair)
}

pub(super) fn open_verified_pair_for(
    ctx: &TaskCtx,
    job: &SyncJob,
    expected_pair_id: &str,
) -> Result<PairContext, ApiError> {
    let pair = open_pair_for(ctx, job)?;
    if pair.pair != expected_pair_id {
        return Err(invalid(
            "Der Sync-Job hat sich geändert – bitte Konflikte neu prüfen.",
        ));
    }
    Ok(pair)
}

fn not_loaded() -> ApiError {
    ApiError::new(
        "not_found",
        "Konfliktliste nicht geladen – bitte „Konflikte prüfen“.",
    )
}

pub(super) fn set_merge(job_id: &str, draft: MergeDraft) {
    with_state(|state| {
        if let Some(context) = state.get_mut(job_id) {
            context.merge = Some(draft);
        }
    });
}

/// Row count of the loaded merge of `cid` (`None` = not loaded).
pub(super) fn merge_len(job_id: &str, cid: &str) -> Option<usize> {
    with_state(|state| {
        state
            .get(job_id)?
            .merge
            .as_ref()
            .filter(|draft| draft.cid == cid)
            .map(|draft| draft.rows.len())
    })
}

pub(super) fn take_merge(job_id: &str, cid: &str) -> Option<MergeDraft> {
    with_state(|state| {
        let context = state.get_mut(job_id)?;
        if context.merge.as_ref().is_some_and(|draft| draft.cid == cid) {
            context.merge.take()
        } else {
            None
        }
    })
}

/// Records a finished resolution; saves the baseline once nothing is open.
pub(super) fn apply_resolution(
    job_id: &str,
    cid: &str,
    rel: &str,
    signatures: (Option<Sig>, Option<Sig>),
) -> Result<usize, ApiError> {
    let remaining = with_state(|state| {
        let context = state.get_mut(job_id)?;
        context.items.retain(|(id, _)| id != cid);
        if context.merge.as_ref().is_some_and(|draft| draft.cid == cid) {
            context.merge = None;
        }
        if context.state.is_none() {
            context.resolved.insert(rel.to_string(), signatures);
        }
        Some(context.items.len())
    })
    .ok_or_else(not_loaded)?;
    if remaining == 0 {
        save_resolved(job_id)?;
    }
    Ok(remaining)
}

/// Merges the unsaved resolved entries into the stored baseline.
fn save_resolved(job_id: &str) -> Result<(), ApiError> {
    let _saving = SAVING.lock().unwrap_or_else(PoisonError::into_inner);
    let Some((pair, resolved)) = with_state(|state| {
        state
            .get(job_id)
            .filter(|context| !context.resolved.is_empty())
            .map(|context| (context.pair_id.clone(), context.resolved.clone()))
    }) else {
        return Ok(());
    };
    let path = crate::bisync::baseline_path(&pair);
    let saved = crate::bisync::load_baseline(&path).and_then(|mut baseline| {
        baseline.extend(resolved.iter().map(|(rel, sigs)| (rel.clone(), *sigs)));
        crate::bisync::save_baseline(&path, &baseline)
    });
    if let Err(error) = saved {
        return Err(ApiError::new(
            "internal",
            format!("Synchronisierungsstand konnte nicht gespeichert werden: {error}"),
        ));
    }
    with_state(|state| {
        if let Some(context) = state.get_mut(job_id) {
            context
                .resolved
                .retain(|rel, sigs| resolved.get(rel) != Some(&*sigs));
        }
    });
    Ok(())
}

pub(super) fn settle_before_run(job_id: &str) -> Result<(), ApiError> {
    if job_owned(job_id) {
        return Err(ApiError::new(
            "busy",
            "Für diesen Sync-Job läuft bereits ein Vorgang – bitte warten.",
        ));
    }
    settle_reserved(job_id)
}

pub(super) fn settle_reserved(job_id: &str) -> Result<(), ApiError> {
    save_resolved(job_id).map_err(|error| ApiError::new("conflict", error.message))
}

fn side(
    signature: Option<Sig>,
    duplicates: Option<&crate::bisync::DuplicateConflict>,
    keep_a: bool,
) -> Value {
    let mut value = match signature {
        Some(sig) => json!({ "exists": true, "size": sig.size, "mtimeMs": sig.mtime_ms }),
        None => json!({ "exists": false, "size": 0, "mtimeMs": 0 }),
    };
    if let Some(group) = duplicates {
        value["needsVariantChoice"] = json!(group.needs_variant_choice(keep_a));
        value["variants"] = json!(group
            .variants(keep_a)
            .iter()
            .map(|v| json!({
                "id": v.id, "size": v.content_size, "mtimeMs": v.signature.mtime_ms,
                "checksum": v.content_md5,
            }))
            .collect::<Vec<_>>());
    }
    value
}

pub(super) fn conflicts(args: &Value) -> Result<Value, ApiError> {
    let job_id = str_arg(args, "id")?;
    Ok(with_state(|state| match state.get(job_id) {
        None => json!({ "available": false, "items": [] }),
        Some(context) => {
            let items: Vec<Value> = context
                .items
                .iter()
                .map(|(cid, conflict)| {
                    let pending = context.pending.contains(&conflict.rel);
                    let text = pending
                        || (conflict.duplicates.is_none()
                            && [conflict.a, conflict.b]
                                .iter()
                                .all(|sig| sig.is_some_and(|sig| sig.size <= MAX_MERGE_BYTES)));
                    json!({
                        "cid": cid,
                        "path": conflict.rel,
                        "a": side(conflict.a, conflict.duplicates.as_ref(), true),
                        "b": side(conflict.b, conflict.duplicates.as_ref(), false),
                        "text": text,
                        "pendingMerge": pending,
                    })
                })
                .collect();
            json!({ "available": true, "items": items })
        }
    }))
}

pub(super) fn skip(args: &Value) -> Result<Value, ApiError> {
    let job_id = str_arg(args, "id")?;
    let cid = str_arg(args, "cid")?;
    let none_open = with_state(|state| {
        let context = state.get_mut(job_id).ok_or_else(not_loaded)?;
        context.items.retain(|(id, _)| id != cid);
        if context.merge.as_ref().is_some_and(|draft| draft.cid == cid) {
            context.merge = None;
        }
        Ok::<_, ApiError>(context.items.is_empty())
    })?;
    if none_open {
        save_resolved(job_id)?;
    }
    Ok(json!({}))
}

pub(super) fn finish(args: &Value) -> Result<Value, ApiError> {
    save_resolved(str_arg(args, "id")?)?;
    Ok(json!({}))
}

#[cfg(test)]
#[path = "sync_conflict_variant_task_tests.rs"]
mod variant_tests;
