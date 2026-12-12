//! The view of a setup from its other device (plan C3, V6 „auf der anderen
//! seite invertiert“): the own side becomes A. `invert` and `invert_status`
//! are involutions (P-01). The status a coordinator announces carries
//! counts, kinds and the stop as `BlockKind`, never its notes (Tor 1 R2
//! B-07).
use super::types::{PartnerStatus, Side};
use crate::bisync::{ConflictMode, Direction};
use crate::syncjobs::{FailureKind, JobState, SyncJob};

/// `job` with its sides swapped: `AtoB`↔`BtoA`, `SourceWins`↔`DestWins`
/// and the vault sites; every other field unchanged (B1-18).
pub fn invert(job: &SyncJob) -> SyncJob {
    let mut out = job.clone();
    std::mem::swap(&mut out.source, &mut out.target);
    std::mem::swap(&mut out.vault_site_a, &mut out.vault_site_b);
    out.direction = match job.direction {
        Direction::AtoB => Direction::BtoA,
        Direction::BtoA => Direction::AtoB,
        Direction::Both => Direction::Both,
    };
    out.conflict = match job.conflict {
        ConflictMode::SourceWins => ConflictMode::DestWins,
        ConflictMode::DestWins => ConflictMode::SourceWins,
        other => other,
    };
    out
}

/// `job` as the device of `own_side` sees it; applied to that view it
/// returns the coordinator's view again.
pub fn view_from(job: &SyncJob, own_side: Side) -> SyncJob {
    match own_side {
        Side::A => job.clone(),
        Side::B => invert(job),
    }
}

/// `status` with the file counts of both directions swapped.
pub fn invert_status(status: &PartnerStatus) -> PartnerStatus {
    let mut out = status.clone();
    std::mem::swap(&mut out.last_to_own, &mut out.last_to_other);
    out
}

/// The counts of the last run for the device of `own_side`: files brought
/// to its side and to the other side (`JobResult::a_to_b` copies into B).
pub fn counts_for(a_to_b: u64, b_to_a: u64, own_side: Side) -> (u64, u64) {
    match own_side {
        Side::A => (b_to_a, a_to_b),
        Side::B => (a_to_b, b_to_a),
    }
}

/// The status the coordinator announces to the device of `own_side` (C3):
/// counts of the last run, the `FailureKind` name of the latest failure and
/// an unconfirmed stop as `BlockKind` in the coordinator's view. A stop the
/// user already confirmed waits for the next run and needs no second
/// confirmation, so it is not announced.
pub fn announced_status(
    job: &SyncJob,
    state: &JobState,
    running: bool,
    own_side: Side,
) -> PartnerStatus {
    let last = state.last_result.clone().unwrap_or_default();
    let (last_to_own, last_to_other) = counts_for(last.a_to_b, last.b_to_a, own_side);
    PartnerStatus {
        enabled: job.enabled,
        last_run: job.last_run,
        running,
        blocked: state
            .blocked
            .as_ref()
            .filter(|blocked| !blocked.confirmed)
            .map(|blocked| block_value(&blocked.kind)),
        last_when: last.when,
        last_errors: last.errors,
        last_conflicts: last.conflicts,
        last_deleted: last.deleted,
        last_failure: state
            .last_error
            .as_ref()
            .map(|error| failure_name(error.kind).to_string()),
        last_to_own,
        last_to_other,
    }
}

/// The `serde` name of a failure kind (`job_state.rs`, `snake_case`).
pub fn failure_name(kind: FailureKind) -> &'static str {
    match kind {
        FailureKind::Config => "config",
        FailureKind::Unreachable => "unreachable",
        FailureKind::Auth => "auth",
        FailureKind::Access => "access",
        FailureKind::Hook => "hook",
        FailureKind::Run => "run",
        FailureKind::TargetFull => "target_full",
        FailureKind::Internal => "internal",
        FailureKind::Other => "other",
    }
}

/// `BlockKind` as JSON. Its derived form has only strings and numbers, so
/// serializing it cannot fail; `Null` would only follow a broken derive.
fn block_value(kind: &crate::syncjobs::BlockKind) -> serde_json::Value {
    serde_json::to_value(kind).unwrap_or(serde_json::Value::Null)
}

/// The stop as the device of `own_side` shows it (UA-13): a `side` field
/// names the side in that device's view. A confirmation sends the
/// coordinator's form unchanged.
pub fn block_for_display(kind: &serde_json::Value, own_side: Side) -> serde_json::Value {
    let mut out = kind.clone();
    if own_side == Side::B {
        if let Some(side) = out.get_mut("side") {
            *side = match side.as_str() {
                Some("a") => "b".into(),
                Some("b") => "a".into(),
                _ => side.clone(),
            };
        }
    }
    out
}
