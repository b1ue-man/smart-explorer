//! Unified async BLE Fast Initiation advertiser coordinating graceful degradation
//! and stop-before-restart mode transitions (`Silent` <-> `Notify`).

use crate::quickshare::core::types::{QsBleMode, QsBleStatus};

use super::super::ble_platform::PlatformBleHandle;

pub struct BleAdvertiser {
    active: Option<(QsBleMode, PlatformBleHandle)>,
    status: QsBleStatus,
    retry: Option<std::time::Instant>,
}

impl Default for BleAdvertiser {
    fn default() -> Self {
        Self::new()
    }
}

impl BleAdvertiser {
    pub fn new() -> Self {
        Self {
            active: None,
            status: QsBleStatus::Inactive,
            retry: None,
        }
    }

    pub fn status(&self) -> QsBleStatus {
        self.status.clone()
    }

    pub(super) fn needs_reconcile(&self) -> bool {
        self.active.as_ref().is_some_and(|(_, handle)| handle.released())
            || self.retry.is_some_and(|at| std::time::Instant::now() >= at)
    }

    fn unavailable(&mut self, reason: String, retry: bool) {
        self.status = QsBleStatus::Unavailable { reason };
        self.retry = retry.then(|| std::time::Instant::now() + std::time::Duration::from_secs(5));
    }

    /// Transitions to `desired` mode (`None` = stopped). Always stops and
    /// unregisters any running advertisement BEFORE starting a new one (`B5`).
    pub async fn set_mode(&mut self, desired: Option<QsBleMode>) {
        if let Some((current, handle)) = &self.active {
            if desired == Some(*current) && !handle.released() {
                return;
            }
        }
        if let Some((_, handle)) = self.active.take() {
            let released = handle.released();
            if let Err(reason) = handle.stop_checked().await {
                self.unavailable(reason, desired.is_some());
                return;
            }
            if released && desired.is_some() {
                self.unavailable("BLE-Ankündigung vom System beendet".into(), true);
                return;
            }
        }
        if desired.is_some() && self.retry.is_some_and(|at| std::time::Instant::now() < at) {
            return;
        }
        self.retry = None;
        match desired {
            None => {
                self.status = QsBleStatus::Inactive;
            }
            Some(mode) => match PlatformBleHandle::start(mode).await {
                Ok(handle) => {
                    self.active = Some((mode, handle));
                    self.status = QsBleStatus::Active { mode };
                }
                Err(reason) => {
                    self.unavailable(reason, true);
                }
            },
        }
    }

    pub async fn stop(&mut self) {
        self.set_mode(None).await;
    }
}
