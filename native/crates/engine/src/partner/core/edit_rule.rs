//! Field rule R-SEC (plan C5, Tor 1 B-01): which right a counterpart device
//! needs on the other side of a setup to change it. Every field of
//! `SyncJob` belongs to exactly one group; the destructuring below makes a
//! new field a compile error until it is placed.
use super::types::{Rights, Side};
use crate::bisync::{ConflictMode, DeletePolicy, Direction};
use crate::syncjobs::SyncJob;

/// What an edit needs: the highest right and the field that needs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Requirement {
    pub rights: Rights,
    pub field: Option<&'static str>,
}

/// The run writes into side `other` (`writes_O`).
pub fn writes(job: &SyncJob, other: Side) -> bool {
    matches!(
        (job.direction, other),
        (Direction::Both, _) | (Direction::AtoB, Side::B) | (Direction::BtoA, Side::A)
    )
}

/// The run reads side `other` as a source (`reads_O`).
pub fn reads(job: &SyncJob, other: Side) -> bool {
    matches!(
        (job.direction, other),
        (Direction::Both, _) | (Direction::AtoB, Side::A) | (Direction::BtoA, Side::B)
    )
}

/// The run moves files away from side `other` (`moves_O`): one-way with
/// `other` as source and `move_files` (B1-29).
pub fn moves(job: &SyncJob, other: Side) -> bool {
    job.move_files
        && matches!(
            (job.direction, other),
            (Direction::AtoB, Side::A) | (Direction::BtoA, Side::B)
        )
}

/// C5: a counterpart may confirm a safety stop when the held deletions can
/// only hit its own side, or with the right to write the other side.
pub fn may_confirm(job: &SyncJob, other: Side, rights: Rights) -> bool {
    (!writes(job, other) && !moves(job, other)) || rights == Rights::Write
}

/// The right `new` needs over `cur` (both in the coordinator's view) for
/// the device whose other side is `other`. `Err` names a locked field.
pub fn required_rights(
    cur: &SyncJob,
    new: &SyncJob,
    other: Side,
) -> Result<Requirement, &'static str> {
    locked(cur, new)?;
    let mut need = Requirement {
        rights: Rights::None,
        field: None,
    };
    let mut raise = |rights: Rights, field: &'static str| {
        if rights > need.rights {
            need = Requirement {
                rights,
                field: Some(field),
            };
        }
    };
    if cur.direction != new.direction {
        if !writes(cur, other) && writes(new, other) {
            raise(Rights::Write, "direction");
        } else if !reads(cur, other) && reads(new, other) {
            raise(Rights::Read, "direction");
        }
    }
    if !moves(cur, other) && moves(new, other) {
        raise(Rights::Write, "move_files");
    }
    if writes(new, other) {
        if let Some(field) = weaker_protection(cur, new) {
            raise(Rights::Write, field);
        }
        if let Some(field) = selection_changed(cur, new) {
            raise(Rights::Write, field);
        }
    } else if reads(new, other) {
        if let Some(field) = selection_widened(cur, new) {
            raise(Rights::Read, field);
        }
    }
    Ok(need)
}

/// Group „gesperrt“: changed only on the coordinator.
fn locked(cur: &SyncJob, new: &SyncJob) -> Result<(), &'static str> {
    let SyncJob {
        id,
        name: _,
        source,
        target,
        direction: _,
        conflict: _,
        retain_days: _,
        interval_min: _,
        include_hidden: _,
        ignore: _,
        last_run,
        enabled,
        trigger: _,
        cal_time_min: _,
        cal_weekdays: _,
        cal_monthday: _,
        rt_debounce_secs: _,
        rt_max_latency_secs: _,
        rt_poll_secs: _,
        verify_interval_secs: _,
        verify_target_secs: _,
        connect_match,
        active_from_min: _,
        active_to_min: _,
        catch_up: _,
        delete_policy: _,
        move_files: _,
        compare: _,
        modify_window_sec: _,
        versioning_scheme: _,
        retain_count: _,
        use_recycle_bin: _,
        max_delete: _,
        max_delete_pct: _,
        max_delete_min: _,
        versions_location,
        cross_mounts,
        config_version,
        filter_min_size_kb: _,
        filter_max_size_kb: _,
        filter_max_age_days: _,
        filter_min_age_days: _,
        bwlimit_kbps: _,
        max_transfers: _,
        atomic_copy: _,
        verify: _,
        retries: _,
        retry_delay_secs: _,
        run_before,
        run_after,
        run_cleanup,
        kind,
        vault_site_a,
        vault_site_b,
        project,
        keep,
        fixed,
    } = cur;
    let checks: [(&'static str, bool); 18] = [
        ("id", *id == new.id),
        ("source", *source == new.source),
        ("target", *target == new.target),
        ("enabled", *enabled == new.enabled),
        ("last_run", *last_run == new.last_run),
        ("run_before", *run_before == new.run_before),
        ("run_after", *run_after == new.run_after),
        ("run_cleanup", *run_cleanup == new.run_cleanup),
        (
            "versions_location",
            *versions_location == new.versions_location,
        ),
        ("cross_mounts", *cross_mounts == new.cross_mounts),
        ("connect_match", *connect_match == new.connect_match),
        ("config_version", *config_version == new.config_version),
        ("kind", *kind == new.kind),
        ("vault_site_a", *vault_site_a == new.vault_site_a),
        ("vault_site_b", *vault_site_b == new.vault_site_b),
        ("project", *project == new.project),
        ("keep", *keep == new.keep),
        ("fixed", *fixed == new.fixed),
    ];
    match checks.iter().find(|(_, same)| !same) {
        Some((field, _)) => Err(field),
        None => Ok(()),
    }
}

