//! Shared trigger policy: endpoint directions, filters and durable wakeups.
use crate::bisync::{Direction, PairSide};
use crate::syncjobs::{FailureKind, JobState, PendingKind, PendingTrigger, SyncJob};
use crate::watch::{WatchEntry, WatchFilter};

pub(super) fn sides(job: &SyncJob) -> Vec<(PairSide, String)> {
    match job.direction {
        Direction::AtoB => vec![(PairSide::A, job.source.clone())],
        Direction::BtoA => vec![(PairSide::B, job.target.clone())],
        Direction::Both => vec![
            (PairSide::A, job.source.clone()),
            (PairSide::B, job.target.clone()),
        ],
    }
}

pub(super) fn filter(job: &SyncJob, fold_case: bool) -> Result<WatchFilter, String> {
    let mut builder = globset::GlobSetBuilder::new();
    for pattern in &job.ignore {
        builder.add(
            globset::GlobBuilder::new(pattern)
                .case_insensitive(fold_case)
                .build()
                .map_err(|error| error.to_string())?,
        );
    }
    let ignore = builder.build().map_err(|error| error.to_string())?;
    // The walk's `keep` and `fixed` rules (Project Sync, plan C3/M5): a
    // re-included folder below an excluded one still triggers a run.
    let keep = crate::bisync::KeepRules::compile(&job.keep, &job.fixed, fold_case)?;
    let hidden = job.include_hidden;
    Ok(WatchFilter::new(move |entry: &WatchEntry<'_>| {
        if entry.rel.split('/').any(|name| {
            crate::bisync::is_engine_name(name)
                || crate::vfs::is_staging_name(name)
                || (!hidden && name.starts_with('.'))
        }) {
            return false;
        }
        match &keep {
            // `false` for a folder stops watching below it: a folder the
            // walk enters is admitted.
            Some(rules) => !rules.skips(&ignore, entry.rel, entry.is_dir != Some(false)),
            None => !ignore.is_match(entry.rel) && !ignore.is_match(format!("{}/", entry.rel)),
        }
    }))
}

pub(super) fn persist(id: &str, kind: PendingKind, now: i64, volume: Option<String>) -> bool {
    match crate::syncjobs::update_job_state(id, |state| {
        merge(state, kind, now, volume);
    }) {
        Ok(_) => true,
        Err(error) => {
            super::state::log(&format!("trigger for '{id}' cannot be stored: {error}"));
            false
        }
    }
}

fn merge(state: &mut JobState, kind: PendingKind, now: i64, volume: Option<String>) {
    // Timer evaluation repeats while an admitted job is queued/running.
    // It is still the same occurrence, not a fresh change during the run.
    if kind == PendingKind::Other
        && state
            .pending_trigger
            .as_ref()
            .is_some_and(|pending| pending.kind == PendingKind::Other)
    {
        return;
    }
    // Even a stale/cancelling run may still own blocking I/O. Its
    // later completion must not consume events that arrived after start.
    let running = state.running.as_ref();
    let after_start = running.map_or(now, |mark| mark.started.saturating_add(1).max(now));
    let since = match &state.pending_trigger {
        Some(previous) if running.is_some_and(|mark| previous.since <= mark.started) => after_start,
        Some(previous) => previous.since.min(after_start),
        None => after_start,
    };
    // Keep the stronger kind while moving its generation beyond a run
    // already using it. Keeping only the old timestamp would lose changes.
    if let Some(previous) = state.pending_trigger.as_mut().filter(|pending| {
        pending.kind == PendingKind::Confirmed
            || (pending.kind == PendingKind::Verify
                && matches!(kind, PendingKind::Change | PendingKind::Other))
    }) {
        previous.since = since;
        return;
    }
    state.pending_trigger = Some(PendingTrigger {
        kind,
        since,
        volume,
    });
}

pub(super) fn persist_change(id: &str, now: i64) -> bool {
    persist(id, PendingKind::Change, now, None)
}

pub(super) fn host_cursor(job: &SyncJob) -> Option<String> {
    let mut cursors = Vec::new();
    for (side, endpoint) in sides(job) {
        let Some(root) = super::schedule::local_root(&endpoint) else {
            return None;
        };
        let cursor = crate::watch::host_cursor(&root)?;
        cursors.push((side.as_str(), endpoint, cursor));
    }
    serde_json::to_string(&cursors).ok()
}

