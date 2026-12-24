use super::prelude::*;
use super::*;

#[path = "folder_index_scan.rs"]
mod folder_index_scan;

pub(in crate::app) fn remote_parent_n(path: &str, levels: usize) -> Option<String> {
    let mut cur = if path.is_empty() { "/" } else { path };
    let mut moved = false;
    for _ in 0..levels.max(1) {
        let trimmed = cur.trim_end_matches('/');
        if trimmed.is_empty() {
            break;
        }
        match trimmed.rsplit_once('/') {
            Some(("", _)) => {
                cur = "/";
                moved = true;
                break;
            }
            Some((parent, _)) => {
                cur = parent;
                moved = true;
            }
            None => break,
        }
    }
    moved.then(|| cur.to_string())
}

pub(in crate::app) fn resolve_remote_typed_path(current_root: &str, raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let combined = if trimmed.starts_with('/') {
        trimmed.to_string()
    } else if current_root.is_empty() || current_root == "/" {
        format!("/{trimmed}")
    } else {
        format!("{}/{}", current_root.trim_end_matches('/'), trimmed)
    };
    let mut stack: Vec<&str> = Vec::new();
    for seg in combined.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                stack.pop();
            }
            other => stack.push(other),
        }
    }
    if stack.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", stack.join("/"))
    }
}

impl App {
    pub(in crate::app) fn push_current_history(&mut self) {
        if !self.root_path.is_empty() || self.remote.is_some() {
            self.history.push(NavEntry {
                path: self.root_path.clone(),
                remote: self.remote.clone(),
            });
            self.forward.clear();
            if self.history.len() > 100 {
                self.history.remove(0);
            }
        }
    }

    pub(in crate::app) fn navigate_local(&mut self, root: PathBuf) {
        self.navigate_local_navigated(root, true);
    }

    pub(in crate::app) fn navigate_local_navigated(&mut self, root: PathBuf, record_history: bool) {
        self.start_local_scan_with(root, record_history, false);
    }

    pub(in crate::app) fn start_scan(&mut self, root: PathBuf) {
        self.navigate_local(root);
    }

    pub(in crate::app) fn start_scan_navigated(&mut self, root: PathBuf, record_history: bool) {
        self.navigate_local_navigated(root, record_history);
    }

    /// Attach a newly connected `RemoteState` to the active tab, recording the
    /// previous location (with its previous backend) before switching `self.remote`.
    pub(in crate::app) fn enter_connected_remote(
        &mut self,
        remote: crate::connect::RemoteState,
        target: String,
        record_history: bool,
    ) {
        if record_history {
            self.push_current_history();
        }
        self.remote = Some(remote);
        self.start_remote_scan_with(target, false, false, false);
    }

    pub(in crate::app) fn navigate_remote(&mut self, target: impl Into<String>) {
        self.navigate_remote_navigated(target.into(), true);
    }

    pub(in crate::app) fn navigate_remote_navigated(
        &mut self,
        target: String,
        record_history: bool,
    ) {
        if self.remote.is_none() {
            self.navigate_local_navigated(
                PathBuf::from(target.replace('/', std::path::MAIN_SEPARATOR_STR)),
                record_history,
            );
            return;
        }
        self.start_remote_scan_with(target, record_history, false, false);
    }

    pub(in crate::app) fn navigate_in_current_backend(&mut self, target: &str) {
        if self.remote.is_some() {
            self.navigate_remote(target.to_string());
        } else {
            self.navigate_local(PathBuf::from(
                target.replace('/', std::path::MAIN_SEPARATOR_STR),
            ));
        }
    }

