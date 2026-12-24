use super::*;

const FINISH_EXIT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

impl App {
    /// eframe's final callback cannot veto shutdown. The regular frame gate
    /// keeps the window responsive; this fallback still retains every owner if
    /// a platform close bypasses that gate. Bounded so process exit and
    /// auto-update shutdown always terminate within the 30-second budget.
    pub(in crate::app) fn finish_exit(&mut self) {
        self.sync_exit_gate.finish_rdp();
        let deadline = std::time::Instant::now() + FINISH_EXIT_TIMEOUT;
        let mut last_error = None;
        loop {
            match self.prepare_for_exit(false) {
                Ok(()) => return,
                Err(error) => {
                    if last_error.as_ref() != Some(&error) {
                        eprintln!("Smart Explorer: Beenden wartet auf laufende Arbeit: {error}");
                        last_error = Some(error.clone());
                    }
                    if std::time::Instant::now() >= deadline {
                        crate::daemon::log_worker(&format!(
                            "shutdown: finish_exit deadline reached; preserving session recovery ({error})"
                        ));
                        eprintln!(
                            "Smart Explorer: Beenden nach Zeitüberschreitung abgeschlossen ({error})"
                        );
                        self.prepare_for_exit_after_timeout();
                        return;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
            }
        }
    }

    pub(in crate::app) fn prepare_for_update_apply(&mut self) -> Result<(), String> {
        self.prepare_for_exit(true)
    }

    pub(in crate::app) fn prepare_for_exit(
        &mut self,
        require_recovery: bool,
    ) -> Result<(), String> {
        if self.shutdown_prepared {
            return Ok(());
        }
        self.drain_desktop_sync_workers();
        if self.desktop_sync_active() {
            self.cancel_desktop_sync();
            return Err(
                "Synchronisierung wird noch beendet. Das Fenster bleibt bis zum Abschluss offen."
                    .into(),
            );
        }

        let transfer_worker_active = self.transfer_center.lane.workers_unfinished();
        if let Err(error) = crate::rdp::shutdown_owned_sessions() {
            if !self.sync_exit_gate.rdp_force_bypassed() {
                return Err(error);
            }
            crate::daemon::log_worker(&format!(
                "shutdown: continuing after RDP timeout override ({error})"
            ));
        }
        self.finalize_exit_resources(require_recovery, transfer_worker_active, false)
    }

    fn prepare_for_exit_after_timeout(&mut self) {
        if self.shutdown_prepared {
            return;
        }
        self.cancel_desktop_sync();
        let transfer_worker_active = self.transfer_center.lane.workers_unfinished();
        let _ = self.finalize_exit_resources(false, transfer_worker_active, true);
    }

    fn finalize_exit_resources(
        &mut self,
        require_recovery: bool,
        transfer_worker_active: bool,
        keep_temp_for_unfinished_sync: bool,
    ) -> Result<(), String> {
        let must_keep_session_temp = keep_temp_for_unfinished_sync
            || transfer_worker_active
            || !self.transfer_center.is_idle()
            || !self.file_open_rx.is_empty()
            || !self.edit_save_rx.is_empty()
            || self.clip_download_rx.is_some()
            || !self.remote_edits.is_empty();
        if let Err(error) = sync_recovery_manifest(&self.remote_edits) {
            if require_recovery && !self.remote_edits.is_empty() {
                return Err(error.to_string());
            }
            eprintln!("Smart Explorer could not synchronize session recovery files: {error}");
        }

        if let Some(handle) = self.scan_handle.take() {
            handle
                .cancel
                .store(true, std::sync::atomic::Ordering::Relaxed);
        }
        for tab in &mut self.tabs {
            if let Some(handle) = tab.scan_handle.take() {
                handle
                    .cancel
                    .store(true, std::sync::atomic::Ordering::Relaxed);
            }
        }
        self.transfer_center.shutdown();
        self.cancel_clipboard_preparation();

        let index_worker_active = self.index_building;
        if let Some(cancel) = self.index_cancel.take() {
            cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        self.index_rx = None;
        self.index_building = false;
        self.folder_search_rx = None;
        if let Some(cancel) = self.clip_key_cancel.take() {
            cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        if let Some(cancel) = self.sync_cancel.take() {
            cancel.store(true, std::sync::atomic::Ordering::Release);
        }
        if let Some(cancel) = self.bisync_cancel.take() {
            cancel.store(true, std::sync::atomic::Ordering::Release);
        }
        if let Some(cancel) = self.preview_cancel.take() {
            cancel.store(true, std::sync::atomic::Ordering::Release);
        }
        drop(self.conflict_resolution.take());
        self.conflict_bulk = None;
        self.shutdown_delete_worker();
        self.cancel_analytics_scan();
        self.cancel_reclaim_scan();

        if !must_keep_session_temp {
            cleanup_session_temp();
        }

        self.shutdown_index_persistence(index_worker_active);
        self.quickshare.release_lease_on_exit();
        self.watcher = None;
        self.watcher_rx = None;
        self.shutdown_prepared = true;
        Ok(())
    }
}
