//! The freeze marks of the hub's pairs and their confirmation (plan C4
//! „Einfrier-Marken“, „Kennung der Marke“, „Bestätigung auf dem
//! Hauptgerät“, „Reihenfolge Zustand → Marken“). Every step here is local:
//! marks are files below the sync data folder, the confirmation is one
//! probe of the pair lock without waiting (`try_acquire_ignoring_freeze`)
//! or, outside the store lock, with a bounded wait.
use std::collections::BTreeMap;
use std::io;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use super::jobs::{self, WantedSetup, HUB_REASON};
use crate::bisync::freeze_marks::{self, FreezeInfo, FreezeMark};
use crate::bisync::PairLock;
use crate::project::core::types::ProjectRecord;
use crate::project::core::work::{FreezeState, PairFreeze, WorkFile, WorkState};

/// A hub mark younger than this stays when the tick finds no order (C4:
/// „älter als 60 s“).
pub const HUB_MARK_GRACE: Duration = Duration::from_secs(60);

/// Cause of a pair whose holder was not probed yet.
pub const NOT_PROBED: &str = "Paarsperre noch nicht geprüft";
/// Cause of a pair whose lock is held.
pub const LOCK_HELD: &str = "Paarsperre belegt";
/// Cause of a pair that moved to a new lock ID.
pub const ID_CHANGED: &str = "Paarkennung gewechselt";

/// What a mark records for an order of `device_label` in `record`.
pub fn info(record: &ProjectRecord, device_label: &str, goal: &str, since_ms: i64) -> FreezeInfo {
    FreezeInfo {
        project_id: record.id.clone(),
        project_name: record.name.clone(),
        device_name: device_label.to_owned(),
        goal: goal.to_owned(),
        since_ms,
    }
}

/// The current lock ID of every wanted setup, resolved like its run
/// (C4 „Kennung der Marke“), and the setups that did not resolve with the
/// reason. Resolving opens both sides like the run does: a Share location
/// through the background worker (up to 45 s for an unreachable device), a
/// UNC location with its saved connection (Tor 2 R23-B-01); the tick calls
/// it only for a member it has just read.
pub fn current_lock_ids(
    setups: &[WantedSetup],
) -> (BTreeMap<String, String>, Vec<(String, String)>) {
    let mut ids = BTreeMap::new();
    let mut failed = Vec::new();
    for setup in setups {
        match jobs::lock_id(&setup.job) {
            Ok(id) => {
                ids.insert(setup.job.id.clone(), id);
            }
            Err(error) => failed.push((setup.job.id.clone(), error)),
        }
    }
    (ids, failed)
}

/// The pairs of a new order `seq` of the hub, all pending.
pub fn order_pairs(
    setups: &[WantedSetup],
    lock_ids: &BTreeMap<String, String>,
    seq: i64,
) -> Vec<PairFreeze> {
    setups
        .iter()
        .map(|setup| {
            let lock_id = lock_ids.get(&setup.job.id).cloned().unwrap_or_default();
            let cause = if lock_id.is_empty() {
                "Paarkennung nicht bestimmbar".to_owned()
            } else {
                NOT_PROBED.to_owned()
            };
            PairFreeze {
                job_id: setup.job.id.clone(),
                lock_id,
                device_id: setup.device_id.clone(),
                folder: setup.folder.clone(),
                state: FreezeState::Pending { cause },
                seq,
                previous_lock_id: None,
            }
        })
        .collect()
}

/// Sets the mark `hub` of every pair with a known lock ID (C4: `start`
/// sets them after saving `Active`; `AlreadyExists` counts as set).
pub fn set_hub_marks(pairs: &[PairFreeze], info: &FreezeInfo) -> Result<(), String> {
    for pair in pairs.iter().filter(|pair| !pair.lock_id.is_empty()) {
        freeze_marks::set(&pair.lock_id, HUB_REASON, info)
            .map_err(|error| format!("Einfrier-Marke von {}: {error}", pair.job_id))?;
    }
    Ok(())
}

/// Removes the mark `hub` under every lock ID of the project's pairs,
/// including IDs of a relocation not yet finished.
pub fn clear_hub_marks(work: &WorkFile) -> Result<(), String> {
    let mut ids: Vec<&str> = work.lock_ids.values().map(String::as_str).collect();
    for pair in &work.pairs {
        ids.push(&pair.lock_id);
        if let Some(previous) = &pair.previous_lock_id {
            ids.push(previous);
        }
    }
    clear_reason(ids, HUB_REASON)
}

