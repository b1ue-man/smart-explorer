//! A scoped watchdog. Dropping the owner disconnects the channel and wakes
//! the waiter immediately, even when the requested deadline is days away.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;

pub(in crate::cli::mcp) struct Timer {
    stop: Option<mpsc::Sender<()>>,
    fired: Arc<AtomicBool>,
    worker: Option<std::thread::JoinHandle<()>>,
}

impl Timer {
    pub(in crate::cli::mcp) fn arm(
        id: &str,
        seconds: Option<u64>,
        cancel: impl FnOnce() + Send + 'static,
    ) -> Result<Self, String> {
        let fired = Arc::new(AtomicBool::new(false));
        let mut timer = Self {
            stop: None,
            worker: None,
            fired: fired.clone(),
        };
        if let Some(seconds) = seconds {
            let (tx, rx) = mpsc::channel();
            timer.stop = Some(tx);
            timer.worker = Some(
                std::thread::Builder::new()
                    .name(format!("se-mcp-{id}-timeout"))
                    .spawn(move || {
                        if matches!(
                            rx.recv_timeout(Duration::from_secs(seconds)),
                            Err(mpsc::RecvTimeoutError::Timeout)
                        ) {
                            fired.store(true, Ordering::SeqCst);
                            cancel();
                        }
                    })
                    .map_err(|error| format!("cannot start the timeout timer: {error}"))?,
            );
        }
        Ok(timer)
    }

    pub(in crate::cli::mcp) fn stop(&mut self) -> bool {
        self.stop.take();
        if let Some(worker) = self.worker.take() {
            if worker.join().is_err() {
                eprintln!("se mcp: timeout callback panicked");
            }
        }
        self.fired.load(Ordering::SeqCst)
    }
}

impl Drop for Timer {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn m8_timer_disarms_on_completion_and_cancels_once_on_timeout() {
        let (tx, rx) = mpsc::channel();
        let other = tx.clone();
        let mut timer =
            Timer::arm("complete", Some(86400), move || other.send(()).unwrap()).unwrap();
        assert!(!timer.stop());
        assert!(rx.try_recv().is_err());
        let mut timer = Timer::arm("expired", Some(0), move || tx.send(()).unwrap()).unwrap();
        rx.recv().unwrap();
        assert!(timer.stop());
        assert!(rx.recv().is_err());
    }
}
