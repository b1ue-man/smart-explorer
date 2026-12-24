use super::prelude::*;
use super::*;
use crate::app::theme;

impl App {
    pub(in crate::app) fn build_summary(&self) -> SummaryData {
        let mut files = 0u64;
        let mut dirs = 0u64;
        let mut bytes = 0u64;
        let mut by_ext: std::collections::HashMap<&str, (u64, u64)> =
            std::collections::HashMap::new();
        let mut oldest = i64::MAX;
        let mut newest = 0i64;
        let mut top: Vec<&FileEntry> = Vec::new();

        for &(i, _) in &self.tree.rows {
            let e = &self.entries[i];
            if e.is_dir {
                dirs += 1;
            } else {
                files += 1;
                bytes += e.size;
                let k = if e.ext.is_empty() {
                    "(none)"
                } else {
                    e.ext.as_ref()
                };
                let entry = by_ext.entry(k).or_insert((0, 0));
                entry.0 += 1;
                entry.1 += e.size;
                if e.mtime_ms != 0 && e.mtime_ms < oldest {
                    oldest = e.mtime_ms;
                }
                if e.mtime_ms > newest {
                    newest = e.mtime_ms;
                }
                if top.len() < 10 {
                    top.push(e);
                    top.sort_by_key(|entry| std::cmp::Reverse(entry.size));
                } else if top.last().map(|last| e.size > last.size).unwrap_or(false) {
                    if let Some(last) = top.last_mut() {
                        *last = e;
                    }
                    top.sort_by_key(|entry| std::cmp::Reverse(entry.size));
                }
            }
        }

        let mut by_ext_v: Vec<(String, u64, u64)> = by_ext
            .into_iter()
            .map(|(k, (c, b))| (k.to_string(), c, b))
            .collect();
        by_ext_v.sort_by_key(|entry| std::cmp::Reverse(entry.2));
        by_ext_v.truncate(15);

        SummaryData {
            files,
            dirs,
            bytes,
            oldest,
            newest,
            by_ext: by_ext_v,
            top: top
                .into_iter()
                .map(|e| (e.name.to_string(), e.path.to_string(), e.size))
                .collect(),
        }
    }
    /// The tree node at the current drill focus.
    pub(in crate::app) fn analytics_focus_node(&self) -> Option<&crate::analytics::SizeNode> {
        let mut node = self.analytics_tree.as_ref()?;
        for seg in &self.analytics_focus {
            node = node
                .children
                .iter()
                .find(|c| c.is_dir && &*c.name == seg.as_str())?;
        }
        Some(node)
    }

    /// Full `/`-path of the current drill focus.
    pub(in crate::app) fn analytics_focus_path(&self) -> String {
        let root = self.analytics_root();
        if self.analytics_focus.is_empty() {
            root.to_string()
        } else {
            format!(
                "{}/{}",
                root.trim_end_matches('/'),
                self.analytics_focus.join("/")
            )
        }
    }

    pub(in crate::app) fn analytics_root(&self) -> &str {
        self.analytics_source
            .as_ref()
            .map(StorageScanSource::root)
            .unwrap_or("")
    }

    /// Default scan target: the DRIVE ROOT of the current folder (WizTree-style
    /// whole-drive view) — never the app's own folder. Falls back to the current
    /// root for UNC / non-drive paths.
    pub(in crate::app) fn analytics_default_root(&self) -> String {
        let normalized = self.root_path.replace('\\', "/");
        if normalized == "/" {
            return normalized;
        }
        let rp = normalized.trim_end_matches('/');
        let b = rp.as_bytes();
        if b.len() >= 2 && b[1] == b':' {
            format!("{}:/", b[0] as char)
        } else {
            rp.to_string()
        }
    }

    /// Map a full `/`-path back to focus segments relative to the scanned root.
    pub(in crate::app) fn analytics_path_to_focus(&self, full: &str) -> Vec<String> {
        let root = self.analytics_root().trim_end_matches('/');
        let full = full.trim_end_matches('/');
        let rest = if full == root {
            ""
        } else {
            full.strip_prefix(root)
                .filter(|rest| rest.starts_with('/'))
                .unwrap_or("")
                .trim_start_matches('/')
        };
        if rest.is_empty() {
            Vec::new()
        } else {
            rest.split('/').map(|s| s.to_string()).collect()
        }
    }

