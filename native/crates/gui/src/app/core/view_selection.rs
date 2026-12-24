use super::prelude::*;
use super::*;
use selection_target::{Object, Place, Reveal};
use std::time::Duration;

#[path = "selection_target.rs"]
pub(in crate::app) mod selection_target;
#[path = "selection_properties.rs"]
pub(in crate::app) mod selection_properties;

/// Cost of the last view rebuild in nanoseconds, stored by `recompute_view`.
static LAST_VIEW_REBUILD_NANOS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// A rebuild during a running scan waits this many times the cost of the last
/// one: rebuilds then take about a tenth of the time, whatever the size of the tree.
const VIEW_REBUILD_GAP_FACTOR: u32 = 10;
/// Floor of that gap, so that cheap rebuilds do not run on every frame.
const VIEW_REBUILD_MIN_GAP: Duration = Duration::from_millis(50);

/// The gap a rebuild of the view during a running scan waits after the last
/// rebuild, from the measured cost of that rebuild.
pub(in crate::app) fn view_rebuild_gap() -> Duration {
    view_rebuild_gap_for(Duration::from_nanos(
        LAST_VIEW_REBUILD_NANOS.load(std::sync::atomic::Ordering::Relaxed),
    ))
}

/// The gap that follows a rebuild which took `cost`.
pub(in crate::app) fn view_rebuild_gap_for(cost: Duration) -> Duration {
    VIEW_REBUILD_MIN_GAP.max(cost.saturating_mul(VIEW_REBUILD_GAP_FACTOR))
}

