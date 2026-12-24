use super::prelude::*;
use super::*;

impl eframe::App for App {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.finish_exit();
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        super::share_login_ui::tick(ctx);
        super::family_picker::notifications(ctx);
        if self.shutdown_prepared {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        // DSK-M2: a new update-stop request closes like the user would.
        if super::update_stop_ui::close_requested(ctx) {
            self.request_sync_exit(super::sync_exit_gate::ExitIntent::Stop);
        }
        self.update_background(ctx);
        if self.sync_exit_gate_frame(ctx) {
            self.update_repaint(ctx);
            return;
        }
        self.update_keyboard(ctx);
        self.update_layout(ctx);
        self.ui_folder_conflicts(ctx);
        // A copy made by a key or a menu in this frame leaves its marker text
        // on the system clipboard at once, before any later paste reads it.
        self.flush_clip_marker(ctx);
        self.update_repaint(ctx);
        if self.post_update_startup_pending {
            let now = Instant::now();
            let due = self
                .post_update_ack_retry
                .is_none_or(|(_, retry_at)| now >= retry_at);
            if due {
                match crate::updater::acknowledge_update_startup() {
                    Ok(()) => {
                        self.post_update_startup_pending = false;
                        self.post_update_ack_retry = None;
                        // Do not run abandoned-staging cleanup in the replacement process:
                        // v0.5.119 can have another hash-verified worker queued behind the
                        // updater lock. The next ordinary launch performs cleanup after
                        // those compatibility workers have had a chance to finish.
                        crate::updater::archive_current_version();
                        if crate::autostart::is_enabled() {
                            self.post_update_daemon_at =
                                Some(now + std::time::Duration::from_secs(5));
                            ctx.request_repaint_after(std::time::Duration::from_secs(5));
                        }
                    }
                    Err(error) => {
                        let first_at = self
                            .post_update_ack_retry
                            .map_or(now, |(started, _)| started);
                        crate::daemon::log_worker(&format!(
                            "update: acknowledge_update_startup failed: {error}"
                        ));
                        if now.saturating_duration_since(first_at)
                            < std::time::Duration::from_secs(5)
                        {
                            let retry_step = std::time::Duration::from_millis(250);
                            self.post_update_ack_retry = Some((first_at, now + retry_step));
                            ctx.request_repaint_after(retry_step);
                        } else {
                            self.post_update_startup_pending = false;
                            self.post_update_ack_retry = None;
                            let detail = format!(
                                "Update-Startbestätigung konnte nicht gespeichert werden: {error}"
                            );
                            self.push_app_error("Update-Startbestätigung", detail.clone());
                            self.error_msg = Some(detail);
                        }
                    }
                }
            } else if let Some((_, retry_at)) = self.post_update_ack_retry {
                ctx.request_repaint_after(retry_at.saturating_duration_since(now));
            }
        }
        if self
            .post_update_daemon_at
            .is_some_and(|deadline| Instant::now() >= deadline)
        {
            self.post_update_daemon_at = None;
            match crate::daemon::request_daemon_replacement() {
                Ok(()) => {}
                Err(error) => {
                    self.error_msg = Some(format!(
                        "Hintergrunddienst konnte nach dem Update nicht sicher neu gestartet werden: {error}"
                    ));
                }
            }
        }
    }
}

