//! Reuse the saved-job pages without treating display strings as endpoints.
//! Only a checked edit command can leave this editor; it never saves a job.
use super::job_editor_pages::{render_partner_editor_page, JobEditorPage};
use super::sync_partners_model::{coordinator, managed_reason};
use super::JobEditor;
use crate::partner::{self, PartnerAction, PartnerRecord, Rights};
use crate::syncjobs::SyncJob;
use eframe::egui;
use std::sync::{Arc, Mutex};

pub(super) struct EditPolicy<'a> {
    pub record: &'a PartnerRecord,
    pub original: &'a SyncJob,
}

impl EditPolicy<'_> {
    pub fn locked(&self) -> String {
        format!("Nur auf {} änderbar.", coordinator(self.record))
    }

    pub fn check(&self, draft: &SyncJob) -> Result<(), String> {
        let own = self.record.announced.own_side;
        let cur = partner::view_from(self.original, own);
        let new = partner::view_from(draft, own);
        let need = partner::required_rights(&cur, &new, own.other())
            .map_err(|field| format!("{field}: {}", self.locked()))?;
        if need.rights > self.record.announced.rights {
            return Err(self.need(need.rights, need.field.unwrap_or("Einstellung")));
        }
        Ok(())
    }

    pub fn need(&self, right: Rights, field: &str) -> String {
        let right = if right == Rights::Write {
            "Schreibrecht"
        } else {
            "Leserecht"
        };
        format!(
            "{field}: braucht {right} auf {}",
            self.record.announced.other.display
        )
    }

    // In the editor's orientation A is always here and B always elsewhere.
    // Whether B is written controls which edits are unconditionally locked.
    pub fn lacking_write(&self, direction: crate::bisync::Direction) -> bool {
        direction != crate::bisync::Direction::BtoA && self.record.announced.rights < Rights::Write
    }

    pub fn option<T>(
        &self,
        direction: crate::bisync::Direction,
        value: T,
        apply: impl FnOnce(&mut SyncJob, T),
    ) -> Option<String> {
        let mut candidate = self.original.clone();
        candidate.direction = direction;
        apply(&mut candidate, value);
        self.check(&candidate).err()
    }

    pub fn action(&self, draft: &mut JobEditor) -> Result<PartnerAction, String> {
        if let Some(reason) = managed_reason(self.record) {
            return Err(reason);
        }
        let edited = super::job_editor_validation::partner_draft(draft, self.original)?;
        self.check(&edited)?;
        let changes = partner::edit_changes(
            &self.record.announced.settings,
            self.record.announced.own_side,
            &edited,
        );
        if changes.is_empty() {
            return Err("Keine Änderungen.".into());
        }
        Ok(PartnerAction::Edit {
            base_seq: self.record.seq,
            changes,
        })
    }
}

/// A lock is explicit even where the field has no displayable value (commands
/// are redacted; the editor must not suggest they are not configured).
pub(super) fn locked_field(ui: &mut egui::Ui, label: &str, value: &str, reason: &str) {
    ui.label(label);
    ui.label(format!("{value} · 🔒 {reason}"));
    ui.end_row();
}

pub(super) fn select<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    current: &mut T,
    value: T,
    label: &str,
    denial: Option<String>,
) {
    gated(ui, denial, |ui| {
        ui.selectable_value(current, value, label);
    });
}

pub(super) fn gated(ui: &mut egui::Ui, denial: Option<String>, widget: impl FnOnce(&mut egui::Ui)) {
    if let Some(detail) = denial {
        ui.add_enabled_ui(false, widget)
            .response
            .on_disabled_hover_text(detail);
    } else {
        widget(ui);
    }
}

struct Editor {
    record: PartnerRecord,
    original: SyncJob,
    draft: JobEditor,
    page: JobEditorPage,
    error: Option<String>,
}

fn key() -> egui::Id {
    egui::Id::new("desktop-sync-partner-editor")
}

pub(super) fn open(ctx: &egui::Context, record: &PartnerRecord, view: &SyncJob) {
    let editor = Editor {
        record: record.clone(),
        original: view.clone(),
        draft: JobEditor::from_job(view),
        page: JobEditorPage::General,
        error: None,
    };
    ctx.data_mut(|data| data.insert_temp(key(), Arc::new(Mutex::new(editor))));
}

pub(super) fn close(ctx: &egui::Context) {
    ctx.data_mut(|data| data.remove::<Arc<Mutex<Editor>>>(key()));
}

pub(super) fn show(ctx: &egui::Context) -> Option<String> {
    let shared = ctx.data(|data| data.get_temp::<Arc<Mutex<Editor>>>(key()))?;
    let mut editor = shared.lock().unwrap_or_else(|e| e.into_inner());
    let Editor {
        record,
        original,
        draft,
        page,
        error,
    } = &mut *editor;
    let policy = EditPolicy { record, original };
    let mut open = true;
    let mut cancel = false;
    let mut send = None;
    super::dialog_geometry::window(ctx, "sync_partner_editor", "Gegenstück bearbeiten")
        .id(key()).open(&mut open).collapsible(false).resizable(true)
        .default_size([640.0, 520.0])
        .max_size(super::theme::window_content_limit(ctx))
        .constrain_to(ctx.screen_rect().shrink(16.0))
        .show(ctx, |ui| {
            ui.label(format!("Geführt von {} · Stand {}", coordinator(policy.record), policy.record.seq));
            ui.label("Optionen ohne das nötige Recht sind gesperrt. Bei Grenzwerten sind sichere Änderungen weiterhin möglich.");
            ui.horizontal_wrapped(|ui| {
                for candidate in JobEditorPage::ALL {
                    ui.selectable_value(page, candidate, candidate.label());
                }
            });
            ui.separator();
            egui::ScrollArea::vertical().id_salt(("partner_settings", *page as u8))
                .max_height((ctx.screen_rect().height() - 230.0).max(160.0))
                .show(ui, |ui| render_partner_editor_page(ui, *page, draft, &policy));
            ui.separator();
            let action = policy.action(draft);
            if let Err(message) = &action {
                ui.label(message);
            }
            if let Some(message) = error.as_deref() {
                ui.colored_label(super::theme::danger(ui), message);
            }
            ui.horizontal(|ui| {
                if ui.add_enabled(action.is_ok(), egui::Button::new("Änderung anfordern")).clicked() {
                    send = action.ok();
                }
                cancel = ui.button("Abbrechen").clicked();
            });
        });
    if cancel || !open {
        close(ctx);
        return None;
    }
    if let Some(action) = send {
        match partner::send_action(policy.record, action) {
            Ok(_) => {
                close(ctx);
                super::sync_jobs::refresh_partners(ctx);
                return Some(format!(
                    "Änderung angefordert · wartet auf {}",
                    coordinator(policy.record)
                ));
            }
            Err(message) => *error = Some(message),
        }
    }
    None
}