impl App {
    /// Rebuilds the view rows and records how long the rebuild took.
    pub(in crate::app) fn recompute_view(&mut self) {
        let started = Instant::now();
        // The omnibox clears its filter immediately after a command. Keep
        // an already requested cursor scroll on the same object, not row N.
        let scroll = self
            .pending_scroll_row
            .and_then(|row| self.view.get(row))
            .and_then(|&(index, _)| self.entries.get(index))
            .filter(|entry| {
                self.cursor.as_ref() == Some(&entry.path) && self.selection.contains(&entry.key())
            })
            .map(Object::entry);
        self.rebuild_view_rows();
        if let Some(object) = selection_target::completed_reveal(self) {
            self.mark_revealed_object(&object);
        } else if let Some(object) = scroll {
            self.pending_scroll_row = object.position(&self.view, &self.entries);
        }
        let cost = u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX);
        LAST_VIEW_REBUILD_NANOS.store(cost, std::sync::atomic::Ordering::Relaxed);
    }

    fn rebuild_view_rows(&mut self) {
        let prefix = self.root_prefix();
        let cf = CompiledFilter::compile(&self.filter);
        let key = self.sort_key;
        let dir = self.sort_dir;
        let dirs_first = self.dirs_first;
        self.summary_cache = None;
        self.sel_size_cache = (usize::MAX, usize::MAX, 0);
        self.view_dirty = false;

        // ─── Flat mode: contents of current dir only ──────────────────────
        if !self.recursive {
            let mut rows: Vec<(usize, u32)> = (0..self.entries.len())
                .filter(|&i| {
                    let e = &self.entries[i];
                    e.depth > 0 && cf.matches(e, &prefix)
                })
                .map(|i| (i, 0u32))
                .collect();
            let entries = &self.entries;
            rows.sort_unstable_by(|&(a, _), &(b, _)| {
                compare_entries(&entries[a], &entries[b], key, dir, dirs_first)
            });
            self.tree.rows = rows.clone();
            self.view = rows;
            self.reconcile_result_selection();
            self.last_view_recompute = Instant::now();
            return;
        }

        self.tree.rows =
            super::recursive_tree::result_rows(&self.entries, &prefix, &self.filter, |a, b| {
                compare_entries(&self.entries[a], &self.entries[b], key, dir, dirs_first)
            });
        self.view = self.tree.displayed(&self.entries);
        self.reconcile_result_selection();
        self.last_view_recompute = Instant::now();
    }

    fn reconcile_result_selection(&mut self) {
        if !self.selection.is_empty() {
            self.selection = self
                .tree
                .rows
                .iter()
                .map(|&(index, _)| self.entries[index].key())
                .filter(|key| self.selection.contains(key))
                .collect();
        }
    }

    // ─── Selection / actions ────────────────────────────────────────────

    pub(in crate::app) fn select_all(&mut self) {
        self.selection = self
            .tree
            .rows
            .iter()
            .map(|&(i, _)| self.entries[i].key())
            .collect();
    }

    pub(in crate::app) fn copy_paths_to_clipboard(&self, ctx: &egui::Context) {
        if !self.selection.is_empty() {
            ctx.copy_text(Place::from(self.remote.as_ref()).paths_for_copy(
                self.selection.iter().map(|key| sel_key_path(key)),
                local_path_line_ending(),
                format_local_path_for_copy,
            ));
        }
    }

    pub(in crate::app) fn external_drop_overlay_hint(
        &self,
        shift_held: bool,
    ) -> selection_target::DropOverlayHint {
        let target = self
            .drop_target()
            .and_then(|_| self.tab_place(self.active_tab));
        let read_only = Place::from(self.remote.as_ref()).read_only();
        selection_target::DropOverlayHint::external(target, shift_held, read_only)
    }

    /// Quick Share receipts are local even if a remote tab has focus.
    pub(in crate::app) fn open_in_explorer(&self, path: &str) {
        if selection_target::local_shell_path(path) {
            reveal_path_in_file_manager(path);
        }
    }

    /// Keyboard and omnibox actions share location and object resolution.
    /// The omnibox may also reveal the folder itself without a selection.
    pub(in crate::app) fn reveal_selection(&mut self) {
        selection_target::forget_reveal();
        let object = match self.selected_action_entry() {
            Some(entry) => Object::entry(entry),
            None if !self.selection.is_empty() => {
                self.error_msg = Some("Der ausgewählte Eintrag ist nicht mehr verfügbar.".into());
                return;
            }
            None if self.root_path.is_empty() => return,
            None => self
                .entries
                .iter()
                .find(|entry| entry.depth == 0 && entry.path.as_ref() == self.root_path.as_str())
                .map(Object::entry)
                .unwrap_or_else(|| Object::folder(&self.root_path)),
        };
        match Place::from(self.remote.as_ref()).reveal(&self.root_path, &object.path) {
            Some(Reveal::Local) => self.open_in_explorer(&object.path),
            Some(Reveal::Current) => self.mark_revealed_object(&object),
            Some(Reveal::Root) => {}
            Some(Reveal::Parent(parent)) => {
                // Never re-enter through typed-path expansion or a connector.
                // navigate_remote reuses this tab's live handle.
                if self.remote.is_none() {
                    self.error_msg = Some("Verbindung nicht mehr verfügbar.".into());
                    return;
                }
                self.pending_scroll_row = None;
                self.navigate_remote(parent.clone());
                if !selection_target::defer_reveal(self, parent, object) {
                    self.error_msg.get_or_insert_with(|| {
                        "Der übergeordnete Ordner konnte nicht geöffnet werden.".into()
                    });
                }
            }
            None => {
                self.error_msg = Some("Der Ort kann nicht sicher angezeigt werden.".into());
            }
        }
    }

    fn mark_revealed_object(&mut self, object: &Object) {
        if let Some(row) = object.position(&self.view, &self.entries) {
            self.move_cursor_to(row, false);
        } else {
            // Preserve a more specific scan error, e.g. missing read access.
            let reason = self
                .failed_paths
                .iter()
                .find(|(path, _)| path == &self.root_path || path.as_str() == object.path.as_ref());
            self.error_msg.get_or_insert_with(|| match reason {
                Some((path, cause)) => {
                    format!("Ordner oder Eintrag nicht lesbar: {path} – {cause}")
                }
                None => format!("Eintrag nicht eindeutig sichtbar: {}", object.path),
            });
        }
    }

    pub(in crate::app) fn show_selection_properties(&mut self, ctx: &egui::Context) {
        let Some(entry) = self.selected_action_entry() else {
            return;
        };
        let place = Place::from(self.remote.as_ref());
        if selection_properties::use_native(place, properties_support()) {
            if selection_target::local_shell_path(&entry.path) {
                selection_properties::close(ctx);
                show_properties_for_path(&entry.path);
            } else {
                self.error_msg = Some("Eigenschaften: kein lokaler Pfad.".into());
            }
        } else {
            selection_properties::open(ctx, entry, place);
        }
    }

    /// Open a file with its associated application.
    pub(in crate::app) fn open_path(&self, path: &str) {
        open_local_path(path, OpenMode::Default);
    }

    /// Show the native Windows "Open with…" chooser for a file (the `openas`
    /// shell verb). Remote files are downloaded to a temp copy first (see
    /// `open_file`), so this always runs on a real local path.
    pub(in crate::app) fn open_with_path(&self, path: &str) {
        open_local_path(path, OpenMode::With);
    }

    pub(in crate::app) fn launch_for_edit(
        &self,
        path: &str,
        mode: OpenMode,
    ) -> Option<EditProcess> {
        launch_local_for_edit(path, mode)
    }

    pub(in crate::app) fn open_selection(&mut self) {
        let targets: Vec<(String, String, bool, Option<String>)> = self
            .entries
            .iter()
            .filter(|e| self.selection.contains(&e.key()))
            .map(|e| {
                (
                    e.path.to_string(),
                    e.name.to_string(),
                    e.is_dir,
                    e.id.as_ref().map(|s| s.to_string()),
                )
            })
            .collect();
        if targets.len() == 1 && targets[0].2 {
            self.navigate_in_current_backend(&targets[0].0);
            return;
        }
        for (p, name, _, id) in targets.into_iter().filter(|(_, _, d, _)| !*d).take(10) {
            self.open_file(p, name, id, OpenMode::Default);
        }
    }

    /// True when the selection is exactly one folder — the case where Enter /
    /// `open_selection` navigates into it instead of opening files.
    pub(in crate::app) fn selection_single_dir(&self) -> bool {
        let mut it = self
            .entries
            .iter()
            .filter(|e| self.selection.contains(&e.key()));
        match (it.next(), it.next()) {
            (Some(e), None) => e.is_dir,
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{view_rebuild_gap_for, VIEW_REBUILD_MIN_GAP};
    use std::time::Duration;

    #[test]
    fn abgleich_task_view_rebuild_gap_follows_the_measured_cost() {
        assert_eq!(view_rebuild_gap_for(Duration::ZERO), VIEW_REBUILD_MIN_GAP);
        assert_eq!(
            view_rebuild_gap_for(Duration::from_millis(4)),
            Duration::from_millis(50)
        );
        assert_eq!(
            view_rebuild_gap_for(Duration::from_millis(40)),
            Duration::from_millis(400)
        );
    }
}
