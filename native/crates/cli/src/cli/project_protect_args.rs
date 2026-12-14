//! Clap argument definitions for `se project protect`, `protect-system`,
//! and `protect-status` (split from `project_protect_cli.rs` to keep every
//! module comfortably under the 500-line ceiling).
use std::path::PathBuf;

use clap::{Args, Subcommand};

#[derive(Args)]
pub(in crate::cli) struct ProtectSystemArgs {
    #[command(subcommand)]
    pub(in crate::cli) command: ProtectSystemCommand,
}

#[derive(Subcommand)]
pub(in crate::cli) enum ProtectSystemCommand {
    #[command(about = "Einträge der systemweiten Schutzliste anzeigen")]
    List,
    #[command(about = "Projektordner in die systemweite Schutzliste aufnehmen oder ändern")]
    Add(ProtectSystemAddArgs),
    #[command(about = "Projektordner aus der systemweiten Schutzliste entfernen")]
    Remove(ProtectSystemRemoveArgs),
}

#[derive(Args)]
pub(in crate::cli) struct ProtectSystemAddArgs {
    #[arg(value_name = "ORDNER", help = "Absoluter oder relativer Projektordner")]
    pub(in crate::cli) folder: String,
    #[arg(
        value_name = "STUFE",
        value_parser = ["se-only", "ghost-only", "strict"],
        help = "Schutzstufe: se-only, ghost-only oder strict"
    )]
    pub(in crate::cli) mode: String,
    #[arg(long, value_name = "NAME", help = "Anzeigename für Fehlermeldungen")]
    pub(in crate::cli) name: Option<String>,
    #[arg(
        long = "project-id",
        value_name = "ID",
        help = "Gebundene Projekt-ID (zusammen mit --owner für Sicht-/Merge-Freigabe)"
    )]
    pub(in crate::cli) project_id: Option<String>,
    #[arg(
        long,
        value_name = "KONTO",
        help = "Gebundenes OS-Konto (`uid:<u32>` oder `sid:S-1-...`, zusammen mit --project-id)"
    )]
    pub(in crate::cli) owner: Option<String>,
    #[arg(
        long = "confirm-change",
        value_name = "PRÜFCODE",
        help = "Auftragsgebundener Bestätigungscode für nicht-interaktives Abschwächen/Umbinden"
    )]
    pub(in crate::cli) confirm_change: Option<String>,
}

#[derive(Args)]
pub(in crate::cli) struct ProtectSystemRemoveArgs {
    #[arg(value_name = "ORDNER", help = "Zu entfernender Projektordner")]
    pub(in crate::cli) folder: String,
    #[arg(
        long = "confirm-change",
        value_name = "PRÜFCODE",
        help = "Auftragsgebundener Bestätigungscode für nicht-interaktives Entfernen"
    )]
    pub(in crate::cli) confirm_change: Option<String>,
}

#[derive(Args)]
pub(in crate::cli) struct ProtectArgs {
    #[arg(
        value_name = "PROJEKT",
        help = "Name, ID oder eindeutiges ID-Präfix des Projekts"
    )]
    pub(super) project: String,
    #[arg(
        value_name = "STUFE",
        value_parser = ["off", "se-only", "ghost-only", "strict"],
        help = "Schutzstufe: off, se-only, ghost-only oder strict"
    )]
    pub(super) mode: String,
    #[arg(
        long,
        help = "Zusätzlich in der systemweiten Schutzliste verankern (erfordert Admin/Root)"
    )]
    pub(super) system: bool,
    #[arg(
        long = "confirm-change",
        value_name = "PRÜFCODE",
        help = "Auftragsgebundener Bestätigungscode (sha256-16 über Aktion, Altstand und Zielzustand) für nicht-interaktives Abschwächen/Ändern"
    )]
    pub(super) confirm_change: Option<String>,
}

#[derive(Args)]
pub(in crate::cli) struct ProtectStatusArgs {
    #[arg(
        long = "agy-path",
        value_name = "PFAD",
        help = "Optionaler abweichender Pfad einer Antigravity-hooks.json (z. B. isoliertes Sitzungs-HOME)"
    )]
    pub(super) agy_path: Option<PathBuf>,
}