    /// Invalidate the cached treemap, overviews and counts (drill, new tree).
    pub(in crate::app) fn analytics_invalidate(&mut self) {
        self.analytics_view.invalidate();
        self.analytics_counts = None;
    }

    /// Kick off a dedicated low-memory size scan of `root_path` on a background
    /// thread; the result lands via `poll_analytics_scan`.
    pub(in crate::app) fn start_analytics_scan(&mut self, root_path: String) {
        self.start_analytics_source(StorageScanSource::local(root_path));
    }

    pub(in crate::app) fn start_analytics_source(&mut self, source: StorageScanSource) {
        if !self.drive_consumer_available(
            super::drive_snapshot::DriveConsumer::Analytics,
            source.root(),
            source.is_remote(),
        ) {
            self.analytics_state = StorageRunState::Failed;
            self.analytics_issues.push(crate::analytics::ScanIssue {
                path: source.root().into(),
                detail: "Datenträger nicht verbunden".into(),
            });
            return;
        }
        self.cancel_analytics_worker();
        self.analytics_totals = None;
        self.analytics_access.reset_scan();
        if source.root().is_empty() {
            let detail = "Leeres Scan-Ziel".to_string();
            self.analytics_source = None;
            self.analytics_state = StorageRunState::Failed;
            self.analytics_tree = None;
            self.analytics_issues = vec![crate::analytics::ScanIssue {
                path: String::new(),
                detail: detail.clone(),
            }];
            self.analytics_suppressed_issues = 0;
            self.push_app_error("Speicher-Analyse", detail);
            return;
        }
        let p = crate::analytics::Progress::default();
        let (tx, rx) = crossbeam_channel::unbounded();
        let p2 = p.clone();
        // A bare drive letter ("C:") must become a root ("C:\") or read_dir
        // would target the drive's *current directory* instead of its root.
        let worker_source = source.clone();
        let chosen = self.analytics_view.measure.chosen;
        // A drive that mounts a remote place is analysed by that place.
        let route = match &source {
            StorageScanSource::Local { root } => {
                super::analytics_mounts::MountRoute::of(&self.mount_ui.mounts, root)
            }
            StorageScanSource::Remote { .. } => None,
        };
        // Deep trees recurse on this thread when the parallel pool is not
        // allowed; reserve the same stack the pool workers get.
        let spawn = std::thread::Builder::new()
            .name("storage-analytics".into())
            .stack_size(crate::analytics::SCAN_THREAD_STACK_BYTES)
            .spawn(move || {
                let mut outcome = match route {
                    Some(route) => route.scan(worker_source.root(), &p2),
                    None => scan_storage_source(worker_source, &p2),
                };
                // Sorted once here, not per frame on the UI thread.
                super::analytics_measure::sort_outcome(&mut outcome, chosen);
                let _ = tx.send(outcome);
            });
        self.analytics_source = Some(source.clone());
        self.analytics_focus.clear();
        self.analytics_tree = None;
        self.analytics_issues.clear();
        self.analytics_suppressed_issues = 0;
        self.analytics_notes.clear();
        self.analytics_invalidate();
        match spawn {
            Ok(_) => {
                self.analytics_scan = Some(AnalyticsScan {
                    rx,
                    progress: p,
                    root: source.display(),
                    started: Instant::now(),
                });
                self.analytics_state = StorageRunState::Running;
            }
            Err(error) => {
                let detail = format!("Scan-Thread konnte nicht starten: {error}");
                self.analytics_state = StorageRunState::Failed;
                self.analytics_issues.push(crate::analytics::ScanIssue {
                    path: source.root().to_string(),
                    detail: detail.clone(),
                });
                self.push_app_error("Speicher-Analyse", detail);
            }
        }
    }

