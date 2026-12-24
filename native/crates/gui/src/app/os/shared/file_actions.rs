use super::prelude::*;
use super::*;

#[path = "file_actions_dialogs.rs"]
mod file_actions_dialogs;

impl App {
    /// The path the keyboard actions should act on: cursor first, else the
    /// first selected entry.
    pub(in crate::app) fn focus_path(&self) -> Option<String> {
        self.cursor.as_ref().map(|p| p.to_string()).or_else(|| {
            self.selection
                .iter()
                .next()
                .map(|k| sel_key_path(k).to_string())
        })
    }

    /// A cursor is only a path. Resolve it *within* the selection, whose
    /// keys also distinguish same-name objects on ID-based backends.
    pub(in crate::app) fn selected_action_entry(&self) -> Option<&FileEntry> {
        if self.selection.is_empty() {
            return None;
        }
        if self.selection.len() == 1 {
            let key = self.selection.iter().next()?;
            let path = sel_key_path(key);
            return self
                .entries
                .iter()
                .find(|entry| entry.path.as_ref() == path && &entry.key() == key);
        }
        let mut first = None;
        let mut focused = None;
        for entry in &self.entries {
            let at_cursor = self.cursor.as_ref() == Some(&entry.path);
            if first.is_some() && !at_cursor {
                continue;
            }
            let key = entry.key();
            if !self.selection.contains(&key) {
                continue;
            }
            if self.cursor.is_none() {
                return Some(entry);
            }
            first.get_or_insert(entry);
            if at_cursor {
                if self.last_anchor.as_ref() == Some(&key) {
                    return Some(entry);
                }
                focused.get_or_insert(entry);
            }
        }
        focused.or(first)
    }

    /// Invert the selection within the current view.
    pub(in crate::app) fn invert_selection(&mut self) {
        let mut new: HashSet<Arc<str>> = HashSet::new();
        for &(i, _) in &self.tree.rows {
            let k = self.entries[i].key();
            if !self.selection.contains(&k) {
                new.insert(k);
            }
        }
        self.selection = new;
        self.cursor = None;
    }

    pub(in crate::app) fn star_current_folder(&mut self) {
        if self.root_path.is_empty() {
            return;
        }
        let key = self.location_key(&self.root_path);
        self.toggle_favorite(&key);
    }

    pub(in crate::app) fn open_rename(&mut self) {
        if self.selection.len() != 1 {
            self.notice = Some((
                "Zum Umbenennen genau einen Eintrag auswählen".to_string(),
                std::time::Instant::now(),
            ));
            return;
        }
        let Some(selected) = self.selection.iter().next() else {
            return;
        };
        let p = sel_key_path(selected).to_string();
        let name = p.rsplit('/').next().unwrap_or("").to_string();
        self.rename_open = Some((p, name));
        self.rename_focus = true;
    }

    pub(in crate::app) fn create_new_folder(&mut self) {
        if self.root_path.is_empty() {
            return;
        }
        // Remote view → create via the backend (off the UI thread).
        if let Some(rs) = &self.remote {
            if self.remote_op_rx.is_some() {
                return;
            }
            let backend = rs.backend.clone();
            let base = self.root_path.trim_end_matches('/').to_string();
            let (tx, rx) = unbounded();
            let spawn = std::thread::Builder::new()
                .name("remote-mkdir".into())
                .spawn(move || {
                    let result = (|| -> Result<String, String> {
                        let name = find_remote_unique_name(&*backend, &base, |index| {
                            if index == 1 {
                                "Neuer Ordner".to_string()
                            } else {
                                format!("Neuer Ordner ({index})")
                            }
                        })?;
                        let path = rjoin(&base, &name);
                        backend
                            .mkdir_all(&path)
                            .map_err(|error| format!("Ordner erstellen: {error}"))?;
                        Ok(format!("✓ Ordner erstellt: {name}"))
                    })();
                    let _ = tx.send(result);
                });
            match spawn {
                Ok(_) => {
                    self.remote_op_rx = Some(rx);
                    self.notice = Some((
                        "Ordner wird erstellt…".to_string(),
                        std::time::Instant::now(),
                    ));
                }
                Err(error) => {
                    self.remote_op_rx = None;
                    self.error_msg = Some(format!(
                        "Remote-Ordnererstellung konnte nicht gestartet werden: {error}"
                    ));
                }
            }
            return;
        }
        let base = PathBuf::from(self.root_path.replace('/', std::path::MAIN_SEPARATOR_STR));
        let mut target = base.join("Neuer Ordner");
        let mut i = 2;
        while target.exists() {
            target = base.join(format!("Neuer Ordner ({})", i));
            i += 1;
        }
        match std::fs::create_dir(&target) {
            Ok(_) => {
                self.rescan();
                self.notice = Some((
                    format!(
                        "✓ Ordner erstellt: {}",
                        target
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_default()
                    ),
                    std::time::Instant::now(),
                ));
            }
            Err(e) => self.error_msg = Some(format!("Ordner erstellen: {}", e)),
        }
    }

