//! The daemon's and the terminal worker's part of automatic updates (plan
//! docs/plaene/2026-12-03-automatische-updates, E1/E3): each tick asks whether
//! an automatic update is due. With no sync job and no exec job running here,
//! the started `se update --background --apply` may install at once.
use super::ipc_host::ShareHost;
use super::job_supervisor::JobSupervisor;
use crate::updater::auto::{spawn_if_due, AutoTrigger};

pub(super) fn tick(supervisor: &JobSupervisor, host: &ShareHost) {
    spawn_if_due(trigger(supervisor, host));
}

fn trigger(supervisor: &JobSupervisor, host: &ShareHost) -> AutoTrigger {
    let exec = super::exec_state::snapshot(host);
    idle_trigger(
        supervisor.active_ids().is_empty(),
        exec.outgoing_active.is_empty() && exec.incoming_active.is_empty(),
    )
}

/// Idle only without a running sync job and without a running exec job.
pub(super) fn idle_trigger(no_sync_job: bool, no_exec_job: bool) -> AutoTrigger {
    if no_sync_job && no_exec_job {
        AutoTrigger::IdleWorker
    } else {
        AutoTrigger::Observer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plan 2026-12-03, E3: the worker lets an update install only while it
    /// runs no sync job and no exec job.
    #[test]
    fn auto_update_task_worker_is_idle_only_without_sync_and_exec_jobs() {
        assert_eq!(idle_trigger(true, true), AutoTrigger::IdleWorker);
        assert_eq!(idle_trigger(false, true), AutoTrigger::Observer);
        assert_eq!(idle_trigger(true, false), AutoTrigger::Observer);
        assert_eq!(idle_trigger(false, false), AutoTrigger::Observer);
    }
}
