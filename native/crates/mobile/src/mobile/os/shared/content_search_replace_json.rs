//! JSON serialization of `search.content.replace` events and summaries.
use crate::agent_proto::{ReplaceEvent, ReplaceSummary};
use crate::mobile::location::{join, Loc};
use serde_json::{json, Value};

fn location_of(base: &Loc, rel: &str) -> String {
    if rel.is_empty() {
        base.location()
    } else {
        base.at(&join(&base.path, rel))
    }
}

/// One event of `poll`; progress and the before/after lines of a dry run
/// are not events (the totals carry the progress).
pub(crate) fn event_json(base: &Loc, event: ReplaceEvent) -> Option<Value> {
    Some(match event {
        ReplaceEvent::File {
            rel, replacements, ..
        } => json!({
            "type": "file",
            "location": location_of(base, &rel),
            "rel": rel,
            "replacements": replacements,
        }),
        ReplaceEvent::Skipped { rel, reason } => json!({
            "type": "skipped",
            "location": location_of(base, &rel),
            "rel": rel,
            "reason": reason.message(),
            "reasonKey": reason.key(),
        }),
        // The paths as they were at the rename: deeper entries come first,
        // so an entry's folders still have their old names then.
        ReplaceEvent::Renamed {
            rel_before,
            rel_after,
            folder,
            replacements,
        } => json!({
            "type": "renamed",
            "location": location_of(base, &rel_after),
            "relBefore": rel_before,
            "relAfter": rel_after,
            "folder": folder,
            "replacements": replacements,
        }),
        ReplaceEvent::Progress { .. } | ReplaceEvent::Preview { .. } => return None,
    })
}

pub(crate) fn summary_json(summary: &ReplaceSummary) -> Value {
    json!({
        "filesSearched": summary.files_searched,
        "filesChanged": summary.files_changed,
        "replacements": summary.replacements,
        "skipped": summary.skipped,
        "namesChanged": summary.names_changed,
        "undoId": summary.undo_id,
        "canceled": summary.canceled,
    })
}
