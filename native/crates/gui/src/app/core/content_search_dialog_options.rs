//! The switches of „In Dateien suchen“: Notepad++'s options, „Ignorierdateien
//! beachten“, and what „In Dateien ersetzen“ replaces (plan
//! docs/plaene/2026-11-29-namen-sperre-mcp, D2: „Inhalte ersetzen“ on,
//! „Dateinamen ersetzen“ and „Ordnernamen ersetzen“ off; kept in the form
//! like the other switches). The dialog always replaces over the whole
//! folder, so all three apply there; the order of a run is content first,
//! then the names.
use crate::agent_proto::TextMode;
use crate::app::prelude::*;
use crate::app::text_tools::content_replace_results::ReplaceParts;

use super::{FindDialog, FindForm, IGNORE_TIP};

/// Tooltip of „Inhalte ersetzen“.
const CONTENT_TIP: &str = "Ersetzt die Treffer im Inhalt der Dateien; jede Datei wird vorher \
gesichert und nach dem Speichern neu gelesen geprüft.";
/// Tooltip of the two name switches.
const NAMES_TIP: &str = "Ersetzt den Suchtext auch in den Namen, mit derselben Suche und \
Ersetzungssyntax, nach den Inhalten und tiefste Einträge zuerst; der gewählte Ordner selbst \
behält seinen Namen. Nichts wird überschrieben. Nur hier über den ganzen Ordner, nicht bei \
ausgewählten Treffern im Ergebnis.";
/// The order a run with names follows.
pub(in crate::app) const ORDER_NOTE: &str =
    "Reihenfolge: zuerst Inhalte, dann Namen; beides wird nach dem Speichern neu gelesen geprüft.";

impl FindForm {
    /// What „In Dateien ersetzen“ replaces.
    pub(in crate::app) fn replace_parts(&self) -> ReplaceParts {
        ReplaceParts {
            content: self.replace_content,
            file_names: self.replace_file_names,
            folder_names: self.replace_folder_names,
        }
    }

    /// The parts, or the German message when none is chosen.
    pub(in crate::app) fn check_parts(&self) -> Result<ReplaceParts, String> {
        let parts = self.replace_parts();
        if !parts.content && !parts.names() {
            return Err(
                "Bitte „Inhalte ersetzen“, „Dateinamen ersetzen“ oder „Ordnernamen \
                        ersetzen“ wählen."
                    .to_string(),
            );
        }
        Ok(parts)
    }
}

impl FindDialog {
    pub(super) fn ui_options(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.form.subfolders, "In allen Unterordnern");
            ui.checkbox(&mut self.form.hidden, "In versteckten Ordnern")
                .on_hover_text("Versteckte Dateien werden immer durchsucht, wie in Notepad++.");
            let word_enabled = self.form.whole_word_enabled();
            ui.add_enabled(
                word_enabled,
                egui::Checkbox::new(&mut self.form.whole_word, "Nur ganze Wörter"),
            )
            .on_disabled_hover_text("Bei regulären Ausdrücken gesperrt (wie in Notepad++).");
            ui.checkbox(&mut self.form.match_case, "Groß-/Kleinschreibung beachten");
            ui.checkbox(
                &mut self.form.respect_ignore_files,
                "Ignorierdateien beachten (.gitignore)",
            )
            .on_hover_text(IGNORE_TIP);
        });
        self.ui_replace_parts(ui);
        ui.horizontal(|ui| {
            ui.label("Kontextzeilen:");
            ui.add(egui::DragValue::new(&mut self.form.context_lines).range(0..=50));
        });
        ui.label("Suchmodus:");
        ui.horizontal_wrapped(|ui| {
            ui.radio_value(&mut self.form.mode, TextMode::Normal, "Normal");
            ui.radio_value(
                &mut self.form.mode,
                TextMode::Extended,
                "Erweitert (\\n, \\r, \\t, \\0, \\x…)",
            );
            ui.radio_value(&mut self.form.mode, TextMode::Regex, "Regulärer Ausdruck");
            let dot_enabled = self.form.dot_enabled();
            ui.add_enabled(
                dot_enabled,
                egui::Checkbox::new(&mut self.form.dot_matches_newline, ". findet Zeilenumbruch"),
            );
        });
    }

    fn ui_replace_parts(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label("In Dateien ersetzen:");
            ui.checkbox(&mut self.form.replace_content, "Inhalte ersetzen")
                .on_hover_text(CONTENT_TIP);
            ui.checkbox(&mut self.form.replace_file_names, "Dateinamen ersetzen")
                .on_hover_text(NAMES_TIP);
            ui.checkbox(&mut self.form.replace_folder_names, "Ordnernamen ersetzen")
                .on_hover_text(NAMES_TIP);
        });
        if self.form.replace_parts().names() {
            ui.label(RichText::new(ORDER_NOTE).color(crate::app::theme::muted(ui)));
        }
    }
}
