//! A port has at most one submitted command. Waiting jobs can cancel
//! without touching the port, including while its policy lock is held.
use super::{Arc, Condvar, Job, JobControl, Mutex};

#[derive(Default)]
pub(in crate::cli::mcp) struct Admission {
    busy: Mutex<bool>,
    changed: Condvar,
}

pub(super) struct Turn<'a>(&'a Admission);

impl Admission {
    pub(super) fn acquire(self: &Arc<Self>, job: &Job) -> Option<Turn<'_>> {
        job.set_control(self.clone());
        let busy = self.busy.lock().unwrap_or_else(|e| e.into_inner());
        let mut busy = self
            .changed
            .wait_while(busy, |busy| *busy && !job.cancel_requested())
            .unwrap_or_else(|e| e.into_inner());
        if job.cancel_requested() {
            return None;
        }
        *busy = true;
        Some(Turn(self))
    }
}

impl JobControl for Admission {
    fn cancel(&self) {
        let _busy = self.busy.lock().unwrap_or_else(|e| e.into_inner());
        self.changed.notify_all();
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        *self.0.busy.lock().unwrap_or_else(|e| e.into_inner()) = false;
        self.0.changed.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::mcp::jobs::{JobKind, JobRegistry};

    #[test]
    fn m8_cancel_waiter_does_not_take_active_turn() {
        let dir = tempfile::tempdir().unwrap();
        let jobs = JobRegistry::new(dir.path());
        let make = || jobs.create(JobKind::Exec, "session".into(), &[]).unwrap();
        let gate = Arc::new(Admission::default());
        let active = make();
        let turn = gate.acquire(&active).unwrap();
        let queued = make();
        queued.cancel();
        assert!(gate.acquire(&queued).is_none());
        assert!(!active.cancel_requested());
        drop(turn);
        assert!(gate.acquire(&make()).is_some());
    }
}
