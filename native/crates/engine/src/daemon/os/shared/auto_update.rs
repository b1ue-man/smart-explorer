//! The daemon's and the terminal worker's part of automatic updates (plan
//! docs/plaene/2026-12-03-automatische-updates, E1/E3): each tick asks whether
//! an automatic update is due. While nothing runs here, the started
//! `se update --background --apply` may install at once.
use super::ipc_host::ShareHost;
use super::job_supervisor::JobSupervisor;
use crate::updater::auto::{spawn_if_due, AutoTrigger};

/// The work of this worker that an update would end.
#[derive(Clone, Copy, Default)]
pub(super) struct Activity {
    pub(super) sync_jobs: bool,
    pub(super) exec_jobs: bool,
    pub(super) screen_sessions: bool,
    pub(super) transfers: bool,
    /// The project run thread executes a request (Project Sync C9, B4-11).
    pub(super) project_runs: bool,
}

impl Activity {
    /// Idle only without a running sync job, exec job, screen session and
    /// transfer job.
    pub(super) fn trigger(self) -> AutoTrigger {
        if self.sync_jobs
            || self.exec_jobs
            || self.screen_sessions
            || self.transfers
            || self.project_runs
        {
            AutoTrigger::Observer
        } else {
            AutoTrigger::IdleWorker
        }
    }
}

pub(super) fn tick(supervisor: &JobSupervisor, host: &ShareHost) {
    // The checks below cost an exec snapshot and a screen registry read; ask
    // only when an automatic run could start at all.
    if !crate::updater::auto::may_run_now() {
        return;
    }
    let exec = super::exec_state::snapshot(host);
    let activity = Activity {
        sync_jobs: !supervisor.active_ids().is_empty(),
        exec_jobs: !exec.outgoing_active.is_empty() || !exec.incoming_active.is_empty(),
        screen_sessions: host.screen_sessions_running(),
        transfers: super::transfer_job_ipc::transfers_running(),
        project_runs: super::project_tick::runs_active(),
    };
    spawn_if_due(activity.trigger());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plan 2026-12-03, E3: the worker lets an update install only while it
    /// runs no sync job, exec job, screen session or transfer job.
    #[test]
    fn auto_update_task_worker_is_idle_only_without_running_work() {
        assert_eq!(Activity::default().trigger(), AutoTrigger::IdleWorker);
        let busy = [
            Activity {
                sync_jobs: true,
                ..Activity::default()
            },
            Activity {
                exec_jobs: true,
                ..Activity::default()
            },
            Activity {
                screen_sessions: true,
                ..Activity::default()
            },
            Activity {
                transfers: true,
                ..Activity::default()
            },
            Activity {
                project_runs: true,
                ..Activity::default()
            },
        ];
        for activity in busy {
            assert_eq!(activity.trigger(), AutoTrigger::Observer);
        }
    }
}
