//! „Beide behalten“ of `resolve` (plan C5 „Lösen“, „Unterbrochenes both“).
//!
//! - Both versions are loaded like the desktop's merge window
//!   (`gui/src/app/os/shared/sync_merge_task.rs`): their places from
//!   `bisync::recorded_original_paths_for_key`, at most [`BOTH_LIMIT`] per
//!   side (both lie in memory at once), then handed to
//!   `bisync::merge_recorded_for_key` with `MergeChoice::KeepBoth`. The kept
//!   version stays under the name on both sides, the other one becomes a
//!   conflict copy on both sides.
//! - An interrupted merge is finished with its stored inputs and its stored
//!   choice, never with freshly loaded bytes (those may differ after a
//!   partial write and would be refused).
use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};

use super::pair_gate;
use crate::bisync::{
    Conflict, MergeChoice, MergeReport, OriginalContent, PendingMerge, RecordedMergeChoice, Sig,
    StateKey,
};
use crate::project::core::work::ConflictRecord;
use crate::vfs::Backend;

/// Largest version `both` loads per side (the merge window's limit).
pub const BOTH_LIMIT: u64 = 16 * 1024 * 1024;
/// The refusal above [`BOTH_LIMIT`].
pub const TOO_LARGE: &str = "Datei zu groß für ‚beide behalten‘ – `this` oder `other` wählen";
/// Read size of one step while loading a version.
const CHUNK: usize = 64 * 1024;

/// Both sides of a pair, resolved like the run (`connect::resolve_endpoint`
/// of the setup's source and target).
pub struct Sides<'a> {
    pub a: &'a dyn Backend,
    pub root_a: &'a str,
    pub b: &'a dyn Backend,
    pub root_b: &'a str,
}

/// Keeps both versions of `conflict`, fresh from the pair's run with state
/// `key`: side A's version keeps the name when `keep_a`, else side B's; the
/// other one becomes the conflict copy. `keep_a` is always the requester's
/// own side. `Ok` names the copy.
pub fn keep_both(
    sides: &Sides<'_>,
    conflict: &Conflict,
    key: &StateKey,
    keep_a: bool,
    cancel: &AtomicBool,
) -> Result<String, String> {
    if conflict.duplicates.is_some() {
        return Err(
            "‚beide behalten‘ geht nicht bei mehreren Dateivarianten – `this` oder `other` wählen"
                .into(),
        );
    }
    let (kept, copied) = if keep_a {
        (conflict.a, conflict.b)
    } else {
        (conflict.b, conflict.a)
    };
    if kept.is_none() {
        return Err(
            "Die Fassung dieses Geräts ist gelöscht – ‚beide behalten‘ braucht sie, `other` wählen"
                .into(),
        );
    }
    if copied.is_none() {
        return Err(
            "Die Fassung der Gegenseite ist gelöscht – keine Konfliktkopie möglich, `this` wählen"
                .into(),
        );
    }
    if [conflict.a, conflict.b]
        .iter()
        .flatten()
        .any(|sig| sig.size > BOTH_LIMIT)
    {
        return Err(TOO_LARGE.into());
    }
    let paths = crate::bisync::recorded_original_paths_for_key(
        sides.a,
        sides.root_a,
        sides.b,
        sides.root_b,
        key,
        &conflict.rel,
    )
    .map_err(|error| format!("Orte der Fassungen: {error}"))?;
    let bytes_a = load(sides.a, &paths.path_a, conflict.a, cancel)?;
    let bytes_b = load(sides.b, &paths.path_b, conflict.b, cancel)?;
    let report = crate::bisync::merge_recorded_for_key(
        sides.a,
        sides.root_a,
        sides.b,
        sides.root_b,
        key,
        conflict,
        OriginalContent {
            signature: conflict.a,
            bytes: bytes_a.as_deref(),
        },
        OriginalContent {
            signature: conflict.b,
            bytes: bytes_b.as_deref(),
        },
        MergeChoice::KeepBoth { keep_a },
        cancel,
        |_| {},
    )
    .map_err(|failure| {
        format!(
            "‚beide behalten‘ nicht abgeschlossen: {} – `resolve` erneut aufrufen; eine begonnene \
             Zusammenführung wird dann mit den gespeicherten Eingaben abgeschlossen",
            failure.error
        )
    })?;
    Ok(format!("beide Fassungen behalten{}", copies(&report)))
}

