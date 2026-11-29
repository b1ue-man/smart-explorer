//! Lock rules of one list on the page „Maskenlisten“ (plan
//! docs/plaene/2026-11-29-namen-sperre-mcp D3): the mode („Standard
//! freigegeben“: the rules lock, „Standard gesperrt“: everything is locked and
//! the rules free) and the rules with their kind „Ordner“ (local folder
//! dialog or any se target) or „Regex“ (a regular expression on local paths,
//! checked while typing with a German message). A change that frees asks
//! through the system dialog (`settings_masks_work::as_user`).
use super::super::super::prelude::*;
use super::work::Op;
use super::MasksPage;
use crate::masks::{ListSummary, ScopeMode};

/// Kind of a new rule.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) enum RuleKind {
    #[default]
    Folder,
    Regex,
}

/// The regex check of the text field, kept until the text changes.
#[derive(Debug, Default)]
pub(in crate::app) struct PatternCheck {
    text: String,
    error: Option<String>,
}

impl PatternCheck {
    /// The German message for `text`, `None` when it is a valid rule.
    pub(in crate::app) fn error(&mut self, text: &str) -> Option<&str> {
        if self.text != text {
            self.text = text.to_string();
            self.error = check(text).err();
        }
        self.error.as_deref()
    }
}

/// `Ok` for a valid regex rule, else the message shown under the field.
pub(in crate::app) fn check(text: &str) -> Result<(), String> {
    crate::masks::validate_scope_pattern(text)
        .map(|_| ())
        .map_err(|error| error.to_string())
}

pub(super) fn rules_ui(ui: &mut egui::Ui, page: &mut MasksPage, list: &ListSummary) {
    let idle = page.operation.is_none();
    let name = list.name.clone();
    super::super::super::theme::section(ui, "Sperrregeln");
    ui.horizontal_wrapped(|ui| {
        ui.label("Modus:");
        let mut mode = list.scope_mode;
        ui.add_enabled_ui(idle, |ui| {
            egui::ComboBox::from_id_salt(("mask_mode", list.id.0))
                .selected_text(mode.label())
                .show_ui(ui, |ui| {
                    for choice in [ScopeMode::Allow, ScopeMode::Deny] {
                        ui.selectable_value(&mut mode, choice, choice.label());
                    }
                });
        });
        if mode != list.scope_mode && idle {
            page.start(Op::SetMode(list.id, mode), &name);
        }
    });
    let muted = super::super::super::theme::muted(ui);
    let (hint, remove) = match list.scope_mode {
        ScopeMode::Allow => (
            "Alles ist frei; jede Regel sperrt ihren Ordner samt Unterordnern.",
            "Entfernen …",
        ),
        ScopeMode::Deny => (
            "Alles ist gesperrt; jede Regel gibt ihren Ordner samt Unterordnern frei.",
            "Entfernen",
        ),
    };
    ui.label(RichText::new(hint).color(muted));
    if list.scopes.is_empty() && list.scope_patterns.is_empty() {
        ui.label(RichText::new("Keine Regeln.").color(muted));
    }
    for scope in &list.scopes {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Ordner").strong());
            ui.label(scope);
            if ui.add_enabled(idle, egui::Button::new(remove)).clicked() {
                page.start(Op::RemoveScope(list.id, scope.clone()), &name);
            }
        });
    }
    for pattern in &list.scope_patterns {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Regex").strong());
            ui.monospace(pattern);
            if ui.add_enabled(idle, egui::Button::new(remove)).clicked() {
                page.start(Op::RemovePattern(list.id, pattern.clone()), &name);
            }
        });
    }
    ui.horizontal_wrapped(|ui| {
        ui.label("Neue Regel:");
        egui::ComboBox::from_id_salt(("mask_rule_kind", list.id.0))
            .selected_text(match page.rule_kind {
                RuleKind::Folder => "Ordner",
                RuleKind::Regex => "Regex",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut page.rule_kind, RuleKind::Folder, "Ordner");
                ui.selectable_value(&mut page.rule_kind, RuleKind::Regex, "Regex");
            });
        match page.rule_kind {
            RuleKind::Folder => folder_input(ui, page, list, idle),
            RuleKind::Regex => regex_input(ui, page, list, idle),
        }
    });
    if page.rule_kind == RuleKind::Regex && !page.pattern_text.trim().is_empty() {
        let text = page.pattern_text.clone();
        if let Some(error) = page.pattern_check.error(&text) {
            ui.colored_label(super::super::super::theme::danger(ui), error);
        }
    }
}

fn folder_input(ui: &mut egui::Ui, page: &mut MasksPage, list: &ListSummary, idle: bool) {
    let name = list.name.clone();
    if ui
        .add_enabled(idle, egui::Button::new("Ordner wählen …"))
        .clicked()
    {
        page.pick_scope = Some((list.id, name.clone()));
    }
    ui.add(
        egui::TextEdit::singleline(&mut page.scope_text)
            .hint_text("oder Ziel: @nas:/pfad, sftp://…, share://…")
            .desired_width(260.0),
    );
    if ui
        .add_enabled(
            idle && !page.scope_text.trim().is_empty(),
            egui::Button::new("Hinzufügen"),
        )
        .clicked()
    {
        let target = std::mem::take(&mut page.scope_text);
        page.add_scope(list.id, &name, target.trim().to_string());
    }
}

fn regex_input(ui: &mut egui::Ui, page: &mut MasksPage, list: &ListSummary, idle: bool) {
    ui.add(
        egui::TextEdit::singleline(&mut page.pattern_text)
            .hint_text("z. B. ^C:/Users/[^/]+/Documents/Privat oder \\.env$")
            .font(egui::TextStyle::Monospace)
            .desired_width(300.0),
    )
    .on_hover_text("Regulärer Ausdruck (Rust regex) auf dem absoluten Pfad mit / als Trenner; geprüft gegen jeden Ordner vom Laufwerk bis zum Ziel. Unter Windows ohne Unterschied von Groß/Klein.");
    let text = page.pattern_text.clone();
    let valid = !text.trim().is_empty() && page.pattern_check.error(&text).is_none();
    if ui
        .add_enabled(idle && valid, egui::Button::new("Hinzufügen"))
        .clicked()
    {
        page.pattern_text.clear();
        page.start(Op::AddPattern(list.id, text), &list.name);
    }
}

#[cfg(test)]
mod tests {
    use super::{check, Op, PatternCheck, ScopeMode};

    /// The regex field of the desktop page checks while typing and names the
    /// error in German (plan D3).
    #[test]
    fn masks_scope_task_gui_regex_check_names_the_error_in_german() {
        assert!(check(r"^C:/Users/[^/]+/Documents/Privat").is_ok());
        let error = check("[a-").unwrap_err();
        assert!(error.contains("regulären Ausdruck"), "{error}");
        let mut field = PatternCheck::default();
        assert!(field.error("(").is_some());
        assert!(field.error(r"\.env$").is_none());
        // Rule and mode changes bring the hardening up to date.
        let list = crate::masks::ListId(1);
        for op in [
            Op::AddPattern(list, "x$".into()),
            Op::RemovePattern(list, "x$".into()),
            Op::SetMode(list, ScopeMode::Deny),
        ] {
            assert!(op.touches_scopes(), "{op:?}");
        }
        assert_eq!(
            Op::SetMode(list, ScopeMode::Allow).reason("Kunden"),
            "Smart Explorer: Maskenliste „Kunden“ auf „Standard freigegeben“ stellen"
        );
    }
}
