//! Pure cleanup report value and CLI/GUI summary formatting after removing an
//! endpoint, Direct contact or Share room.

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CleanupReport {
    pub favorites_removed: usize,
    pub dir_sort_removed: usize,
    pub mounts_stopped: usize,
    /// Open GUI tabs on the removed endpoint that were closed.
    pub tabs_closed: usize,
    /// The mount daemon could not be asked; mounts may remain.
    pub mount_error: Option<String>,
    pub file_errors: Vec<String>,
    /// Names of sync jobs that still reference the removed endpoint.
    pub orphaned_sync_jobs: Vec<String>,
}

impl CleanupReport {
    /// One-line suffix for CLI output.
    pub fn summary_suffix(&self) -> String {
        let mut parts = Vec::new();
        if self.favorites_removed > 0 {
            parts.push(format!("favorites removed={}", self.favorites_removed));
        }
        if self.dir_sort_removed > 0 {
            parts.push(format!("folder prefs removed={}", self.dir_sort_removed));
        }
        if self.mounts_stopped > 0 {
            parts.push(format!("mounts stopped={}", self.mounts_stopped));
        }
        if let Some(error) = &self.mount_error {
            parts.push(format!("mounts not checked: {error}"));
        }
        for error in &self.file_errors {
            parts.push(error.clone());
        }
        if !self.orphaned_sync_jobs.is_empty() {
            parts.push(format!(
                "orphaned sync jobs kept: {}",
                self.orphaned_sync_jobs.join(", ")
            ));
        }
        if parts.is_empty() {
            String::new()
        } else {
            format!("; {}", parts.join("; "))
        }
    }

    /// Human-readable lines for the GUI notice / error surface.
    pub fn summary_lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        if self.favorites_removed > 0 {
            lines.push(format!("{} Favorit(en) entfernt", self.favorites_removed));
        }
        if self.dir_sort_removed > 0 {
            lines.push(format!(
                "{} Ordner-Einstellung(en) entfernt",
                self.dir_sort_removed
            ));
        }
        if self.mounts_stopped > 0 {
            lines.push(format!("{} Laufwerk(e) getrennt", self.mounts_stopped));
        }
        if self.tabs_closed > 0 {
            lines.push(format!("{} Tab(s) geschlossen", self.tabs_closed));
        }
        if let Some(error) = &self.mount_error {
            lines.push(format!("Laufwerke nicht geprueft: {error}"));
        }
        lines.extend(self.file_errors.iter().cloned());
        if !self.orphaned_sync_jobs.is_empty() {
            lines.push(format!(
                "Verwaiste Sync-Jobs behalten: {}",
                self.orphaned_sync_jobs.join(", ")
            ));
        }
        lines
    }
}
