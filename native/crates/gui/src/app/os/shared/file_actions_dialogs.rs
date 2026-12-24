use crate::app::prelude::*;
use crate::app::*;

pub(in crate::app) fn remote_renamed_path(old_fwd: &str, draft: &str) -> String {
    let trimmed = old_fwd.trim_end_matches('/');
    match trimmed.rsplit_once('/') {
        Some(("", _)) => format!("/{draft}"),
        Some((parent, _)) => format!("{parent}/{draft}"),
        None => {
            if old_fwd.starts_with('/') {
                format!("/{draft}")
            } else {
                draft.to_string()
            }
        }
    }
}

impl App {
    pub(in crate::app) fn confirm_rename(&mut self) {
        let (path, draft) = match self.rename_open.take() {
            Some(v) => v,
            None => return,
        };
        let draft = draft.trim().to_string();
        if draft.is_empty() {
            return;
        }
        if draft == "." || draft == ".." {
            self.error_msg = Some("Name darf nicht „.“ oder „..“ sein.".to_string());
            return;
        }
        // Remote view → rename via the backend (off the UI thread).
        if let Some(rs) = &self.remote {
            if draft.contains('/') || draft.contains('\\') {
                self.error_msg = Some("Name darf keine Schrägstriche enthalten.".to_string());
                return;
            }
            let old_fwd = path.clone();
            let new_fwd = remote_renamed_path(&old_fwd, &draft);
            if new_fwd == old_fwd || self.remote_op_rx.is_some() {
                return;
            }
            let backend = rs.backend.clone();
            let (tx, rx) = unbounded();
            let spawn = std::thread::Builder::new()
                .name("remote-rename".into())
                .spawn(move || {
                    let result = backend
                        .rename_no_replace(&old_fwd, &new_fwd)
                        .map(|_| format!("✓ Umbenannt: {}", draft))
                        .map_err(|error| format!("Ziel sicher umbenennen: {error}"));
                    let _ = tx.send(result);
                });
            match spawn {
                Ok(_) => self.remote_op_rx = Some(rx),
                Err(error) => {
                    self.remote_op_rx = None;
                    self.error_msg = Some(format!(
                        "Remote-Umbenennen konnte nicht gestartet werden: {error}"
                    ));
                }
            }
            return;
        }
        if local_names_follow_win32_rules() {
            if let Some(issue) = win32_name_issue(&draft) {
                self.error_msg = Some(format!(
                    "Name „{draft}“ ist unter Windows nicht zulässig ({}).",
                    issue.label_de()
                ));
                return;
            }
        }
        let old = PathBuf::from(path.replace('/', std::path::MAIN_SEPARATOR_STR));
        let new = match old.parent() {
            Some(p) => p.join(&draft),
            None => return,
        };
        if new == old {
            return;
        }
        let old_fwd = local_path_text(&old);
        let new_fwd = local_path_text(&new);
        let backend = crate::vfs::LocalBackend::new("/");
        match crate::vfs::Backend::rename_no_replace(&backend, &old_fwd, &new_fwd) {
            Ok(_) => {
                self.selection.clear();
                self.rescan();
            }
            Err(e) => self.error_msg = Some(format!("Umbenennen: {}", e)),
        }
    }