    /// Create a new empty editable file (`base.ext`) in the current folder, with
    /// a unique name. Local: created + opened for editing. Remote: created via
    /// the backend off-thread (open it afterwards by double-click).
    pub(in crate::app) fn create_new_file(&mut self, base: &str, ext: &str) {
        if self.root_path.is_empty() {
            return;
        }
        // Remote view → create via the backend (threaded).
        if let Some(rs) = &self.remote {
            if self.remote_op_rx.is_some() {
                return;
            }
            let backend = rs.backend.clone();
            let root = self.root_path.trim_end_matches('/').to_string();
            let (base, ext) = (base.to_string(), ext.to_string());
            let (tx, rx) = unbounded();
            let spawn = std::thread::Builder::new()
                .name("remote-newfile".into())
                .spawn(move || {
                    use std::io::Write;
                    let result = (|| -> Result<String, String> {
                        let name = find_remote_unique_name(&*backend, &root, |index| {
                            if index == 1 {
                                format!("{base}.{ext}")
                            } else {
                                format!("{base} ({index}).{ext}")
                            }
                        })?;
                        let path = rjoin(&root, &name);
                        let staged = crate::vfs::unique_staging_path(&*backend, &path, "new-file")
                            .map_err(|error| error.to_string())?;
                        let result = (|| {
                            let mut writer = backend
                                .open_write(&staged)
                                .map_err(|error| error.to_string())?;
                            writer.flush().map_err(|error| error.to_string())?;
                            drop(writer);
                            backend
                                .rename_no_replace(&staged, &path)
                                .map_err(|error| error.to_string())
                        })();
                        if let Err(error) = result {
                            let _ = backend.remove_file(&staged);
                            return Err(error);
                        }
                        Ok(format!("✓ Datei erstellt: {name}"))
                    })();
                    let _ = tx.send(result.map_err(|error| format!("Datei erstellen: {error}")));
                });
            match spawn {
                Ok(_) => {
                    self.remote_op_rx = Some(rx);
                    self.notice = Some((
                        "Datei wird erstellt…".to_string(),
                        std::time::Instant::now(),
                    ));
                }
                Err(error) => {
                    self.remote_op_rx = None;
                    self.error_msg = Some(format!(
                        "Remote-Dateierstellung konnte nicht gestartet werden: {error}"
                    ));
                }
            }
            return;
        }
        // Local view.
        let base_dir = PathBuf::from(self.root_path.replace('/', std::path::MAIN_SEPARATOR_STR));
        let created = (1..=10_000).find_map(|index| {
            let target = if index == 1 {
                base_dir.join(format!("{base}.{ext}"))
            } else {
                base_dir.join(format!("{base} ({index}).{ext}"))
            };
            match std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&target)
            {
                Ok(file) => Some(Ok((target, file))),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => None,
                Err(error) => Some(Err(error)),
            }
        });
        match created.unwrap_or_else(|| {
            Err(std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                "Kein freier Dateiname nach 10.000 Versuchen",
            ))
        }) {
            Ok((target, _file)) => {
                self.rescan();
                let nm = target
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                self.notice = Some((
                    format!("✓ Datei erstellt: {}", nm),
                    std::time::Instant::now(),
                ));
                self.open_path(&target.to_string_lossy().replace('\\', "/"));
            }
            Err(e) => self.error_msg = Some(format!("Datei erstellen: {}", e)),
        }
    }

    pub(in crate::app) fn move_cursor_to(&mut self, pos: usize, shift: bool) {
        if self.view.is_empty() {
            return;
        }
        let pos = pos.min(self.view.len() - 1);
        let path = self.entries[self.view[pos].0].path.clone();
        let key = self.entries[self.view[pos].0].key();
        if shift {
            if let Some(anchor) = self.last_anchor.clone() {
                if let Some(a) = self
                    .view
                    .iter()
                    .position(|&(i, _)| self.entries[i].key() == anchor)
                {
                    let (lo, hi) = if a < pos { (a, pos) } else { (pos, a) };
                    self.selection.clear();
                    for r in lo..=hi {
                        self.selection.insert(self.entries[self.view[r].0].key());
                    }
                } else {
                    self.selection.clear();
                    self.selection.insert(key.clone());
                    self.last_anchor = Some(key.clone());
                }
            } else {
                self.selection.clear();
                self.selection.insert(key.clone());
                self.last_anchor = Some(key.clone());
            }
        } else {
            self.selection.clear();
            self.selection.insert(key.clone());
            self.last_anchor = Some(key.clone());
        }
        self.cursor = Some(path);
        self.pending_scroll_row = Some(pos);
    }

    pub(in crate::app) fn cursor_pos_in_view(&self) -> Option<usize> {
        let c = self.cursor.as_ref()?;
        self.view
            .iter()
            .position(|&(i, _)| self.entries[i].path == *c)
    }

    pub(in crate::app) fn move_cursor(&mut self, delta: isize, shift: bool) {
        if self.view.is_empty() {
            return;
        }
        let next = match self.cursor_pos_in_view() {
            Some(c) => (c as isize + delta).clamp(0, self.view.len() as isize - 1) as usize,
            None => {
                if delta >= 0 {
                    0
                } else {
                    self.view.len() - 1
                }
            }
        };
        self.move_cursor_to(next, shift);
    }

    pub(in crate::app) fn type_to_jump(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        if self.type_jump_at.elapsed().as_millis() > 800 {
            self.type_jump.clear();
        }
        self.type_jump.push_str(&text.to_lowercase());
        self.type_jump_at = Instant::now();
        let needle = self.type_jump.clone();
        if let Some(pos) = self
            .view
            .iter()
            .position(|&(i, _)| self.entries[i].name.to_lowercase().starts_with(&needle))
        {
            self.move_cursor_to(pos, false);
        }
    }
}
