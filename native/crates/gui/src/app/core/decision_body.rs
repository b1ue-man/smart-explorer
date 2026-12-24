//! Bound the variable part of a decision, not its approval/cancel path.
use super::dialog_regions;
use crate::transfer::FolderConflictPreview;
use eframe::egui;

pub(in crate::app) fn show<R>(
    ui: &mut egui::Ui,
    salt: impl std::hash::Hash,
    actions: &[&str],
    extra: f32,
    preview: impl FnOnce(&mut egui::Ui) -> R,
    footer: impl FnOnce(&mut egui::Ui, R),
) {
    let height = dialog_regions::actions_height(ui, actions) + extra;
    dialog_regions::show(ui, salt, 0.0, height, |ui, regions| {
        let value = regions.body(ui, |_| (), |ui, ()| preview(ui));
        footer(ui, value);
    });
}

pub(in crate::app) fn folder_counts(ui: &mut egui::Ui, folder: &FolderConflictPreview) {
    for sample in &folder.samples {
        ui.label(sample);
    }
    if !folder.complete {
        let status = if folder.counted { "Zählung unvollständig" } else { "Zählung läuft" };
        ui.label(format!("{status}; {} geschützte oder nicht lesbare Bereiche", folder.omitted));
    }
    if !folder.omitted_paths.is_empty() {
        ui.label(format!(
            "Angezeigte Auslassungen: {} von {}",
            folder.omitted_paths.len(), folder.omitted
        ));
        for path in &folder.omitted_paths {
            ui.label(path);
        }
    }
    if let Some(note) = &folder.note {
        ui.label(note);
    }
}

pub(in crate::app) fn replacement_lists(
    ui: &mut egui::Ui,
    renames: impl ExactSizeIterator<Item = String>,
    skipped: &[(String, String)],
) {
    use crate::app::content_search_results::group_thousands;
    if renames.len() > 0 {
        egui::CollapsingHeader::new(format!(
            "Umbenennungen ({})", group_thousands(renames.len() as u64)
        ))
        .id_salt("replace_confirm_renames")
        .show(ui, |ui| {
            for entry in renames {
                ui.label(entry);
            }
        });
    }
    if !skipped.is_empty() {
        egui::CollapsingHeader::new(format!(
            "Übersprungen ({})", group_thousands(skipped.len() as u64)
        ))
        .id_salt("replace_confirm_skipped")
        .show(ui, |ui| {
            for (relative, reason) in skipped {
                ui.label(format!("{relative} – {reason}"));
            }
        });
    }
}
