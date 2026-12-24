//! Own the GUI's repeated RDP drain, including its thread's actual completion.
//! eframe 0.29.1 can veto Close only in update; on_exit is the final join fallback.
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, PoisonError,
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

use eframe::egui;

pub(in crate::app) const RDP_EXIT_TIMEOUT: Duration = Duration::from_secs(10);
const RDP_FINISH_TIMEOUT: Duration = Duration::from_secs(5);
const RETRY: Duration = Duration::from_millis(250);
const CANCEL_POLL_SLICE: Duration = Duration::from_millis(25);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WorkerOutcome {
    Running,
    Completed,
    TimedOut,
    Aborted,
}

pub(super) struct RdpExitGate {
    started: bool,
    complete: bool,
    timed_out: bool,
    force_bypassed: bool,
    worker: Option<JoinHandle<()>>,
    outcome: Arc<Mutex<WorkerOutcome>>,
    error: Arc<Mutex<Option<String>>>,
    cancel: Arc<AtomicBool>,
    retry_at: Option<Instant>,
}

impl Default for RdpExitGate {
    fn default() -> Self {
        Self {
            started: false,
            complete: false,
            timed_out: false,
            force_bypassed: false,
            worker: None,
            outcome: Arc::new(Mutex::new(WorkerOutcome::Running)),
            error: Arc::new(Mutex::new(None)),
            cancel: Arc::new(AtomicBool::new(false)),
            retry_at: None,
        }
    }
}

