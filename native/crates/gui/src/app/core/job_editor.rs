//! The sync-setup draft lives in `crate::syncjobs::editor`; re-exported here
//! under its previous names.
pub(in crate::app) use crate::syncjobs::editor::{min_to_hm, JobEditor};

use super::job_editor_pages::edit;
use super::sync_partner_editor::{gated, locked_field, EditPolicy};
use crate::partner::Rights;
use eframe::egui;

/// File selection controls common to both editor modes. When the draft
/// writes the other side, R-SEC forbids every selection change without
/// write access. Booleans can be checked against R-SEC on each toggle;
/// numeric/text changes are checked against the full draft before sending.
pub(super) fn filter_page(ui: &mut egui::Ui, ed: &mut JobEditor, policy: Option<&EditPolicy<'_>>) {
    ui.label("Versteckte Dateien");
    let denial = policy.and_then(|p| {
        p.option(ed.direction, !ed.include_hidden, |j, v| {
            j.include_hidden = v
        })
    });
    gated(ui, denial, |ui| {
        ui.checkbox(&mut ed.include_hidden, "einbeziehen");
    });
    ui.end_row();
    ui.label("Ignorieren")
        .on_hover_text("Glob-Muster, eines pro Zeile (z. B. **/*.tmp, node_modules/**)");
    let denial = policy
        .filter(|p| p.lacking_write(ed.direction) && p.original.ignore.join("\n") == ed.ignore)
        .map(|p| p.need(Rights::Write, "Ignorieren"));
    gated(ui, denial, |ui| {
        ui.vertical(|ui| {
            edit(ui, "ignore", egui::TextEdit::multiline(&mut ed.ignore)
                    .hint_text("**/*.tmp\nnode_modules/**")
                    .desired_rows(3)
                    .desired_width(360.0),
            );
            if ui
                .small_button("＋ Standard-Ausschlüsse")
                .on_hover_text("Übliche temporäre/System-Dateien ergänzen")
                .clicked()
            {
                const DEFAULTS: &[&str] = &[
                    "**/*.tmp",
                    "**/~$*",
                    "**/desktop.ini",
                    "**/Thumbs.db",
                    "**/.DS_Store",
                    "**/System Volume Information/**",
                ];
                let mut lines: Vec<String> = ed
                    .ignore
                    .lines()
                    .map(|l| l.trim().to_string())
                    .filter(|l| !l.is_empty())
                    .collect();
                for d in DEFAULTS {
                    if !lines.iter().any(|l| l == d) {
                        lines.push((*d).to_string());
                    }
                }
                ed.ignore = lines.join("\n");
            }
        });
    });
    ui.end_row();
    ui.label("Größe (KB)")
        .on_hover_text("Nur Dateien in diesem Größenbereich (0 = keine Grenze)");
    let denial = policy
        .filter(|p| {
            p.lacking_write(ed.direction)
                && p.original.filter_min_size_kb.to_string() == ed.filter_min_size_kb
                && p.original.filter_max_size_kb.to_string() == ed.filter_max_size_kb
        })
        .map(|p| p.need(Rights::Write, "Größe (KB)"));
    gated(ui, denial, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label("min");
            edit(ui, "filter_min_size_kb", egui::TextEdit::singleline(&mut ed.filter_min_size_kb).desired_width(70.0));
            ui.label("max");
            edit(ui, "filter_max_size_kb", egui::TextEdit::singleline(&mut ed.filter_max_size_kb).desired_width(70.0));
        });
    });
    ui.end_row();
    ui.label("Alter (Tage)")
        .on_hover_text("Nur Dateien, die jünger als / älter als N Tage sind (0 = aus)");
    let denial = policy
        .filter(|p| {
            p.lacking_write(ed.direction)
                && p.original.filter_min_age_days.to_string() == ed.filter_min_age_days
                && p.original.filter_max_age_days.to_string() == ed.filter_max_age_days
        })
        .map(|p| p.need(Rights::Write, "Alter (Tage)"));
    gated(ui, denial, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label("jünger als");
            edit(ui, "filter_max_age_days", egui::TextEdit::singleline(&mut ed.filter_max_age_days).desired_width(60.0));
            ui.label("älter als");
            edit(ui, "filter_min_age_days", egui::TextEdit::singleline(&mut ed.filter_min_age_days).desired_width(60.0));
        });
    });
    ui.end_row();
    if let Some(policy) = policy {
        locked_field(
            ui,
            "Eingehängte Dateisysteme",
            if ed.cross_mounts {
                "Einbeziehen"
            } else {
                "Auslassen"
            },
            &policy.locked(),
        );
        return;
    }
    ui.label("Eingehängte Dateisysteme").on_hover_text("Andere Dateisysteme, die innerhalb einer Seite eingehängt sind, mit synchronisieren (Linux). Links und Junctions bleiben geschützt ausgelassen.");
    ui.checkbox(&mut ed.cross_mounts, "einbeziehen");
    ui.end_row();
}