    /// Kick off an analytics scan of a REMOTE folder via its VFS backend
    /// (SFTP/FTP/WebDAV/Drive). Serial + network-bound, so slower than local.
    pub(in crate::app) fn start_analytics_scan_remote(
        &mut self,
        backend: crate::vfs::BackendHandle,
        root: String,
        label: String,
    ) {
        let current = self
            .remote
            .as_ref()
            .filter(|remote| Arc::ptr_eq(&remote.backend, &backend));
        let label = current.map_or(label, |remote| remote.label.clone());
        let prefix = current.and_then(|remote| remote.endpoint_prefix.clone());
        let account = current.and_then(|remote| remote.account.clone());
        self.start_analytics_source(StorageScanSource::remote_at(
            backend, root, label, prefix, account,
        ));
    }

    /// Drain a finished analytics scan into the tree (called each frame).
    pub(in crate::app) fn poll_analytics_scan(&mut self) {
        self.poll_analytics_access();
        let message = self.analytics_scan.as_ref().map(|scan| scan.rx.try_recv());
        match message {
            Some(Ok(mut outcome)) => {
                self.install_analytics_retry_index(&outcome);
                self.update_analytics_access(outcome.permission_denied);
                if let Some(StorageScanSource::Remote {
                    host_volume,
                    host_platform,
                    ..
                }) = self.analytics_source.as_mut()
                {
                    *host_volume = outcome.volume;
                    *host_platform = outcome.platform.clone();
                } else if self.analytics_source.as_ref().is_some_and(|source| {
                    super::analytics_mounts::MountRoute::of(&self.mount_ui.mounts, source.root())
                        .is_some()
                }) {
                    super::analytics_mounts::host_notes(&mut outcome);
                }
                self.analytics_totals = self.analytics_scan.as_ref().map(|scan| {
                    (
                        scan.progress.snapshot(),
                        scan.started.elapsed().as_secs_f32(),
                    )
                });
                self.analytics_scan = None;
                self.analytics_state = outcome.status.into();
                if outcome.tree.is_some()
                    || outcome.status == crate::analytics::ScanStatus::Complete
                {
                    self.analytics_view.measure.allocated_known = outcome.allocated_known;
                    self.analytics_tree = outcome.tree;
                }
                self.analytics_issues = outcome.issues;
                self.analytics_suppressed_issues = outcome.suppressed_issues;
                self.analytics_notes = outcome.notes;
                if outcome.aggregated_files > 0 {
                    self.analytics_notes.push(format!(
                        "{} Datei(en) sind nur in den Ordnergroessen enthalten (grosse Ordner werden zusammengefasst).",
                        outcome.aggregated_files
                    ));
                }
                self.analytics_invalidate();
                self.log_analytics_outcome();
            }
            Some(Err(crossbeam_channel::TryRecvError::Disconnected)) => {
                self.analytics_totals = self.analytics_scan.as_ref().map(|scan| {
                    (
                        scan.progress.snapshot(),
                        scan.started.elapsed().as_secs_f32(),
                    )
                });
                self.analytics_scan = None;
                self.analytics_state = StorageRunState::Failed;
                let detail = "Scan-Thread wurde ohne Ergebnis beendet".to_string();
                self.analytics_issues.push(crate::analytics::ScanIssue {
                    path: self.analytics_root().to_string(),
                    detail: detail.clone(),
                });
                self.push_app_error("Speicher-Analyse", detail);
            }
            _ => {}
        }
    }