/// Removes the mark `reason` under every one of `lock_ids`.
pub fn clear_reason<'a>(
    lock_ids: impl IntoIterator<Item = &'a str>,
    reason: &str,
) -> Result<(), String> {
    for id in lock_ids.into_iter().filter(|id| !id.is_empty()) {
        freeze_marks::clear(id, reason).map_err(|error| format!("Einfrier-Marke: {error}"))?;
    }
    Ok(())
}

/// Whether the mark `reason` lies under `lock_id`.
pub fn has_mark(lock_id: &str, reason: &str) -> io::Result<bool> {
    if lock_id.is_empty() {
        return Ok(false);
    }
    Ok(freeze_marks::reasons(lock_id)?
        .iter()
        .any(|mark| mark.reason == reason))
}

/// The lock IDs of the pairs of member `device_id`.
pub fn member_lock_ids<'a>(
    setups: &'a [WantedSetup],
    lock_ids: &'a BTreeMap<String, String>,
    device_id: &'a str,
) -> impl Iterator<Item = &'a str> + 'a {
    setups
        .iter()
        .filter(move |setup| setup.device_id == device_id)
        .filter_map(move |setup| lock_ids.get(&setup.job.id).map(String::as_str))
}

/// Sets (`frozen`) or removes the mark `member-<X>` under every lock ID of
/// X's pairs (C4: after a valid read with a sequence number not smaller
/// than the stored one; the caller holds the store lock).
pub fn align_member_marks(
    setups: &[WantedSetup],
    lock_ids: &BTreeMap<String, String>,
    device_id: &str,
    frozen: Option<&FreezeInfo>,
) -> Result<(), String> {
    let reason = jobs::member_reason(device_id);
    for id in member_lock_ids(setups, lock_ids, device_id) {
        match frozen {
            Some(info) => freeze_marks::set(id, &reason, info),
            None => freeze_marks::clear(id, &reason),
        }
        .map_err(|error| format!("Einfrier-Marke: {error}"))?;
    }
    Ok(())
}

/// The result of one probe of a pair lock without freeze check.
fn probe(lock_id: &str, wait: Duration, cancel: &AtomicBool) -> Result<(), String> {
    let taken = if wait.is_zero() {
        PairLock::try_acquire_ignoring_freeze(lock_id)
    } else {
        PairLock::acquire_ignoring_freeze_wait(lock_id, wait, cancel)
    };
    match taken {
        Ok(probe) => {
            probe.release();
            Ok(())
        }
        Err(error) if error.kind() == io::ErrorKind::WouldBlock => Err(LOCK_HELD.to_owned()),
        Err(error) => Err(error.to_string()),
    }
}

/// Moves `pair` to the lock ID `id` (C4 „Kennung der Marke“): pending
/// under the new ID; the ID it leaves is kept as `previous_lock_id`, whose
/// mark `hub` goes once the pair is confirmed under the new one
/// ([`finish_move`]). An earlier ID still kept stays kept (its mark stays
/// until then); a move back to it keeps the ID just left instead. An ID
/// left while an earlier one is kept was never confirmed (the pair stayed
/// pending since it left the kept one): its mark `hub` goes at once, so no
/// mark under an intermediate ID outlasts the order (Tor 2 R22-N-01). The
/// callers set the mark under `id` before (tick, confirmation) or right
/// after under the same store lock (joining `start`).
fn move_pair(pair: &mut PairFreeze, id: &str) {
    let old = std::mem::replace(&mut pair.lock_id, id.to_owned());
    if pair.previous_lock_id.as_deref() == Some(id) {
        pair.previous_lock_id = None;
    }
    if !old.is_empty() {
        match pair.previous_lock_id.as_deref() {
            None => pair.previous_lock_id = Some(old),
            Some(kept) if kept != old && old != id => {
                let _ = freeze_marks::clear(&old, HUB_REASON);
            }
            Some(_) => {}
        }
    }
    pair.state = FreezeState::Pending {
        cause: ID_CHANGED.into(),
    };
}

/// The current lock ID of `pair` (`lock_ids` of the work file) when it
/// differs from the one its mark sits under.
fn moved_to<'a>(lock_ids: &'a BTreeMap<String, String>, pair: &PairFreeze) -> Option<&'a str> {
    lock_ids
        .get(&pair.job_id)
        .map(String::as_str)
        .filter(|id| !id.is_empty() && *id != pair.lock_id)
}