    /// Dispatch a user-typed path from the path bar (`Ctrl+L`) or Omnibox.
    pub(in crate::app) fn navigate_typed_path(&mut self, raw: &str) {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return;
        }
        if crate::share::PeerOpenTarget::from_endpoint(trimmed).is_some()
            || crate::vault::is_vault_locator(trimmed)
            || crate::connect::is_remote_url(trimmed)
        {
            self.navigate_to_location(trimmed);
            return;
        }
        if trimmed == "~"
            || trimmed.starts_with("~/")
            || trimmed.starts_with("~\\")
            || is_local_style(trimmed)
        {
            let expanded = expand_omni_path(trimmed, &self.home, "");
            if !expanded.is_empty() {
                self.navigate_local(PathBuf::from(expanded));
            }
            return;
        }
        if let Some(n) = omni_up_levels(trimmed) {
            self.navigate_up_n(n);
            return;
        }
        if self.remote.is_some() {
            let target = resolve_remote_typed_path(&self.root_path, trimmed);
            if !target.is_empty() {
                self.navigate_remote(target);
            }
        } else {
            let expanded = expand_omni_path(trimmed, &self.home, &self.root_path);
            if !expanded.is_empty() {
                self.navigate_local(PathBuf::from(expanded));
            }
        }
    }

    fn reset_listing_for_scan(&mut self, next_root: String, keep_name_filter: bool) {
        self.read_access.new_scan();
        if let Some(h) = self.scan_handle.take() {
            h.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        self.entries = Vec::new();
        self.view = Vec::new();
        self.tree.rows.clear();
        self.selection = HashSet::new();
        self.last_anchor = None;
        self.cursor = None;
        self.progress = empty_progress();
        self.scan_was_canceled = false;
        self.error_msg = None;
        self.failed_paths = Vec::new();
        self.summary_cache = None;
        self.view_dirty = false;
        self.band_press = None;
        self.band_active = false;
        if !keep_name_filter {
            self.filter.text.clear();
            self.text_draft.clear();
        }
        if self.root_path != next_root {
            self.tree.collapsed.clear();
            self.read_access = Default::default();
        }
        self.root_path = next_root;
    }

    fn start_local_scan_with(
        &mut self,
        root: PathBuf,
        record_history: bool,
        keep_name_filter: bool,
    ) {
        let requested = root.to_string_lossy();
        if self.disconnected_drive(&requested)
            && (keep_name_filter || !self.selecting_drive_root(&requested))
        {
            self.error_msg = Some("Datenträger nicht verbunden".into());
            return;
        }
        if record_history {
            self.push_current_history();
        }
        self.remote = None;
        let root_text = local_path_text(&root);
        self.reset_listing_for_scan(root_text, keep_name_filter);
        self.add_recent(&self.root_path.clone());
        if !keep_name_filter || self.drive_binding.is_none() {
            self.bind_scan_drive();
        }
        self.dirs_first = self
            .dir_sort
            .get(&self.location_key(&self.root_path))
            .copied()
            .unwrap_or(DEFAULT_DIRS_FIRST);
        let (tx, rx) = unbounded();
        let scope = self.scan_scope();
        let handle = start_scan(
            root,
            ScanOpts {
                follow_symlinks: false,
                max_depth: scope.max_depth,
                retention: scope.retention,
            },
            tx,
        );
        self.scan_retention = scope.pruned_with;
        self.scan_truncated = false;
        self.scan_rx = Some(rx);
        self.scan_handle = Some(handle);
        self.scan_running = true;
    }

    fn start_remote_scan_with(
        &mut self,
        target: String,
        record_history: bool,
        keep_name_filter: bool,
        background: bool,
    ) {
        let Some(rs_backend) = self.remote.as_ref().map(|rs| rs.backend.clone()) else {
            return;
        };
        if record_history {
            self.push_current_history();
        }
        let root_text = if target.is_empty() {
            "/".to_string()
        } else {
            target
        };
        self.reset_listing_for_scan(root_text, keep_name_filter);
        if !keep_name_filter || self.drive_binding.is_none() {
            self.bind_scan_drive();
        }
        self.dirs_first = self
            .dir_sort
            .get(&self.location_key(&self.root_path))
            .copied()
            .unwrap_or(DEFAULT_DIRS_FIRST);
        let (tx, rx) = unbounded();
        let scope = self.scan_scope();
        let handle = if background {
            crate::rscan::start_scan_backend_with(
                Box::new(move || crate::daemon::job_handle(&rs_backend)),
                self.root_path.clone(),
                scope.max_depth,
                scope.retention,
                tx,
            )
        } else {
            crate::rscan::start_scan_backend(
                rs_backend,
                self.root_path.clone(),
                scope.max_depth,
                scope.retention,
                tx,
            )
        };
        self.scan_retention = scope.pruned_with;
        self.scan_truncated = false;
        self.scan_rx = Some(rx);
        self.scan_handle = Some(handle);
        self.scan_running = true;
    }

    pub(in crate::app) fn navigate_up(&mut self) {
        if self.root_path.is_empty() {
            return;
        }
        if self.remote.is_some() {
            if let Some(parent) = remote_parent_n(&self.root_path, 1) {
                self.navigate_remote(parent);
            }
            return;
        }
        let p = PathBuf::from(self.root_path.replace('/', std::path::MAIN_SEPARATOR_STR));
        if let Some(parent) = p.parent() {
            let parent_buf = parent.to_path_buf();
            if !parent_buf.as_os_str().is_empty() {
                self.navigate_local(parent_buf);
            }
        }
    }

    pub(in crate::app) fn navigate_back(&mut self) {
        if let Some(prev) = self.history.pop() {
            self.forward.push(NavEntry {
                path: self.root_path.clone(),
                remote: self.remote.clone(),
            });
            self.apply_nav_entry(prev);
        }
    }

    pub(in crate::app) fn navigate_forward(&mut self) {
        if let Some(next) = self.forward.pop() {
            self.history.push(NavEntry {
                path: self.root_path.clone(),
                remote: self.remote.clone(),
            });
            self.apply_nav_entry(next);
        }
    }

    fn apply_nav_entry(&mut self, entry: NavEntry) {
        if entry.path.is_empty() && entry.remote.is_none() {
            self.show_landing_page();
            return;
        }
        if let Some(remote) = entry.remote {
            self.remote = Some(remote);
            self.start_remote_scan_with(entry.path, false, false, false);
        } else {
            let p = PathBuf::from(entry.path.replace('/', std::path::MAIN_SEPARATOR_STR));
            self.start_local_scan_with(p, false, false);
        }
    }

    pub(in crate::app) fn rescan(&mut self) {
        self.rescan_with(false);
    }

    /// [`Self::rescan`] after background work ended (a transfer, a delete).
    pub(in crate::app) fn rescan_background(&mut self) {
        self.rescan_with(true);
    }

    fn rescan_with(&mut self, background: bool) {
        if self.root_path.is_empty() {
            return;
        }
        if let Some(rs) = &self.remote {
            rs.backend.invalidate_cache();
            let target = self.root_path.clone();
            self.start_remote_scan_with(target, false, true, background);
            return;
        }
        let p = PathBuf::from(self.root_path.replace('/', std::path::MAIN_SEPARATOR_STR));
        self.start_local_scan_with(p, false, true);
    }

    pub(in crate::app) fn cancel_scan(&mut self) {
        self.read_access.invalidate_partial();
        if let Some(h) = self.scan_handle.take() {
            h.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        if self.scan_rx.is_some() {
            self.scan_was_canceled = true;
            self.scan_running = true;
            self.notice = Some((
                "⚠ Scan-Abbruch angefordert; bereits geladene Ergebnisse bleiben sichtbar.".into(),
                std::time::Instant::now(),
            ));
        } else {
            self.scan_running = false;
        }
    }

    /// Run a recursive name search SERVER-SIDE (the SSH agent) under the current
    /// remote folder, replacing the listing with the streamed matches.
    pub(in crate::app) fn run_remote_search(&mut self, query: String) {
        let backend = match self.remote.as_ref() {
            Some(rs) if rs.backend.supports_search() => rs.backend.clone(),
            _ => return,
        };
        if query.trim().is_empty() || self.root_path.is_empty() {
            return;
        }
        if self.filter.text_mode == TextMode::Regex {
            self.notice = Some((
                "Server-Suche unterstützt kein RegExp — bitte „enthält“ oder „Glob“.".to_string(),
                std::time::Instant::now(),
            ));
            return;
        }
        if let Some(h) = self.scan_handle.take() {
            h.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        let spec = crate::agent_proto::SearchSpec {
            query: query.trim().to_string(),
            glob: self.filter.text_mode == TextMode::Glob,
            min_size: 0,
            max_size: 0,
            max_results: 100_000,
            want_dirs: self.filter.include_dirs,
        };
        self.entries = Vec::new();
        self.view = Vec::new();
        self.tree.rows.clear();
        self.selection = HashSet::new();
        self.last_anchor = None;
        self.cursor = None;
        self.progress = empty_progress();
        self.scan_was_canceled = false;
        self.scan_retention = None;
        self.scan_truncated = false;
        self.error_msg = None;
        self.failed_paths = Vec::new();
        self.summary_cache = None;
        self.view_dirty = false;
        self.recursive = false;
        self.filter.text.clear();
        self.text_draft.clear();
        let (tx, rx) = unbounded();
        let handle = crate::rscan::start_search_backend(backend, self.root_path.clone(), spec, tx);
        self.scan_rx = Some(rx);
        self.scan_handle = Some(handle);
        self.scan_running = true;
        self.notice = Some((
            "Server-Suche läuft…".to_string(),
            std::time::Instant::now(),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_parent_and_typed_paths_preserve_literal_backslashes() {
        assert_eq!(
            remote_parent_n("/srv/ordner\\mit\\backslash/kind", 1),
            Some("/srv/ordner\\mit\\backslash".to_string())
        );
        assert_eq!(
            remote_parent_n("/srv/ordner\\mit\\backslash", 1),
            Some("/srv".to_string())
        );
        assert_eq!(remote_parent_n("/srv", 1), Some("/".to_string()));
        assert_eq!(remote_parent_n("/", 1), None);

        assert_eq!(
            resolve_remote_typed_path("/srv/a\\b", "unter\\name"),
            "/srv/a\\b/unter\\name"
        );
        assert_eq!(
            resolve_remote_typed_path("/srv/a\\b/c", "../d\\e"),
            "/srv/a\\b/d\\e"
        );
    }
}
