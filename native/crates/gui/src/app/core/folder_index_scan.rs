use crate::app::prelude::*;
use crate::app::*;

impl App {
    // ─── Folder index lifecycle ─────────────────────────────────────────
    pub(in crate::app) fn start_index_build(&mut self) {
        self.start_index_build_with(false);
    }

    pub(in crate::app) fn verify_loaded_optical_index(&mut self) {
        self.start_index_build_with(true);
    }

    fn start_index_build_with(&mut self, only_loaded_optical: bool) {
        if !self.drive_index_ready() {
            self.notice = Some((
                "Laufwerksbestand wird gelesen; Indexaufbau danach erneut starten.".into(),
                Instant::now(),
            ));
            return;
        }
        if self.index_building {
            return;
        }
        if self.index_save_active() {
            self.notice = Some((
                "Ordnerindex wird gerade gespeichert; Aufbau danach erneut starten.".to_string(),
                std::time::Instant::now(),
            ));
            return;
        }
        if let Some(c) = self.index_cancel.take() {
            c.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        self.capture_index_drives();
        self.index_building = true;
        self.index_progress = 0;
        self.index_progress_path = String::new();
        let roots: Vec<PathBuf> = if self.drives.is_empty() {
            vec![self.home.clone()]
        } else {
            self.drives.iter().map(PathBuf::from).collect()
        };
        let (tx, rx) = crossbeam_channel::unbounded();
        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let started = if only_loaded_optical {
            crate::app::optical_index::verify_loaded_async(
                roots,
                folder_index_path(),
                self.folder_index.clone(),
                tx,
                cancel.clone(),
            )
        } else {
            crate::app::optical_index::build_async(
                roots,
                folder_index_path(),
                self.folder_index.clone(),
                tx,
                cancel.clone(),
                true,
            )
        };
        match started {
            Ok(()) => {
                self.index_rx = Some(rx);
                self.index_cancel = Some(cancel);
            }
            Err(error) => {
                self.index_building = false;
                self.index_rx = None;
                self.index_cancel = None;
                self.error_msg = Some(format!(
                    "Ordnerindex-Worker konnte nicht gestartet werden: {error}"
                ));
            }
        }
    }

    pub(in crate::app) fn cancel_index_build(&mut self) {
        if let Some(c) = self.index_cancel.as_ref() {
            c.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        if self.index_building {
            self.notice = Some((
                "Index-Abbruch angefordert; der vorhandene Index bleibt erhalten.".to_string(),
                std::time::Instant::now(),
            ));
        }
    }

    pub(in crate::app) fn drain_index(&mut self) {
        let rx = match self.index_rx.take() {
            Some(r) => r,
            None => return,
        };
        let mut keep_receiver = true;
        for _ in 0..16 {
            match rx.try_recv() {
                Ok(IndexMsg::Progress { count, current }) => {
                    self.index_progress = count;
                    self.index_progress_path = current;
                }
                Ok(IndexMsg::Complete(idx)) => {
                    if self.drive_state.index_obsolete {
                        self.index_dirty = true;
                        self.finish_index_worker();
                        keep_receiver = false;
                        break;
                    }
                    self.folder_index = idx;
                    self.finish_index_worker();
                    keep_receiver = false;
                    if !self.folder_search_query.is_empty() {
                        self.run_folder_search();
                    }
                    self.notice = Some((
                        format!("✓ Index gebaut: {} Ordner", self.folder_index.len()),
                        std::time::Instant::now(),
                    ));
                    break;
                }
                Ok(IndexMsg::Canceled) => {
                    self.finish_index_worker();
                    keep_receiver = false;
                    self.notice = Some((
                        "Indexaufbau abgebrochen; der vorhandene Index bleibt erhalten."
                            .to_string(),
                        std::time::Instant::now(),
                    ));
                    break;
                }
                Ok(IndexMsg::Failed(error)) => {
                    self.finish_index_worker();
                    keep_receiver = false;
                    self.error_msg = Some(format!("Ordnerindex fehlgeschlagen: {error}"));
                    break;
                }
                Err(crossbeam_channel::TryRecvError::Empty) => break,
                Err(crossbeam_channel::TryRecvError::Disconnected) => {
                    self.finish_index_worker();
                    keep_receiver = false;
                    self.error_msg =
                        Some("Ordnerindex-Worker wurde ohne Abschlussmeldung beendet.".to_string());
                    break;
                }
            }
        }
        if keep_receiver {
            self.index_rx = Some(rx);
        }
    }

    fn finish_index_worker(&mut self) {
        self.index_building = false;
        self.index_cancel = None;
        self.index_progress_path.clear();
    }

    /// Two-stage search: fuzzy scoring runs synchronously (pure CPU, fast),
    /// then a background thread stats the candidates and re-ranks by mtime —
    /// disk I/O never blocks the UI thread.
    pub(in crate::app) fn run_folder_search(&mut self) {
        self.folder_search_seq = self.folder_search_seq.wrapping_add(1);
        if self.folder_search_query.is_empty() || self.folder_index.is_empty() {
            self.folder_search_results.clear();
            self.folder_search_rx = None;
            return;
        }
        let scored = self
            .folder_index
            .search_scored(&self.folder_search_query, 90);
        // Provisional, score-only results shown immediately
        self.folder_search_results = scored.iter().take(30).cloned().collect();
        let seq = self.folder_search_seq;
        let (tx, rx) = unbounded();
        match std::thread::Builder::new()
            .name("search-rank".into())
            .spawn(move || {
                let ranked = crate::folder_index::stat_and_rank(scored, 30);
                let _ = tx.send((seq, ranked));
            }) {
            Ok(_) => self.folder_search_rx = Some(rx),
            Err(error) => {
                self.folder_search_rx = None;
                self.error_msg = Some(format!(
                    "Ordnersuche-Ranking konnte nicht gestartet werden: {error}"
                ));
            }
        }
    }

    pub(in crate::app) fn drain_folder_search(&mut self) {
        let mut done = false;
        let mut disconnected = false;
        if let Some(rx) = self.folder_search_rx.as_ref() {
            loop {
                match rx.try_recv() {
                    Ok((seq, ranked)) => {
                        if seq == self.folder_search_seq {
                            self.folder_search_results = ranked;
                            done = true;
                        }
                    }
                    Err(crossbeam_channel::TryRecvError::Empty) => break,
                    Err(crossbeam_channel::TryRecvError::Disconnected) => {
                        disconnected = !done;
                        break;
                    }
                }
            }
        }
        if done || disconnected {
            self.folder_search_rx = None;
        }
        if disconnected {
            self.error_msg = Some("Ordnersuche-Ranking wurde ohne Ergebnis beendet.".to_string());
        }
    }
}
