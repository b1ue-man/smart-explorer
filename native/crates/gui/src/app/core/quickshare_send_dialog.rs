//! Modal Quick Share send dialog: files/folders or text/URL with live 4-digit Sender-PIN.

use crate::app::prelude::*;
use crate::app::{dialog_geometry, theme, App};
use crate::quickshare::{validate_safe_http_url, QsSendPayload, QsSnapshot};

use super::quickshare_state::{QsSendDialogState, QsSendMode};
#[path = "quickshare_send_body.rs"]
mod quickshare_send_body;

impl App {
    /// Opens Quick Share send dialog for currently selected local Explorer entries.
    /// Callers must ensure `self.remote.is_none()` (enforced in `shell_commands.rs`).
    pub(in crate::app) fn open_quickshare_send_selected(&mut self) {
        if self.remote.is_some() {
            self.error_msg =
                Some("Quick Share unterstützt nur lokale Dateien und Ordner".into());
            return;
        }
        let paths: Vec<String> = self
            .entries
            .iter()
            .filter(|e| self.selection.contains(&e.key()))
            .map(|e| e.path.replace('/', std::path::MAIN_SEPARATOR_STR))
            .collect();
        let dlg = &mut self.quickshare.send_dialog;
        dlg.open = true;
        dlg.mode = QsSendMode::Files;
        dlg.paths = paths;
        self.prepare_send_status();
    }

    pub(in crate::app) fn open_quickshare_send_to_peer(&mut self, endpoint_id: Option<String>) {
        let dlg = &mut self.quickshare.send_dialog;
        dlg.open = true;
        if let Some(ep) = endpoint_id {
            dlg.selected_target = Some(ep);
        }
        self.prepare_send_status();
    }

    // Reopening a draft must not disconnect it from a running transfer.
    fn prepare_send_status(&mut self) {
        let dlg = &mut self.quickshare.send_dialog;
        if self.quickshare.snapshot.transfers.iter().any(|t| {
            Some(&t.transfer_id) == dlg.active_transfer_id.as_ref() && t.state.is_terminal()
        }) {
            dlg.active_transfer_id = None;
        }
        dlg.validation_error = None;
    }

    pub(in crate::app) fn ui_quickshare_send_dialog(&mut self, ctx: &egui::Context) {
        let command = self.quickshare.send_dialog.send_window(ctx, &self.quickshare.snapshot);
        match command {
            Some(SendCommand::Send) => self.submit_quickshare_send(),
            Some(SendCommand::Cancel(id)) => self.quickshare.cancel_transfer(id),
            None => {}
        }
    }

    fn submit_quickshare_send(&mut self) {
        let Some(target) = self.quickshare.send_dialog.selected_target.clone() else {
            self.quickshare.send_dialog.validation_error =
                Some("Bitte zuerst ein Zielgerät auswählen".into());
            return;
        };
        let opt_title = {
            let t = self.quickshare.send_dialog.title.trim();
            (!t.is_empty()).then(|| t.to_string())
        };
        let payload = match self.quickshare.send_dialog.mode {
            QsSendMode::Files => {
                if self.quickshare.send_dialog.paths.is_empty() {
                    self.quickshare.send_dialog.validation_error =
                        Some("Bitte mindestens eine Datei oder einen Ordner auswählen".into());
                    return;
                }
                QsSendPayload::Files {
                    paths: self.quickshare.send_dialog.paths.clone(),
                }
            }
            QsSendMode::Text => {
                if self.quickshare.send_dialog.text.trim().is_empty() {
                    self.quickshare.send_dialog.validation_error =
                        Some("Text darf nicht leer sein".into());
                    return;
                }
                QsSendPayload::Text {
                    text: self.quickshare.send_dialog.text.clone(),
                    title: opt_title,
                }
            }
            QsSendMode::Url => {
                let raw = self.quickshare.send_dialog.url.trim();
                let Some(safe) = validate_safe_http_url(raw) else {
                    self.quickshare.send_dialog.validation_error =
                        Some("Nur gültige http://- oder https://-URLs sind erlaubt".into());
                    return;
                };
                QsSendPayload::Url {
                    url: safe,
                    title: opt_title,
                }
            }
        };
        self.quickshare.start_send(target, payload);
    }
}

pub(in crate::app) enum SendCommand {
    Send,
    Cancel(String),
}

impl QsSendDialogState {
    pub(in crate::app) fn send_window(
        &mut self,
        ctx: &egui::Context,
        snapshot: &QsSnapshot,
    ) -> Option<SendCommand> {
        if !self.open {
            return None;
        }
        let mut title_open = true;
        let mut intent = (false, None);
        dialog_geometry::transient(
            ctx, egui::Id::new("quickshare_send_dialog"), "Über Quick Share senden",
        )
        .open(&mut title_open)
        .collapsible(false)
        .resizable(true)
        .default_size([480.0, 400.0])
        .show(ctx, |ui| intent = quickshare_send_body::show(ui, self, snapshot));
        let (footer_close, command) = intent;
        self.open = title_open && !footer_close;
        if self.open { command } else { None }
    }
}

fn files(ui: &mut egui::Ui, dlg: &mut QsSendDialogState) {
    ui.horizontal_wrapped(|ui| {
        if ui.button("Dateien hinzufügen…").clicked() {
            if let Some(files) = rfd::FileDialog::new().pick_files() {
                for file in files {
                    let p = file.to_string_lossy().into_owned();
                    if !dlg.paths.contains(&p) {
                        dlg.paths.push(p);
                    }
                }
            }
        }
        if ui.button("Ordner hinzufügen…").clicked() {
            if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                let p = folder.to_string_lossy().into_owned();
                if !dlg.paths.contains(&p) {
                    dlg.paths.push(p);
                }
            }
        }
        if !dlg.paths.is_empty()
            && ui.button("Liste leeren").clicked()
        {
            dlg.paths.clear();
        }
    });
    if dlg.paths.is_empty() {
        ui.colored_label(
            theme::muted(ui),
            "Noch keine Dateien oder Ordner ausgewählt.",
        );
    } else {
        egui::ScrollArea::vertical()
            .id_salt("qs_send_files")
            .max_height(100.0)
            .show(ui, |ui| {
                let mut remove_idx = None;
                for (i, path) in dlg.paths.iter().enumerate() {
                    ui.horizontal_wrapped(|ui| {
                        ui.add(egui::Label::new(RichText::new(path).small()).wrap());
                        if ui.small_button("✕").clicked() {
                            remove_idx = Some(i);
                        }
                    });
                }
                if let Some(idx) = remove_idx {
                    dlg.paths.remove(idx);
                }
            });
    }
}
