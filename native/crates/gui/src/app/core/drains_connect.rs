use super::prelude::*;
use super::*;

impl App {
    // ─── Channel drains ─────────────────────────────────────────────────

    pub(in crate::app) fn drain_scan(&mut self) {
        self.drain_watcher();
        self.poll_read_access();
        self.poll_view_refresh();
        let rx = match self.scan_rx.take() {
            Some(r) => r,
            None => return,
        };
        let (got_entries, got_done) = super::platform_helpers::drain_scan_channel_with_denied(
            &rx,
            &mut self.entries,
            &mut self.progress,
            &mut self.failed_paths,
            &mut self.error_msg,
            &mut self.read_access.denied,
        );
        if got_done {
            let truncated = self
                .scan_handle
                .take()
                .is_some_and(|handle| handle.truncated.load(std::sync::atomic::Ordering::Relaxed));
            self.scan_running = false;
            self.note_scan_finished(truncated);
            self.recompute_view();
        } else {
            self.scan_rx = Some(rx);
            if got_entries {
                self.view_dirty = true;
            }
        }
    }

    /// Keep background tabs' scans flowing so their channels don't pile up
    /// unboundedly; their views are rebuilt lazily on activation.
    pub(in crate::app) fn drain_inactive_tabs(&mut self) {
        let active = self.active_tab;
        let mut bg_errors: Vec<String> = Vec::new();
        for (i, t) in self.tabs.iter_mut().enumerate() {
            if i == active {
                continue;
            }
            if let Some(rx) = t.scan_rx.take() {
                let mut err = None;
                let (got_entries, got_done) =
                    super::platform_helpers::drain_scan_channel_with_denied(
                        &rx,
                        &mut t.entries,
                        &mut t.progress,
                        &mut t.failed_paths,
                        &mut err,
                        &mut t.read_access.denied,
                    );
                if let Some(detail) = err {
                    if t.error_msg.as_deref() != Some(detail.as_str()) {
                        bg_errors.push(detail.clone());
                        t.error_msg = Some(detail);
                    }
                }
                if got_done {
                    t.scan_truncated = t.scan_handle.take().is_some_and(|handle| {
                        handle.truncated.load(std::sync::atomic::Ordering::Relaxed)
                    });
                    t.scan_running = false;
                    t.view_dirty = true;
                } else {
                    t.scan_rx = Some(rx);
                    if got_entries {
                        t.view_dirty = true;
                    }
                }
            }
        }
        for detail in bg_errors {
            self.push_app_error("Hintergrund-Tab", detail);
        }
    }

    pub(in crate::app) fn drain_update(&mut self) {
        use crate::updater::UpdateMsg;
        let msg = match self.update_rx.as_ref().map(|rx| rx.try_recv()) {
            Some(Ok(message)) => message,
            Some(Err(crossbeam_channel::TryRecvError::Empty)) | None => return,
            Some(Err(crossbeam_channel::TryRecvError::Disconnected)) => {
                self.update_rx = None;
                self.error_msg = Some("Update-Prüfung wurde unerwartet beendet.".to_string());
                return;
            }
        };
        self.update_rx = None;
        match msg {
            UpdateMsg::Finished => {}
            UpdateMsg::Staged(bundle) => self.show_staged_update(bundle),
            UpdateMsg::UpToDate { feed_version } => {
                self.notice = Some((
                    format!(
                        "✓ Aktuell: v{} (Feed: v{})",
                        env!("CARGO_PKG_VERSION"),
                        feed_version
                    ),
                    std::time::Instant::now(),
                ));
            }
            UpdateMsg::NoFeed => {
                self.notice = Some((
                    "Kein Update-Feed konfiguriert (Pfad unten eintragen)".to_string(),
                    std::time::Instant::now(),
                ));
            }
            UpdateMsg::UnsignedConsentNeeded { version, feed } => {
                // E12: nothing was downloaded; the user decides per update.
                self.unsigned_update_prompt =
                    Some(super::update_unsigned_ui::UnsignedUpdatePrompt {
                        version,
                        feed,
                        rollback: false,
                    });
            }
            UpdateMsg::Error(e) => {
                self.error_msg = Some(format!("Update: {}", e));
            }
            UpdateMsg::BackgroundError(e) => {
                self.push_app_error("Automatische Update-Prüfung", e);
            }
        }
    }

    fn show_staged_update(&mut self, bundle: crate::updater::StagedUpdate) {
        let version = bundle.version().to_string();
        self.notice = Some((
            format!("Update auf v{version} bereit (Neustart oder Schließen wendet es an)"),
            std::time::Instant::now(),
        ));
        self.update_release_available = None;
        self.update_ready = Some(ReadyUpdate::Staged(bundle));
        self.show_update_dialog = true;
    }