/// Resolver still exposes text errors. Prefer conservative authentication
/// classification to avoid locking accounts; V-REMOTE owns typed resolution.
pub(super) fn connect_failure(message: &str) -> FailureKind {
    crate::syncjobs::classify_failure(message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_sync_task_realtime_filter_applies_keep_and_fixed() {
        let mut job = SyncJob::new("p".into(), "/work".into(), "/peer".into());
        job.ignore = vec!["**/node_modules".into(), "**/.claude/settings.json".into()];
        job.keep = vec!["!node_modules/pkg".into(), "!.claude/settings.json".into()];
        job.fixed = vec!["**/.claude/settings.json".into()];
        let filter = filter(&job, false).unwrap();
        let admits = |rel: &str, is_dir: Option<bool>| filter.admits(&WatchEntry { rel, is_dir });
        // The excluded folder stays watched, so its re-included part reports.
        assert!(admits("node_modules", Some(true)));
        for rel in ["node_modules/pkg", "node_modules/pkg/index.js", "src/a.rs"] {
            assert!(admits(rel, None), "{rel}");
        }
        assert!(admits("node_modules/pkg/index.js", Some(false)));
        for rel in [
            "node_modules/other",
            "node_modules/other/x.js",
            "node_modules/a.js",
        ] {
            assert!(!admits(rel, None), "{rel}");
        }
        assert!(!admits(".claude/settings.json", None));
        assert!(!admits(".claude/settings.json", Some(false)));
        assert!(admits(".claude/commands.md", Some(false)));
        // Without `keep` and `fixed` only the path itself counts, as before.
        job.keep.clear();
        job.fixed.clear();
        let plain = super::filter(&job, false).unwrap();
        assert!(!plain.admits(&WatchEntry {
            rel: "node_modules",
            is_dir: Some(true)
        }));
        assert!(plain.admits(&WatchEntry {
            rel: "node_modules/pkg/index.js",
            is_dir: None
        }));
    }

    #[test]
    fn review_task_one_way_watches_only_the_source_and_applies_job_filters() {
        let mut job = SyncJob::new("x".into(), "sftp://a/x".into(), "sftp://b/x".into());
        job.direction = Direction::AtoB;
        assert_eq!(sides(&job), vec![(PairSide::A, "sftp://a/x".into())]);
        job.include_hidden = true;
        job.ignore = vec!["Skip/**".into()];
        let filter = filter(&job, true).unwrap();
        for name in ["skip/a", ".se-versions/run/a", ".se-sync-replica"] {
            assert!(!filter.admits(&WatchEntry {
                rel: name,
                is_dir: None
            }));
        }
        assert!(filter.admits(&WatchEntry {
            rel: "node_modules/a",
            is_dir: None
        }));
        assert_eq!(connect_failure("Authentication failed"), FailureKind::Auth);
    }
    #[test]
    fn battery_task_host_cursor_of_a_job_moves_only_when_the_host_cursor_moves() {
        let root = std::env::temp_dir().join("battery-task-host-cursor");
        let endpoint = root.to_string_lossy().into_owned();
        let mut job = SyncJob::new("x".into(), endpoint.clone(), endpoint);
        job.direction = Direction::AtoB;
        let scope = super::super::schedule::local_root(&job.source).expect("local root");
        crate::watch::set_host_cursor(&scope, Some("partial:1:vol:1:10".into()));
        let first = host_cursor(&job).expect("cursor of a reported volume");
        // A probe that found nothing new hands over the same cursor.
        crate::watch::set_host_cursor(&scope, Some("partial:1:vol:1:10".into()));
        assert_eq!(host_cursor(&job), Some(first.clone()));
        // Only a moved host cursor shows up as a different value.
        crate::watch::set_host_cursor(&scope, Some("partial:2:vol:1:11".into()));
        assert_ne!(host_cursor(&job), Some(first));
        crate::watch::set_host_cursor(&scope, None);
        assert_eq!(host_cursor(&job), None);
    }

    #[test]
    fn review_task_pending_generation_moves_beyond_a_running_attempt() {
        let mut state = JobState {
            running: Some(crate::syncjobs::RunMark {
                runner: crate::syncjobs::Runner::Daemon,
                cause: crate::syncjobs::RunCause::Verify,
                started: 100,
                alive: 100,
                stalled_since: None,
            }),
            pending_trigger: Some(PendingTrigger {
                kind: PendingKind::Verify,
                since: 90,
                volume: None,
            }),
            ..JobState::default()
        };
        merge(&mut state, PendingKind::Change, 100, None);
        assert_eq!(
            state
                .pending_trigger
                .as_ref()
                .map(|pending| (pending.kind, pending.since)),
            Some((PendingKind::Verify, 101))
        );
        merge(&mut state, PendingKind::Change, 110, None);
        assert_eq!(
            state.pending_trigger.as_ref().map(|pending| pending.since),
            Some(101)
        );
        // Stale marks must be respected too: their I/O may still complete.
        merge(&mut state, PendingKind::Change, 1000, None);
        assert_eq!(
            state.pending_trigger.as_ref().map(|pending| pending.since),
            Some(101)
        );
        state.pending_trigger = None;
        merge(&mut state, PendingKind::Other, 100, None);
        merge(&mut state, PendingKind::Other, 110, None);
        assert_eq!(
            state.pending_trigger.as_ref().map(|pending| pending.since),
            Some(101)
        );
    }
}