    /// "Kopieren/Verschieben nach…": starts the transfer and closes the
    /// dialog; progress is in the transfer list, several may run at once.
    pub(in crate::app) fn confirm_copy(&mut self) {
        let raw_dest = self.copy_dest.trim().to_string();
        if raw_dest.is_empty() || self.copy_dest_rx.is_some() {
            return;
        }
        let selection = match self.dialog_selection() {
            Ok(selection) => selection,
            Err(crate::app::transfer_selection::SelectionIssue::Empty(hint)) => {
                self.notice = Some((hint, std::time::Instant::now()));
                return;
            }
            Err(crate::app::transfer_selection::SelectionIssue::Invalid(error)) => {
                self.error_msg = Some(error);
                return;
            }
        };
        let preserve = self.copy_preserve || (self.recursive && self.filter_is_active());
        let conflict = self.copy_conflict;
        let mode = self.copy_mode_pending;

        if crate::app::transfer_route::is_remote_destination_locator(&raw_dest) {
            if mode == CopyMode::Move {
                self.error_msg = Some(crate::app::transfer_route::REMOTE_MOVE_REFUSED.to_string());
                return;
            }
            let locator = raw_dest.replace('\\', "/");
            if let Some(rs) = &self.remote {
                if let Some(prefix) = rs.endpoint_prefix.as_deref() {
                    if locator == prefix || locator.starts_with(&format!("{prefix}/")) {
                        let rest = locator.strip_prefix(prefix).unwrap_or("/");
                        let target_dir = if rest.is_empty() { "/" } else { rest };
                        let place = crate::app::transfer_route::TransferPlace::remote(
                            rs.backend.clone(),
                            rs.label.clone(),
                        );
                        match crate::app::transfer_route::dialog_job_to(
                            &selection,
                            &place,
                            target_dir,
                            preserve,
                            conflict,
                            mode,
                        ) {
                            Ok(job) => {
                                if self.submit_job(job) {
                                    self.copy_open = false;
                                }
                            }
                            Err(error) => self.error_msg = Some(error),
                        }
                        return;
                    }
                }
            }
            let (tx, rx) = unbounded();
            let label = self.location_label(&locator);
            match std::thread::Builder::new()
                .name("copy-dest-connect".into())
                .spawn(move || {
                    let result = crate::connect::resolve_endpoint(&locator).and_then(
                        |(backend, root)| {
                            let target_dir = if root.is_empty() {
                                "/".to_string()
                            } else {
                                root
                            };
                            let place =
                                crate::app::transfer_route::TransferPlace::remote(backend, label);
                            crate::app::transfer_route::dialog_job_to(
                                &selection,
                                &place,
                                &target_dir,
                                preserve,
                                conflict,
                                mode,
                            )
                        },
                    );
                    let _ = tx.send(result);
                }) {
                Ok(_) => self.copy_dest_rx = Some(rx),
                Err(error) => {
                    self.error_msg = Some(format!(
                        "Remote-Ziel konnte nicht geöffnet werden: {error}"
                    ));
                }
            }
            return;
        }

        let dest = if local_names_follow_win32_rules() {
            raw_dest.replace('\\', "/")
        } else {
            raw_dest
        };
        match crate::app::transfer_route::dialog_job(
            &selection,
            &ensure_dir_root(&dest),
            preserve,
            conflict,
            mode,
        ) {
            Ok(job) => {
                if self.submit_job(job) {
                    self.copy_open = false;
                }
            }
            Err(error) => self.error_msg = Some(error),
        }
    }

    pub(in crate::app) fn drain_copy_dest_connect(&mut self) {
        let outcome = match self.copy_dest_rx.as_ref().map(|rx| rx.try_recv()) {
            Some(Ok(result)) => result,
            Some(Err(crossbeam_channel::TryRecvError::Empty)) | None => return,
            Some(Err(crossbeam_channel::TryRecvError::Disconnected)) => {
                self.copy_dest_rx = None;
                self.error_msg =
                    Some("Verbindung zum Kopierziel wurde ohne Ergebnis beendet.".into());
                return;
            }
        };
        self.copy_dest_rx = None;
        match outcome {
            Ok(job) => {
                if self.submit_job(job) {
                    self.copy_open = false;
                }
            }
            Err(error) => self.error_msg = Some(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_root_rename_preserves_leading_slash_and_remote_locator_detection() {
        assert_eq!(remote_renamed_path("/datei.txt", "neu.txt"), "/neu.txt");
        assert_eq!(
            remote_renamed_path("/ordner/datei.txt", "neu.txt"),
            "/ordner/neu.txt"
        );
        assert_eq!(remote_renamed_path("/ordner/", "neu"), "/neu");

        assert!(crate::app::transfer_route::is_remote_destination_locator(
            "sftp://user@example.com:22/ziel"
        ));
        assert!(crate::app::transfer_route::is_remote_destination_locator(
            "sftp:\\\\user@example.com:22\\ziel"
        ));
        assert!(!crate::app::transfer_route::is_remote_destination_locator(
            "/home/user/ziel"
        ));
        assert!(!crate::app::transfer_route::is_remote_destination_locator(
            "C:\\Users\\Alice\\Ziel"
        ));
    }
}