    /// While the window is open (plan 2026-12-03, E1/E3): ask for the hourly
    /// automatic check and show an update another se process staged.
    pub(in crate::app) fn poll_automatic_update(&mut self, ctx: &egui::Context) {
        const POLL: std::time::Duration = crate::updater::auto::RETRY_STAGED;
        static NEXT: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
        let now = std::time::Instant::now();
        {
            let mut next = NEXT
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if next.is_some_and(|at| now < at) {
                return;
            }
            *next = Some(now + POLL);
        }
        ctx.request_repaint_after(POLL);
        crate::updater::auto::spawn_if_due(crate::updater::auto::AutoTrigger::Observer);
        if self.update_ready.is_some() || self.update_rx.is_some() {
            return;
        }
        let Ok(Some(bundle)) = crate::updater::load_staged_update() else {
            return;
        };
        let newer = crate::updater::is_newer(bundle.version(), env!("CARGO_PKG_VERSION"));
        if newer && crate::updater::verify_staged_update(&bundle).is_ok() {
            self.show_staged_update(bundle);
        }
    }

    pub(in crate::app) fn check_updates_manual(&mut self) {
        let (tx, rx) = unbounded();
        match crate::updater::check_async(tx, true) {
            Ok(()) => self.update_rx = Some(rx),
            Err(error) => {
                self.update_rx = None;
                self.error_msg = Some(format!(
                    "Update-Prüfung konnte nicht gestartet werden: {error}"
                ));
            }
        }
    }

    // ─── Remote connections ─────────────────────────────────────────────

    /// Start connecting with the current form (off the UI thread).
    pub(in crate::app) fn begin_connect(
        &mut self,
        form: crate::connect::ConnectForm,
        secret: Option<String>,
    ) {
        self.error_msg = None;
        match crate::connect::spawn_connect(form, secret) {
            Ok(rx) => {
                self.connect_rx = Some((self.tab_id, rx));
                self.connecting = true;
            }
            Err(error) => {
                self.connect_rx = None;
                self.connecting = false;
                self.error_msg = Some(error);
            }
        }
    }

    /// Connect to a saved connection: pre-fill from metadata + load its secret.
    pub(in crate::app) fn connect_saved(&mut self, c: &crate::creds::SavedConnection) {
        let form = crate::connect::ConnectForm::from_saved(c);
        let secret = crate::creds::get_secret(&c.account());
        // Bump to most-recent so the sidebar keeps the freshest connections up
        // front and overflows the stale ones into the menu.
        let touch_error = crate::creds::touch_connection(&c.account())
            .err()
            .map(|error| format!("Verbindungsliste konnte nicht aktualisiert werden: {error}"));
        self.saved_connections = crate::creds::load_connections();
        self.begin_connect(form, secret);
        if let Some(detail) = touch_error {
            self.push_app_error("Gespeicherte Verbindung", detail.clone());
            if self.error_msg.is_none() {
                self.error_msg = Some(detail);
            }
        }
    }

    pub(in crate::app) fn drain_connect(&mut self) {
        let (origin_tab_id, msg) = match self
            .connect_rx
            .as_ref()
            .map(|(tab_id, rx)| (*tab_id, rx.try_recv()))
        {
            Some((tab_id, Ok(message))) => (tab_id, message),
            Some((_, Err(crossbeam_channel::TryRecvError::Empty))) | None => return,
            Some((tab_id, Err(crossbeam_channel::TryRecvError::Disconnected))) => {
                self.connect_rx = None;
                self.connecting = false;
                self.apply_tab_connect_error(
                    tab_id,
                    "Verbindungs-Thread wurde ohne Ergebnis beendet.".into(),
                );
                return;
            }
        };
        self.connect_rx = None;
        self.connecting = false;
        match msg {
            crate::connect::ConnectResult::Ok(c) => {
                self.show_connect = false;
                self.saved_connections = crate::creds::load_connections();
                self.notice = Some((
                    format!("✓ Verbunden: {}", c.label),
                    std::time::Instant::now(),
                ));
                if self.tab_id == origin_tab_id {
                    self.apply_connected_to_active_tab(c);
                } else if let Some(idx) = (0..self.tabs.len())
                    .find(|&i| i != self.active_tab && self.tabs[i].tab_id == origin_tab_id)
                {
                    self.swap_with_tab(idx);
                    self.apply_connected_to_active_tab(c);
                    self.swap_with_tab(idx);
                }
            }
            crate::connect::ConnectResult::Err(e) => {
                self.apply_tab_connect_error(origin_tab_id, format!("Verbindung fehlgeschlagen: {e}"));
            }
        }
    }

    fn apply_connected_to_active_tab(&mut self, c: crate::connect::Connected) {
        if let Some(mut rs) = c.remote {
            rs.backend = cache_remote(rs.backend);
            self.net_conn = c.net;
            self.enter_connected_remote(rs, c.target, true);
        } else {
            if let Some(nc) = c.net {
                self.net_conn = Some(nc);
            }
            let pb = PathBuf::from(c.target.replace('/', std::path::MAIN_SEPARATOR_STR));
            self.navigate_local(pb);
        }
    }

    fn apply_tab_connect_error(&mut self, origin_tab_id: u64, detail: String) {
        if self.tab_id == origin_tab_id {
            self.error_msg = Some(detail);
        } else if let Some(idx) = (0..self.tabs.len())
            .find(|&i| i != self.active_tab && self.tabs[i].tab_id == origin_tab_id)
        {
            self.tabs[idx].error_msg = Some(detail.clone());
            self.push_app_error("Verbindung", detail.clone());
            if self.error_msg.is_none() {
                self.notice = Some((format!("⚠ {detail}"), std::time::Instant::now()));
            }
        } else {
            self.push_app_error("Verbindung", detail);
        }
    }
}