impl RdpExitGate {
    pub(super) fn error(&self) -> Option<String> {
        self.error
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(super) fn timed_out(&self) -> bool {
        self.timed_out
    }

    pub(super) fn is_force_bypassed(&self) -> bool {
        self.force_bypassed
    }

    /// Start another bounded 10-second drain window after a timeout.
    pub(super) fn wait_again(&mut self) {
        self.timed_out = false;
        self.retry_at = None;
        self.cancel = Arc::new(AtomicBool::new(false));
        *self.outcome.lock().unwrap_or_else(PoisonError::into_inner) = WorkerOutcome::Running;
    }

    /// Abort the active wait and reopen RDP admission so the window stays open.
    pub(super) fn abort_wait(&mut self) {
        self.stop_worker_bounded(RDP_FINISH_TIMEOUT);
        let _ = crate::rdp::resume_owned_sessions();
        *self = Self::default();
    }

    /// Proceed with shutdown after an explicit user override or `ExitIntent::Stop` timeout.
    pub(super) fn force_bypass(&mut self) {
        self.stop_worker_bounded(RDP_FINISH_TIMEOUT);
        let detail = self
            .error()
            .unwrap_or_else(|| "Zeitüberschreitung beim Schließen der RDP-Sitzungen.".into());
        crate::daemon::log_worker(&format!("rdp-exit: bypassing after timeout ({detail})"));
        self.timed_out = false;
        self.complete = true;
        self.force_bypassed = true;
    }

    /// Poll on subsequent frames. A slow daemon close never runs on the UI
    /// thread; the handle stays in App until its loop and destructors end.
    pub(super) fn poll(&mut self, ctx: &egui::Context) -> bool {
        let wake = ctx.clone();
        let ready = self.poll_with(
            RDP_EXIT_TIMEOUT,
            RETRY,
            crate::rdp::begin_owned_shutdown,
            crate::rdp::shutdown_owned_sessions,
            move || wake.request_repaint(),
        );
        if !ready && !self.timed_out {
            ctx.request_repaint_after(RETRY);
        }
        ready
    }

    fn poll_with<Begin, Shutdown, Wake>(
        &mut self,
        timeout: Duration,
        retry: Duration,
        begin_shutdown: Begin,
        shutdown_fn: Shutdown,
        wake: Wake,
    ) -> bool
    where
        Begin: FnOnce() -> bool,
        Shutdown: Fn() -> Result<(), String> + Send + 'static,
        Wake: Fn() + Send + Clone + 'static,
    {
        if self.complete {
            return true;
        }
        self.started = true;
        if self
            .worker
            .as_ref()
            .is_some_and(|worker| !worker.is_finished())
        {
            return false;
        }
        if let Some(worker) = self.worker.take() {
            if worker.join().is_ok() {
                let outcome = *self.outcome.lock().unwrap_or_else(PoisonError::into_inner);
                match outcome {
                    WorkerOutcome::Completed => {
                        self.complete = true;
                        self.timed_out = false;
                        return true;
                    }
                    WorkerOutcome::TimedOut => {
                        self.timed_out = true;
                        return false;
                    }
                    WorkerOutcome::Aborted | WorkerOutcome::Running => {
                        return false;
                    }
                }
            }
            self.set_error(
                "Der RDP-Abschluss wurde unerwartet unterbrochen und wird erneut versucht.".into(),
            );
        }
        if self.timed_out {
            return false;
        }
        if self.retry_at.is_some_and(|at| Instant::now() < at) {
            return false;
        }
        if !begin_shutdown() {
            self.complete = true;
            return true;
        }
        self.cancel = Arc::new(AtomicBool::new(false));
        *self.outcome.lock().unwrap_or_else(PoisonError::into_inner) = WorkerOutcome::Running;
        let error = self.error.clone();
        let outcome = self.outcome.clone();
        let cancel = self.cancel.clone();
        match std::thread::Builder::new()
            .name("rdp-gui-exit".into())
            .spawn(move || {
                let deadline = Instant::now() + timeout;
                loop {
                    if cancel.load(Ordering::Acquire) {
                        *outcome.lock().unwrap_or_else(PoisonError::into_inner) =
                            WorkerOutcome::Aborted;
                        wake();
                        return;
                    }
                    match shutdown_fn() {
                        Ok(()) => {
                            *outcome.lock().unwrap_or_else(PoisonError::into_inner) =
                                WorkerOutcome::Completed;
                            wake();
                            return;
                        }
                        Err(message) => {
                            let now = Instant::now();
                            if now >= deadline {
                                let timeout_msg = format!(
                                    "Zeitüberschreitung beim Schließen der RDP-Sitzungen: {message}"
                                );
                                *error.lock().unwrap_or_else(PoisonError::into_inner) =
                                    Some(timeout_msg);
                                *outcome.lock().unwrap_or_else(PoisonError::into_inner) =
                                    WorkerOutcome::TimedOut;
                                wake();
                                return;
                            }
                            let mut current =
                                error.lock().unwrap_or_else(PoisonError::into_inner);
                            if current.as_ref() != Some(&message) {
                                *current = Some(message);
                                wake();
                            }
                            drop(current);
                            sleep_until_or_cancel(
                                (now + retry).min(deadline),
                                &cancel,
                            );
                        }
                    }
                }
            }) {
            Ok(worker) => {
                self.worker = Some(worker);
                self.retry_at = None;
            }
            Err(error) => {
                self.set_error(format!(
                    "Der RDP-Abschluss konnte noch nicht starten: {error}. Der Start wird erneut versucht."
                ));
                self.retry_at = Some(Instant::now() + retry);
            }
        }
        false
    }

    fn set_error(&self, message: String) {
        *self.error.lock().unwrap_or_else(PoisonError::into_inner) = Some(message);
    }

    fn stop_worker_bounded(&mut self, grace: Duration) {
        self.cancel.store(true, Ordering::Release);
        let Some(worker) = self.worker.take() else {
            return;
        };
        let deadline = Instant::now() + grace;
        while !worker.is_finished() && Instant::now() < deadline {
            std::thread::sleep(CANCEL_POLL_SLICE);
        }
        if worker.is_finished() {
            let _ = worker.join();
        } else {
            crate::daemon::log_worker(
                "rdp-exit: worker still blocked in IPC after cancel grace; detaching on shutdown",
            );
        }
    }

    /// Only a completed drain can reopen admission after a cancelled exit or
    /// failed update/recovery preflight. Keep this owner while draining.
    pub(super) fn resume(&mut self, ctx: &egui::Context) -> Result<(), String> {
        if !self.started {
            return Ok(());
        }
        if self.timed_out {
            self.abort_wait();
            return Ok(());
        }
        if !self.poll(ctx) {
            return Ok(());
        }
        crate::rdp::resume_owned_sessions()?;
        *self = Self::default();
        Ok(())
    }

    pub(super) fn finish(&mut self) {
        self.finish_with(RDP_FINISH_TIMEOUT, RETRY, crate::rdp::shutdown_owned_sessions);
    }

    fn finish_with<Shutdown>(&mut self, timeout: Duration, retry: Duration, shutdown_fn: Shutdown)
    where
        Shutdown: Fn() -> Result<(), String>,
    {
        if self.complete {
            return;
        }
        if let Some(worker) = self.worker.take() {
            let wait_deadline = Instant::now() + timeout;
            while !worker.is_finished() && Instant::now() < wait_deadline {
                std::thread::sleep(CANCEL_POLL_SLICE);
            }
            if !worker.is_finished() {
                self.cancel.store(true, Ordering::Release);
                let cancel_deadline = Instant::now() + Duration::from_secs(1);
                while !worker.is_finished() && Instant::now() < cancel_deadline {
                    std::thread::sleep(CANCEL_POLL_SLICE);
                }
            }
            if worker.is_finished() {
                if worker.join().is_ok()
                    && *self.outcome.lock().unwrap_or_else(PoisonError::into_inner)
                        == WorkerOutcome::Completed
                {
                    self.complete = true;
                    return;
                }
            } else {
                crate::daemon::log_worker(
                    "rdp-exit: worker exceeded final join deadline; continuing bounded teardown",
                );
                self.complete = true;
                self.force_bypassed = true;
                return;
            }
        }
        let deadline = Instant::now()
            + if self.timed_out {
                Duration::ZERO
            } else {
                timeout
            };
        let mut last_error = None;
        loop {
            match shutdown_fn() {
                Ok(()) => {
                    self.complete = true;
                    return;
                }
                Err(error) => {
                    if last_error.as_ref() != Some(&error) {
                        eprintln!("Smart Explorer: RDP-Abschluss steht noch aus: {error}");
                        last_error = Some(error.clone());
                    }
                    let now = Instant::now();
                    if now >= deadline {
                        crate::daemon::log_worker(&format!(
                            "rdp-exit: final shutdown timed out: {error}"
                        ));
                        eprintln!(
                            "Smart Explorer: RDP-Abschluss nach Zeitüberschreitung beendet: {error}"
                        );
                        self.complete = true;
                        self.force_bypassed = true;
                        return;
                    }
                    std::thread::sleep(retry.min(deadline.saturating_duration_since(now)));
                }
            }
        }
    }
}

fn sleep_until_or_cancel(until: Instant, cancel: &AtomicBool) {
    loop {
        if cancel.load(Ordering::Acquire) {
            return;
        }
        let now = Instant::now();
        if now >= until {
            return;
        }
        std::thread::sleep((until - now).min(CANCEL_POLL_SLICE));
    }
}

impl Drop for RdpExitGate {
    fn drop(&mut self) {
        if self.started && !self.complete {
            self.finish();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn rdp_exit_gate_times_out_and_finish_terminates_without_infinite_loop() {
        let mut gate = RdpExitGate::default();
        let attempts = Arc::new(AtomicUsize::new(0));
        let attempts_worker = attempts.clone();

        let ready = gate.poll_with(
            Duration::from_millis(60),
            Duration::from_millis(15),
            || true,
            move || {
                attempts_worker.fetch_add(1, Ordering::Relaxed);
                Err("daemon antwortet nicht".to_string())
            },
            || {},
        );
        assert!(!ready);

        let wait_deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < wait_deadline {
            let done = gate.poll_with(
                Duration::from_millis(60),
                Duration::from_millis(15),
                || true,
                || Err("daemon antwortet nicht".to_string()),
                || {},
            );
            assert!(!done);
            if gate.timed_out() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(gate.timed_out());
        assert!(attempts.load(Ordering::Relaxed) >= 1);
        assert!(gate
            .error()
            .as_deref()
            .is_some_and(|msg| msg.contains("Zeitüberschreitung")));

        let start_finish = Instant::now();
        gate.finish_with(
            Duration::from_millis(40),
            Duration::from_millis(10),
            || Err("daemon antwortet weiterhin nicht".to_string()),
        );
        assert!(start_finish.elapsed() < Duration::from_secs(1));
        assert!(gate.is_force_bypassed());
    }

    #[test]
    fn rdp_exit_gate_cancel_stops_worker_and_wait_again_allows_completion() {
        let mut gate = RdpExitGate::default();
        let fail = Arc::new(AtomicBool::new(true));
        let fail_worker = fail.clone();
        assert!(!gate.poll_with(
            Duration::from_secs(5),
            Duration::from_millis(20),
            || true,
            move || {
                if fail_worker.load(Ordering::Acquire) {
                    Err("noch aktiv".into())
                } else {
                    Ok(())
                }
            },
            || {},
        ));
        gate.stop_worker_bounded(Duration::from_secs(1));
        assert!(gate.worker.is_none());

        gate.timed_out = true;
        gate.wait_again();
        assert!(!gate.timed_out());
        fail.store(false, Ordering::Release);
        let fail_retry = fail.clone();
        assert!(!gate.poll_with(
            Duration::from_millis(200),
            Duration::from_millis(10),
            || true,
            move || {
                if fail_retry.load(Ordering::Acquire) {
                    Err("noch aktiv".into())
                } else {
                    Ok(())
                }
            },
            || {},
        ));
        let deadline = Instant::now() + Duration::from_secs(1);
        let mut completed = false;
        while Instant::now() < deadline {
            if gate.poll_with(
                Duration::from_millis(200),
                Duration::from_millis(10),
                || true,
                || Ok(()),
                || {},
            ) {
                completed = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(completed);
    }
}
