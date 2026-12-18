//! Unified async BLE Fast Initiation advertiser coordinating graceful degradation
//! and stop-before-restart mode transitions (`Silent` <-> `Notify`).

use crate::quickshare::core::types::{QsBleMode, QsBleStatus};

use super::super::ble_platform::PlatformBleHandle;

pub struct BleAdvertiser {
    active: Option<(QsBleMode, PlatformBleHandle)>,
    status: QsBleStatus,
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
        }
    }

    pub fn status(&self) -> QsBleStatus {
        self.status.clone()
    }

    /// Transitions to `desired` mode (`None` = stopped). Always stops and
    /// unregisters any running advertisement BEFORE starting a new one (`B5`).
    pub async fn set_mode(&mut self, desired: Option<QsBleMode>) {
        if let Some((current, _)) = &self.active {
            if desired == Some(*current) {
                return;
            }
        }
        if let Some((_, handle)) = self.active.take() {
            handle.stop().await;
        }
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
                    self.status = QsBleStatus::Unavailable { reason };
                }
            },
        }
    }

    pub async fn stop(&mut self) {
        self.set_mode(None).await;
    }
}