/// Moves every pair of the order `seq` whose current lock ID differs to
/// that ID, pending (Tor 2 R2-B-01: a joining `start` takes the fresh IDs
/// with their pairs). Sets no mark.
pub fn follow_lock_ids(work: &mut WorkFile, seq: i64) {
    for pair in work.pairs.iter_mut().filter(|pair| pair.seq == seq) {
        if let Some(id) = moved_to(&work.lock_ids, pair) {
            move_pair(pair, id);
        }
    }
}

/// Whether a pair of the order `seq` still has to be confirmed: one is not
/// confirmed for it, or its lock ID changed (Tor 2 R2-B-01).
pub fn needs_confirm(work: &WorkFile, seq: i64) -> bool {
    !work.all_confirmed(seq)
        || work
            .pairs
            .iter()
            .any(|pair| pair.seq == seq && moved_to(&work.lock_ids, pair).is_some())
}

/// A confirmed pair that moved: the mark `hub` under the ID it left goes
/// now (C4 „Kennung der Marke“).
pub fn finish_move(pair: &mut PairFreeze) {
    if pair.state != FreezeState::Confirmed {
        return;
    }
    if let Some(previous) = pair.previous_lock_id.take() {
        if previous != pair.lock_id {
            let _ = freeze_marks::clear(&previous, HUB_REASON);
        }
    }
}

/// What the mark `hub` under one of `lock_ids` records, the first readable.
fn hub_info<'a>(lock_ids: impl IntoIterator<Item = &'a str>) -> Option<FreezeInfo> {
    lock_ids
        .into_iter()
        .filter(|id| !id.is_empty())
        .filter_map(|id| freeze_marks::reasons(id).ok())
        .flatten()
        .filter(|mark| mark.reason == HUB_REASON)
        .find_map(|mark| mark.info)
}

/// Hub, under the store lock: checks the pairs of the running order
/// locally (C4 „Bestätigung“): a confirmed pair stays confirmed while its
/// mark `hub` lies under the current ID; a pending pair is confirmed when
/// the mark lies there and the pair lock is free right now. A pair whose
/// current ID changed is never confirmed under the ID it left (Tor 2
/// R2-B-01): it moves to the new ID once its mark is set there (copied from
/// the old one), else it stays pending where it is. Returns the work
/// folders of the unconfirmed pairs with their cause. Without an order
/// there is nothing to confirm.
pub fn confirm_locked(work: &mut WorkFile) -> Vec<(String, String)> {
    let Some(seq) = (match &work.state {
        WorkState::Active { seq, .. } => Some(*seq),
        _ => None,
    }) else {
        return Vec::new();
    };
    let never = AtomicBool::new(false);
    let mut unconfirmed = Vec::new();
    for pair in work.pairs.iter_mut().filter(|pair| pair.seq == seq) {
        if let Some(id) = moved_to(&work.lock_ids, pair) {
            // The mark goes first under the new ID, with what the order
            // recorded under the old one; then the pair follows it.
            let previous = pair.previous_lock_id.as_deref().unwrap_or_default();
            let carried = hub_info([pair.lock_id.as_str(), previous])
                .is_some_and(|info| freeze_marks::set(id, HUB_REASON, &info).is_ok());
            if !carried {
                // Nothing to take along: pending where it is; the tick or
                // a joining `start` moves it with a mark of its own.
                let cause = format!("{ID_CHANGED} – `project start` erneut aufrufen");
                unconfirmed.push((pair.folder.clone(), cause.clone()));
                pair.state = FreezeState::Pending { cause };
                continue;
            }
            move_pair(pair, id);
        }
        let marked = has_mark(&pair.lock_id, HUB_REASON);
        pair.state = match (&pair.state, marked) {
            (_, Err(error)) => FreezeState::Pending {
                cause: format!("Einfrier-Marke nicht lesbar: {error}"),
            },
            (_, Ok(false)) => FreezeState::Pending {
                cause: "Einfrier-Marke fehlt – `project start` erneut aufrufen".into(),
            },
            (FreezeState::Confirmed, Ok(true)) => FreezeState::Confirmed,
            (FreezeState::Pending { .. }, Ok(true)) => {
                match probe(&pair.lock_id, Duration::ZERO, &never) {
                    Ok(()) => FreezeState::Confirmed,
                    Err(cause) => FreezeState::Pending { cause },
                }
            }
        };
        // Relocation done: the old mark goes once the new one holds.
        finish_move(pair);
        if let FreezeState::Pending { cause } = &pair.state {
            unconfirmed.push((pair.folder.clone(), cause.clone()));
        }
    }
    unconfirmed
}

