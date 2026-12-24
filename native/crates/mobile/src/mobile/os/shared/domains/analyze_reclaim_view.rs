//! `reclaim.summary` and `reclaim.groups` read views for stored duplicate scans.
use serde_json::{json, Value};

use super::super::args::{invalid, str_arg};
use super::super::locations::{is_local, location_for};
use super::results::{with_stored, Stored};
use super::{resolve_remote, to_json};
use crate::mobile::ApiError;

/// `reclaim.summary {taskId}` → `{files, bytes, candidates, compared, groups,
/// protectedCount, protectedText, errorCount, errorText, limit, allocatedKnown}`.
pub(in super::super) fn summary(args: &Value) -> Result<Value, ApiError> {
    let task = str_arg(args, "taskId")?;
    let (mut value, base) = with_stored(task, |stored| match stored {
        Stored::Duplicates {
            summary,
            base,
            allocated_known,
            ..
        } => {
            let mut value = to_json(summary.view())?;
            // Whether `reclaimable` is occupied space (2026-11-18).
            value["allocatedKnown"] = json!(allocated_known);
            Ok((value, base.clone()))
        }
        _ => Err(invalid("Dieser Task ist keine Duplikatsuche.")),
    })?;
    let remote = !is_local(&base);
    value["remote"] = json!(remote);
    // Never hold the result-store lock during a connection/capability query.
    let can_recycle = if remote {
        resolve_remote(&base).and_then(|(backend, root)| {
            crate::vfs::supports_recycle(&*backend, &root)
                .map_err(|error| ApiError::internal(error.to_string()))
        })
    } else {
        Ok(true)
    };
    // A disconnected host must not hide the already completed report.
    value["canRecycle"] = json!(can_recycle.as_ref().copied().unwrap_or(false));
    if let Err(error) = can_recycle {
        value["recycleNote"] = json!(error.to_string());
    }
    Ok(value)
}

pub(in super::super) fn groups(args: &Value) -> Result<Value, ApiError> {
    let task = str_arg(args, "taskId")?;
    with_stored(task, |stored| {
        let Stored::Duplicates { groups, base, .. } = stored else {
            return Err(invalid("Dieser Task ist keine Duplikatsuche."));
        };
        let list: Vec<Value> = groups
            .iter()
            .map(|group| {
                let items: Vec<Value> = group
                    .items
                    .iter()
                    .map(|item| {
                        json!({
                            "location": location_for(base, &item.path),
                            "mtimeMs": item.mtime_ms,
                        })
                    })
                    .collect();
                json!({
                    "size": group.size,
                    "reclaimable": group.reclaimable,
                    "items": items,
                    "contentVerified": group.hash.algorithm == crate::analytics::HashAlgorithm::Sha256,
                })
            })
            .collect();
        Ok(Value::Array(list))
    })
}