impl App {
    pub(in crate::app) fn update_background(&mut self, ctx: &egui::Context) {
        // Reconcile removals before consuming results from their old readers.
        self.update_drives(ctx);
        // Pump background channels
        self.drain_scan();

        // The first paint is hidden by eframe. Give the WM a visible frame to
        // assign a tile before deciding whether this is still a free launch.
        viewport_policy::apply_viewport_policy(ctx, viewport_policy::WindowProfile::Explorer);
        if !self.shown {
            self.shown = true;
            ctx.request_repaint();
        }

        self.drain_inactive_tabs();
        self.drain_index();
        self.drain_index_save();
        self.drain_watcher();
        self.drain_folder_search();
        self.drain_trash();
        self.drain_clip_prepare();
        self.drain_update();
        self.poll_automatic_update(ctx);
        self.drain_connect();
        self.drain_mount_ui(ctx);
        self.drain_sync();
        self.drain_bisync();
        self.drain_preview();
        self.poll_analytics_scan();
        self.poll_reclaim_scan();
        self.drain_apply_one();
        self.drain_merge();
        self.drain_job_connect();
        self.drain_picker_connect();
        self.drain_picker_list();
        self.drain_cloud_auth();
        self.drain_file_open();
        self.poll_remote_edits();
        self.drain_edit_saves();
        self.drain_transfers();
        self.drain_copy_dest_connect();
        self.drain_remote_op();
        self.drain_agent_activate();
        // Fetch the released-versions list once, early, so a newer release is
        // discovered and offered automatically (independent of the feed check).
        self.fetch_remote_versions();
        self.drain_version_channels();
        self.drain_clip_download();
        self.drain_share();
        self.drain_quickshare();
        self.capture_current_error();
        if self.icon_cache.drain(ctx) {
            ctx.request_repaint();
        }
        self.maybe_save_index();

        // Files dropped onto the window from the OS (Explorer/desktop) → land
        // in the current folder. Processed once per frame.
        if !self.show_disclaimer {
            self.handle_os_drop(ctx);
        }

        // Open the command-line path on the first frame (folder double-click /
        // "Open in Smart Explorer" / default-manager handoff). A file path
        // opens its parent folder.
        if let Some(p) = self.pending_initial_path.take() {
            let target = if p.is_dir() {
                Some(p)
            } else {
                p.parent().map(|q| q.to_path_buf())
            };
            if let Some(t) = target {
                if t.exists() {
                    self.navigate_local(t);
                }
            }
        }
        // S5 windows (`--open-location`, `--open-page`): once, in the first frame.
        if let Some(request) = super::start_request::take_pending_window() {
            self.open_start_request(request);
        }

        // Throttled view rebuild while a scan streams entries in: the next
        // rebuild waits for the gap that the cost of the last one sets (see
        // `view_selection::view_rebuild_gap`), so rebuilds keep to a small share
        // of the frame time whatever the size of the tree.
        let gap = super::view_selection::view_rebuild_gap();
        if self.view_dirty && (!self.scan_running || self.last_view_recompute.elapsed() >= gap) {
            self.recompute_view();
        }
        if self.view_dirty {
            let wait = gap.saturating_sub(self.last_view_recompute.elapsed());
            ctx.request_repaint_after(wait.max(std::time::Duration::from_millis(1)));
        }
        // Scan messages still waiting after this frame's time budget: the next
        // frame takes them at once instead of after the usual repaint pause.
        if self.scan_messages_waiting() {
            ctx.request_repaint();
        }

        // Debounced folder search (80 ms after last keystroke)
        if let Some(ts) = self.folder_search_pending_at {
            if ts.elapsed().as_millis() >= 80 {
                self.run_folder_search();
                self.folder_search_pending_at = None;
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(80));
            }
        }

        // Debounced name/extension filter (150 ms after last keystroke)
        if let Some(ts) = self.filter_pending_at {
            if ts.elapsed().as_millis() >= 150 {
                self.flush_text_filter();
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(150));
            }
        }

        // Lazy-start the filesystem watcher once the platform adapter can use it.
        if self.should_start_watcher() {
            self.start_watcher();
        }

        // Lazy-start the background clipboard-key poller when the platform has one.
        if self.should_start_clip_key_poller() {
            self.start_clip_key_poller(ctx);
        }

        // Auto-clear transient notice
        if let Some((_, ts)) = &self.notice {
            if ts.elapsed().as_secs() >= 6 {
                self.notice = None;
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(500));
            }
        }
    }

    /// Whether the active tab's scan channel or a background tab's scan channel
    /// still holds messages.
    fn scan_messages_waiting(&self) -> bool {
        self.scan_rx.as_ref().is_some_and(|rx| !rx.is_empty())
            || self
                .tabs
                .iter()
                .any(|tab| tab.scan_rx.as_ref().is_some_and(|rx| !rx.is_empty()))
    }

    pub(in crate::app) fn update_repaint(&mut self, ctx: &egui::Context) {
        // Repaint while background work is active
        if self.scan_running
            || self.tabs.iter().any(|t| t.scan_running)
            || self.sync_running
            || self.bisync_running
            || self.preview_running
            || self.apply_one_rx.is_some()
            || self.merge_load_rx.is_some()
            || self.merge_apply_rx.is_some()
            || self.index_building
            || self.index_save_active()
            || self.band_active
            || !self.file_open_rx.is_empty()
            || !self.transfer_center.is_idle()
            || self.view_refresh.busy()
            || self.remote_op_rx.is_some()
            || self.clip_download_rx.is_some()
            || self.job_connect_rx.is_some()
            || self.connecting
            || self.agent_activate_rx.is_some()
            || self.remote_versions_rx.is_some()
            || self.rollback_rx.is_some()
            || self.trash_rx.is_some()
            || self.trash_worker.is_some()
            || self.clip_prepare_rx.is_some()
            || self.share_open_rx.is_some()
            || !self.edit_save_rx.is_empty()
            || self.picker.as_ref().is_some_and(|picker| picker.connecting || picker.listing)
            || self.cloud_authing
            || self.copy_dest_rx.is_some()
            || self.text_tools.running()
        {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        } else if self.share_worker_running
            || self.share_profiles.auto_connect
            || !self.remote_edits.is_empty()
            || self.transfer_center.running_count() > 0
        {
            // Poll for incoming share offers / roster changes and the counts
            // of Explorer hand-overs at a calm cadence.
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        } else if self.quickshare.is_active() {
            ctx.request_repaint_after(std::time::Duration::from_millis(750));
        } else if self.transfer_center.window_open
            || (clipboard_file_ops_supported()
                && self
                    .clip
                    .as_ref()
                    .is_some_and(|clip| !clip.selection.source.is_local()))
        {
            // Another program may paste our remote entries at any time: its
            // hand-over is taken into the list within a second, before the
            // provider can drop it with its notes (K20).
            ctx.request_repaint_after(std::time::Duration::from_secs(1));
        }
    }
}