/// Hub `start`, outside the store lock: waits for the holder of every
/// pending pair, at most `total` together (C4: 120 s). Returns per job ID
/// whether its lock was free (`Ok(awaited)`: a holder was awaited) or the
/// cause it stays pending with.
pub fn await_holders(
    pairs: &[PairFreeze],
    total: Duration,
    cancel: &AtomicBool,
) -> BTreeMap<String, Result<bool, String>> {
    let deadline = Instant::now() + total;
    let mut outcome = BTreeMap::new();
    for pair in pairs.iter().filter(|pair| !pair.lock_id.is_empty()) {
        let first = probe(&pair.lock_id, Duration::ZERO, cancel);
        let result = match first {
            Ok(()) => Ok(false),
            Err(cause) if cause == LOCK_HELD => {
                let left = deadline.saturating_duration_since(Instant::now());
                probe(&pair.lock_id, left, cancel).map(|()| true)
            }
            Err(cause) => Err(cause),
        };
        outcome.insert(pair.job_id.clone(), result);
    }
    outcome
}

/// Whether [`relocate_locked`] would change `work` with the freshly
/// resolved `fresh`: a lock ID differs from the stored one or, while
/// `Active`, from the ID a pair's mark sits under. The tick resolves the
/// IDs in every pass and writes the work file only then (Tor 2 R22-B-01).
pub fn relocation_due(work: &WorkFile, fresh: &BTreeMap<String, String>) -> bool {
    let stored = fresh
        .iter()
        .any(|(job_id, id)| work.lock_ids.get(job_id) != Some(id));
    let moved = matches!(work.state, WorkState::Active { .. })
        && work.pairs.iter().any(|pair| {
            fresh
                .get(&pair.job_id)
                .is_some_and(|id| *id != pair.lock_id)
        });
    stored || moved
}

/// The tick on the hub, under the store lock (C4 „Kennung der Marke“):
/// takes the freshly resolved lock IDs. While `Active`, a pair whose ID
/// changed gets the mark `hub` under the new ID and falls back to pending;
/// the old mark stays until the new one is confirmed.
pub fn relocate_locked(
    work: &mut WorkFile,
    fresh: &BTreeMap<String, String>,
    info: Option<&FreezeInfo>,
) -> Result<(), String> {
    for (job_id, id) in fresh {
        work.lock_ids.insert(job_id.clone(), id.clone());
    }
    let Some(info) = info else {
        return Ok(());
    };
    for pair in &mut work.pairs {
        let Some(id) = fresh.get(&pair.job_id) else {
            continue;
        };
        if *id == pair.lock_id {
            continue;
        }
        freeze_marks::set(id, HUB_REASON, info)
            .map_err(|error| format!("Einfrier-Marke: {error}"))?;
        move_pair(pair, id);
    }
    Ok(())
}

/// Tick and `cleanup` on the hub, under the store lock: removes marks
/// `hub` of the project when its state is neither `Active` nor
/// `Submitting` and the mark is older than [`HUB_MARK_GRACE`].
pub fn clear_stale_hub_marks_locked(work: &WorkFile) -> Result<usize, String> {
    let stale = stale_hub_marks(work)?;
    for id in &stale {
        freeze_marks::clear(id, HUB_REASON).map_err(|error| format!("Einfrier-Marke: {error}"))?;
    }
    Ok(stale.len())
}

/// The lock IDs of the project's pairs under which a mark `hub` lies
/// without a reason: the state is neither `Active` nor `Submitting` and
/// the mark is older than [`HUB_MARK_GRACE`]. Removes nothing (`status`
/// names them, C3 „Aufräumen“).
pub fn stale_hub_marks(work: &WorkFile) -> Result<Vec<String>, String> {
    if work.state.is_frozen() {
        return Ok(Vec::new());
    }
    let mut ids: Vec<&str> = work.lock_ids.values().map(String::as_str).collect();
    ids.extend(work.pairs.iter().map(|pair| pair.lock_id.as_str()));
    ids.sort_unstable();
    ids.dedup();
    let mut stale = Vec::new();
    for id in ids.into_iter().filter(|id| !id.is_empty()) {
        let marks =
            freeze_marks::reasons(id).map_err(|error| format!("Einfrier-Marke: {error}"))?;
        let old = marks
            .iter()
            .filter(|mark| mark.reason == HUB_REASON)
            .any(is_old);
        if old {
            stale.push(id.to_owned());
        }
    }
    Ok(stale)
}

/// Whether `mark` is older than [`HUB_MARK_GRACE`] or of unknown age.
fn is_old(mark: &FreezeMark) -> bool {
    let age = mark.modified.and_then(|time| time.elapsed().ok());
    age.is_none_or(|age| age >= HUB_MARK_GRACE)
}