    pub(in crate::app) fn cancel_analytics_scan(&mut self) {
        if self.analytics_access.invalidate_partial() {
            self.analytics_state = StorageRunState::Canceled;
        }
        if let Some(scan) = &self.analytics_scan {
            // Keep the receiver and live evidence until the worker actually
            // answers. Requesting cancellation is not a terminal result.
            scan.progress
                .cancel
                .store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }

    fn cancel_analytics_worker(&mut self) -> bool {
        if let Some(scan) = self.analytics_scan.take() {
            scan.progress
                .cancel
                .store(true, std::sync::atomic::Ordering::Relaxed);
            true
        } else {
            false
        }
    }

    pub(in crate::app) fn navigate_storage_source(
        &mut self,
        source: &StorageScanSource,
        target: &str,
    ) {
        match source {
            StorageScanSource::Local { .. } => self.remote = None,
            StorageScanSource::Remote {
                backend,
                label,
                endpoint_prefix,
                account,
                ..
            } => {
                let same_backend = self.remote.as_ref().is_some_and(|remote| {
                    if endpoint_prefix.is_some() {
                        remote.endpoint_prefix == *endpoint_prefix && remote.account == *account
                    } else {
                        Arc::ptr_eq(&remote.backend, backend)
                            && (account.is_none() || remote.account == *account)
                    }
                });
                if !same_backend {
                    self.remote = Some(crate::connect::RemoteState {
                        backend: backend.clone(),
                        label: label.clone(),
                        agent_version: None,
                        zip_return: None,
                        sftp: None,
                        account: account.clone(),
                        endpoint_prefix: endpoint_prefix.clone(),
                    });
                }
            }
        }
        if source.is_remote() {
            self.navigate_remote(target.to_string());
        } else {
            let native = target.replace('/', std::path::MAIN_SEPARATOR_STR);
            self.navigate_local(PathBuf::from(native));
        }
    }

    pub(in crate::app) fn ui_summary(&mut self, ui: &mut egui::Ui) {
        if self.summary_cache.is_none() {
            self.summary_cache = Some(self.build_summary());
        }
        let Some(s) = self.summary_cache.as_ref() else {
            return;
        };

        ui.heading("Zusammenfassung");
        ui.add_space(4.0);
        egui::Grid::new("summary_kv")
            .num_columns(2)
            .striped(false)
            .show(ui, |ui| {
                ui.label("Dateien");
                ui.label(s.files.to_string());
                ui.end_row();
                ui.label("Ordner");
                ui.label(s.dirs.to_string());
                ui.end_row();
                ui.label("Gesamtgröße");
                ui.label(format_bytes(s.bytes));
                ui.end_row();
                if s.oldest != i64::MAX {
                    ui.label("Älteste");
                    ui.label(format_date(s.oldest));
                    ui.end_row();
                }
                if s.newest > 0 {
                    ui.label("Neueste");
                    ui.label(format_date(s.newest));
                    ui.end_row();
                }
            });

        ui.add_space(8.0);
        ui.label(
            RichText::new("TOP-DATEITYPEN")
                .small()
                .color(theme::muted(ui)),
        );
        for (k, count, bytes) in &s.by_ext {
            ui.horizontal(|ui| {
                ui.colored_label(theme::accent(ui), RichText::new(k).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(format_bytes(*bytes));
                    ui.label(format!("{} ×", count));
                });
            });
        }

        ui.add_space(8.0);
        ui.label(
            RichText::new("GRÖSSTE DATEIEN")
                .small()
                .color(theme::muted(ui)),
        );
        for (name, path, size) in s.top.iter().take(10) {
            ui.horizontal(|ui| {
                ui.colored_label(theme::accent(ui), format_bytes(*size));
                ui.add(egui::Label::new(name).truncate())
                    .on_hover_text(path);
            });
        }
    }

    /// Remote usage is supplied exclusively by the storing host.
    pub(in crate::app) fn drive_usage(&self, source: &StorageScanSource) -> Option<(u64, u64)> {
        if let StorageScanSource::Remote { host_volume, .. } = source {
            return host_volume
                .filter(|usage| usage.total_bytes > 0)
                .map(|usage| (usage.used_bytes(), usage.total_bytes));
        }
        let StorageScanSource::Local { root } = source else {
            return None;
        };
        if super::analytics_mounts::MountRoute::of(&self.mount_ui.mounts, root).is_some() {
            return None;
        }
        let dl = root.get(0..2)?.to_ascii_uppercase();
        for (r, free, total) in &self.drive_info {
            if *total > 0 && r.to_ascii_uppercase().starts_with(&dl) {
                return Some((total.saturating_sub(*free), *total));
            }
        }
        None
    }
}

fn scan_storage_source(
    source: StorageScanSource,
    progress: &crate::analytics::Progress,
) -> crate::analytics::ScanOutcome {
    match source {
        StorageScanSource::Local { root } => {
            let native = root.replace('/', std::path::MAIN_SEPARATOR_STR);
            crate::analytics::scan(&PathBuf::from(native), progress)
        }
        StorageScanSource::Remote { backend, root, .. } => {
            backend.invalidate_cache();
            crate::analytics::scan_remote(&*backend, &root, progress)
        }
    }
}