/// Finishes the stored merge `pending` of the pair with state `key` with
/// its stored inputs and stored choice (C5 „Unterbrochenes both“, like the
/// surfaces' recovery: „The repeat uses the exact stored bytes“). `Ok`
/// names the result, `Err` the engine's reason.
pub fn finish_pending(
    sides: &Sides<'_>,
    key: &StateKey,
    pending: &PendingMerge,
    cancel: &AtomicBool,
) -> Result<String, String> {
    let choice = match pending.choice {
        RecordedMergeChoice::Write => MergeChoice::Write(pending.merged.as_slice()),
        RecordedMergeChoice::KeepBoth { keep_a } => MergeChoice::KeepBoth { keep_a },
    };
    let report = crate::bisync::merge_recorded_for_key(
        sides.a,
        sides.root_a,
        sides.b,
        sides.root_b,
        key,
        &pending.conflict,
        OriginalContent {
            signature: pending.conflict.a,
            bytes: pending.original_a.as_deref(),
        },
        OriginalContent {
            signature: pending.conflict.b,
            bytes: pending.original_b.as_deref(),
        },
        choice,
        cancel,
        |_| {},
    )
    .map_err(|failure| failure.error.to_string())?;
    Ok(format!("abgeschlossen{}", copies(&report)))
}

/// The pair's conflict record of `rel` marked as an interrupted merge
/// (`interrupted` = the stored choice) when a stored merge exists for it,
/// so `status` names it at once after a `both` stopped after its first
/// write (C5 „Unterbrochenes both“); `None` without one or when it cannot be
/// read (the pair's next run marks it then).
pub fn interrupted_record(
    sides: &Sides<'_>,
    key: &StateKey,
    stored: &ConflictRecord,
) -> Option<ConflictRecord> {
    let pending = crate::bisync::pending_merge_for_key(
        sides.a,
        sides.root_a,
        sides.b,
        sides.root_b,
        key,
        &stored.path,
    )
    .ok()??;
    let choice = pair_gate::choice_text(&pending.choice);
    let mut marked = pair_gate::conflict_record(
        &pending.conflict,
        &stored.folder,
        &stored.device_id,
        &stored.device_label,
        Some(choice.clone()),
    );
    marked.detail = format!("unterbrochene Zusammenführung ({choice})");
    Some(marked)
}

/// `, Konfliktkopie <names>` for the copies a merge kept (relative to the
/// work folder); empty without one.
fn copies(report: &MergeReport) -> String {
    if report.preserved.is_empty() {
        return String::new();
    }
    let names: Vec<&str> = report
        .preserved
        .iter()
        .map(|file| file.rel.as_str())
        .collect();
    format!(", Konfliktkopie {}", names.join(", "))
}

/// One version as the conflict recorded it (`None` = absent), read with a
/// bound of [`BOTH_LIMIT`] bytes.
fn load(
    backend: &dyn Backend,
    path: &str,
    signature: Option<Sig>,
    cancel: &AtomicBool,
) -> Result<Option<Vec<u8>>, String> {
    let Some(signature) = signature else {
        return Ok(None);
    };
    if signature.size > BOTH_LIMIT {
        return Err(TOO_LARGE.into());
    }
    let mut reader = crate::vfs::open_read_regular(backend, path, None)
        .map_err(|error| format!("{path}: {error}"))?;
    let limit = usize::try_from(BOTH_LIMIT).unwrap_or(usize::MAX);
    let mut bytes = Vec::with_capacity(usize::try_from(signature.size).unwrap_or(0));
    let mut chunk = vec![0u8; CHUNK];
    loop {
        if cancel.load(Ordering::Acquire) {
            return Err("abgebrochen".into());
        }
        let count = reader
            .read(&mut chunk)
            .map_err(|error| format!("{path}: {error}"))?;
        if count == 0 {
            break;
        }
        if count > limit.saturating_sub(bytes.len()) {
            return Err(TOO_LARGE.into());
        }
        bytes.extend_from_slice(&chunk[..count]);
    }
    Ok(Some(bytes))
}