/// 0 means „no limit“ (B1-29).
fn limit(value: u64) -> u64 {
    if value == 0 {
        u64::MAX
    } else {
        value
    }
}

fn delete_rank(policy: DeletePolicy) -> u8 {
    match policy {
        DeletePolicy::NoDelete => 0,
        DeletePolicy::Propagate => 1,
        DeletePolicy::Mirror => 2,
    }
}

/// Group „Schutz von O“: the first field changed in the unsafe direction.
fn weaker_protection(cur: &SyncJob, new: &SyncJob) -> Option<&'static str> {
    let overwrites = !matches!(
        new.conflict,
        ConflictMode::FileLevel | ConflictMode::KeepBoth
    );
    let checks: [(&'static str, bool); 13] = [
        ("conflict", new.conflict != cur.conflict && overwrites),
        (
            "delete_policy",
            delete_rank(new.delete_policy) > delete_rank(cur.delete_policy),
        ),
        (
            "versioning_scheme",
            new.versioning_scheme != cur.versioning_scheme,
        ),
        (
            "retain_days",
            limit(new.retain_days) < limit(cur.retain_days),
        ),
        (
            "retain_count",
            limit(new.retain_count) < limit(cur.retain_count),
        ),
        (
            "use_recycle_bin",
            cur.use_recycle_bin && !new.use_recycle_bin,
        ),
        ("max_delete", limit(new.max_delete) > limit(cur.max_delete)),
        (
            "max_delete_pct",
            limit(u64::from(new.max_delete_pct)) > limit(u64::from(cur.max_delete_pct)),
        ),
        ("max_delete_min", new.max_delete_min > cur.max_delete_min),
        ("atomic_copy", cur.atomic_copy && !new.atomic_copy),
        ("verify", cur.verify && !new.verify),
        ("compare", new.compare != cur.compare),
        (
            "modify_window_sec",
            new.modify_window_sec != cur.modify_window_sec,
        ),
    ];
    checks
        .iter()
        .find(|(_, unsafe_change)| *unsafe_change)
        .map(|(field, _)| *field)
}

/// Group „Auswahl“: any change.
fn selection_changed(cur: &SyncJob, new: &SyncJob) -> Option<&'static str> {
    let checks: [(&'static str, bool); 6] = [
        ("ignore", new.ignore != cur.ignore),
        ("include_hidden", new.include_hidden != cur.include_hidden),
        (
            "filter_min_size_kb",
            new.filter_min_size_kb != cur.filter_min_size_kb,
        ),
        (
            "filter_max_size_kb",
            new.filter_max_size_kb != cur.filter_max_size_kb,
        ),
        (
            "filter_max_age_days",
            new.filter_max_age_days != cur.filter_max_age_days,
        ),
        (
            "filter_min_age_days",
            new.filter_min_age_days != cur.filter_min_age_days,
        ),
    ];
    checks
        .iter()
        .find(|(_, changed)| *changed)
        .map(|(field, _)| *field)
}

/// Group „Auswahl“: a change that lets more files of O through.
fn selection_widened(cur: &SyncJob, new: &SyncJob) -> Option<&'static str> {
    let checks: [(&'static str, bool); 6] = [
        (
            "ignore",
            cur.ignore
                .iter()
                .any(|pattern| !new.ignore.contains(pattern)),
        ),
        ("include_hidden", !cur.include_hidden && new.include_hidden),
        (
            "filter_min_size_kb",
            new.filter_min_size_kb < cur.filter_min_size_kb,
        ),
        (
            "filter_max_size_kb",
            limit(new.filter_max_size_kb) > limit(cur.filter_max_size_kb),
        ),
        (
            "filter_max_age_days",
            limit(new.filter_max_age_days) > limit(cur.filter_max_age_days),
        ),
        (
            "filter_min_age_days",
            new.filter_min_age_days < cur.filter_min_age_days,
        ),
    ];
    checks
        .iter()
        .find(|(_, wider)| *wider)
        .map(|(field, _)| *field)
}
