//! `se project protect` and `se project protect-status` CLI handlers (plan
//! `docs/plaene/2026-12-14-projektordner-schutz/plan.md`, M5, T1-08, R2-F).
#[path = "project_protect_status.rs"]
pub(in crate::cli) mod status;
#[cfg(test)]
#[path = "project_protect_status_tests.rs"]
mod status_tests;
#[path = "project_protect_system.rs"]
pub(in crate::cli) mod system;
#[cfg(test)]
#[path = "project_protect_cli_tests.rs"]
mod tests;

use std::io::Write;
use std::path::PathBuf;

use clap::{Args, Subcommand};
use serde::Serialize;

use self::system::{
    apply_system_live, build_auth, confirm_interactive_live, describe_entry, find_entry_by_root,
};
pub(in crate::cli) use self::system::{run_elevated, run_protect_system};
use crate::project::{
    binding_fingerprint, change_auth_fingerprint, change_auth_fingerprint_pair, entry_for_record,
    fold_case, is_weakening_or_rebinding, load_system_protection, set_local_protection,
    ProjectProtection, ProjectStore, ProtectedProjectEntry, RegistryAction,
    RegistryMutationOutcome, SystemProtection, WeakeningAuth,
};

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

#[derive(Clone, Debug, Serialize)]
pub(in crate::cli) struct ProtectReport {
    pub status: String,
    pub project: String,
    pub project_id: String,
    pub root: String,
    pub local_previous: String,
    pub local_mode: String,
    pub local_updated: bool,
    pub system_requested: bool,
    pub system_updated: bool,
    pub system_verified: Option<bool>,
    pub system_mode: Option<String>,
    pub effective_mode: String,
    pub error: Option<String>,
    pub warnings: Vec<String>,
}

pub(super) fn run_protect(
    store: &ProjectStore,
    args: ProtectArgs,
    json_out: bool,
    out: &mut dyn Write,
) -> Result<i32, String> {
    let report = run_protect_with(
        store,
        &args.project,
        &args.mode,
        args.system,
        args.confirm_change.as_deref(),
        &load_system_protection,
        &apply_system_live,
        &confirm_interactive_live,
    )?;
    emit_report(out, json_out, &report, protect_lines)?;
    Ok(if report.status == "ok" { 0 } else { 1 })
}

#[allow(clippy::too_many_arguments)]
pub(in crate::cli) fn run_protect_with(
    store: &ProjectStore,
    project_query: &str,
    mode_str: &str,
    system: bool,
    confirm_change: Option<&str>,
    read_system: &dyn Fn() -> SystemProtection,
    apply_system: &dyn Fn(
        &RegistryAction,
        &WeakeningAuth,
    ) -> Result<RegistryMutationOutcome, String>,
    confirm_interactive: &dyn Fn(&str) -> Result<(), String>,
) -> Result<ProtectReport, String> {
    let mode = ProjectProtection::parse(mode_str)?;
    let record = store.find(project_query)?;
    let old_local_mode = record.protection;
    let old_local_entry = (old_local_mode != ProjectProtection::Off)
        .then(|| entry_for_record(&record, old_local_mode))
        .transpose()?;
    let new_local_entry = (mode != ProjectProtection::Off)
        .then(|| entry_for_record(&record, mode))
        .transpose()?;

    let existing_sys = match read_system() {
        SystemProtection::Absent => None,
        SystemProtection::Active(entries) => find_entry_by_root(&entries, &record.root).cloned(),
        SystemProtection::Unreadable(reason) => {
            if system {
                return Err(format!(
                    "System-Schutzliste nicht vertrauenswürdig/unlesbar ({reason}) – Abbruch ohne Änderung."
                ));
            }
            None
        }
    };
    let sys_action = if mode == ProjectProtection::Off {
        RegistryAction::Remove {
            root: record.root.clone(),
        }
    } else {
        RegistryAction::Upsert(entry_for_record(&record, mode)?)
    };

    let mut warnings = Vec::new();
    let local_weakens = is_weakening_or_rebinding(
        old_local_entry.as_ref(),
        new_local_entry.as_ref(),
        fold_case(),
    );
    let need_system_call = system && (mode != ProjectProtection::Off || existing_sys.is_some());
    let sys_weakens = need_system_call
        && is_weakening_or_rebinding(
            existing_sys.as_ref(),
            sys_action.target_binding(),
            fold_case(),
        );

    // Explicitly authorize BOTH transitions before any write occurs (Tor 2 T2-05).
    let (local_auth, sys_auth) = if local_weakens && sys_weakens {
        build_pair_auth(
            old_local_entry.as_ref(),
            new_local_entry.as_ref(),
            sys_action.label(),
            existing_sys.as_ref(),
            sys_action.target_binding(),
            confirm_change,
            confirm_interactive,
        )?
    } else {
        let la = if local_weakens {
            build_auth(
                "local_protect",
                old_local_entry.as_ref(),
                new_local_entry.as_ref(),
                confirm_change,
                confirm_interactive,
            )?
        } else {
            WeakeningAuth {
                expected_old_binding: binding_fingerprint(old_local_entry.as_ref()),
                confirm_change: None,
                interactive_confirmed: false,
            }
        };
        let sa = if sys_weakens {
            build_auth(
                sys_action.label(),
                existing_sys.as_ref(),
                sys_action.target_binding(),
                confirm_change,
                confirm_interactive,
            )?
        } else {
            WeakeningAuth {
                expected_old_binding: binding_fingerprint(existing_sys.as_ref()),
                confirm_change: None,
                interactive_confirmed: false,
            }
        };
        (la, sa)
    };

    let mut local_updated = false;
    let mut system_updated = false;
    let mut system_verified = None;
    let mut final_local_mode = old_local_mode;
    let mut final_sys_mode = existing_sys.as_ref().map(|e| e.mode);
    let mut error_msg: Option<String> = None;

    if need_system_call && local_weakens {
        // Apply system transition first (both Remove AND non-Off Upsert, Tor 2 T2-12).
        match apply_system(&sys_action, &sys_auth) {
            Ok(outcome) if outcome.verified => {
                system_updated = true;
                system_verified = Some(true);
                final_sys_mode = outcome.current.map(|e| e.mode);
            }
            Ok(_) => {
                system_verified = Some(false);
                error_msg = Some(
                    "unverified_after_write: System-Schutzliste konnte nach dem Schreiben nicht verifiziert werden."
                        .into(),
                );
            }
            Err(err) => {
                system_verified = Some(false);
                error_msg = Some(err);
            }
        }
        if error_msg.is_none() {
            match set_local_protection(store, &record.id, mode, &local_auth) {
                Ok((_, updated)) => {
                    local_updated = true;
                    final_local_mode = updated.protection;
                }
                Err(err) => {
                    // System already updated: return honest partial report instead of hiding it!
                    error_msg = Some(err);
                }
            }
        }
    } else {
        let (_, updated) = set_local_protection(store, &record.id, mode, &local_auth)?;
        local_updated = true;
        final_local_mode = updated.protection;

        if need_system_call {
            match apply_system(&sys_action, &sys_auth) {
                Ok(outcome) if outcome.verified => {
                    system_updated = true;
                    system_verified = Some(true);
                    final_sys_mode = outcome.current.map(|e| e.mode);
                }
                Ok(_) => {
                    system_verified = Some(false);
                    error_msg = Some(
                        "unverified_after_write: System-Schutzliste konnte nach dem Schreiben nicht verifiziert werden."
                            .into(),
                    );
                }
                Err(err) => {
                    system_verified = Some(false);
                    error_msg = Some(err);
                }
            }
        } else if !system {
            if let Some(sys_entry) = &existing_sys {
                if sys_entry.mode > mode {
                    warnings.push(format!(
                        "In der System-Schutzliste bleibt `{}` aktiv; zum Ändern `--system` oder `se project protect-system` verwenden.",
                        sys_entry.mode.label()
                    ));
                }
            }
        }
    }

    // Re-read real final states so partial/unverified reports always reflect truth (T2-12).
    if let Ok(fresh_rec) = store.read_record(&record.id) {
        final_local_mode = fresh_rec.protection;
    }
    if error_msg.is_some() {
        if let SystemProtection::Active(entries) = read_system() {
            final_sys_mode = find_entry_by_root(&entries, &record.root).map(|e| e.mode);
        }
    }
    let status = match &error_msg {
        None => "ok",
        Some(err) if err.contains("unverified_after_write") => "unverified_after_write",
        Some(_) => "partial",
    }
    .to_string();
    let effective = final_local_mode.max(final_sys_mode.unwrap_or(ProjectProtection::Off));
    Ok(ProtectReport {
        status,
        project: record.name,
        project_id: record.id,
        root: record.root,
        local_previous: old_local_mode.label().into(),
        local_mode: final_local_mode.label().into(),
        local_updated,
        system_requested: system,
        system_updated,
        system_verified,
        system_mode: final_sys_mode.map(|m| m.label().into()),
        effective_mode: effective.label().into(),
        error: error_msg,
        warnings,
    })
}

fn build_pair_auth(
    local_old: Option<&ProtectedProjectEntry>,
    local_target: Option<&ProtectedProjectEntry>,
    sys_action: &str,
    sys_old: Option<&ProtectedProjectEntry>,
    sys_target: Option<&ProtectedProjectEntry>,
    confirm_change: Option<&str>,
    confirm_interactive: &dyn Fn(&str) -> Result<(), String>,
) -> Result<(WeakeningAuth, WeakeningAuth), String> {
    let pair_digest = change_auth_fingerprint_pair(
        "local_protect",
        local_old,
        local_target,
        sys_action,
        sys_old,
        sys_target,
    );
    if let Some(given) = confirm_change {
        if !given.eq_ignore_ascii_case(&pair_digest) {
            return Err(format!(
                "Bestätigung `--confirm-change {given}` deckt nicht beide Übergänge (lokal + systemweit) ab (erwartet `--confirm-change {pair_digest}`)."
            ));
        }
    } else {
        let summary = format!(
            "Smart Explorer Projektschutz-Änderung (lokal + systemweit `{sys_action}`):\n  Lokal Alt:   {}\n  Lokal Ziel:  {}\n  System Alt:  {}\n  System Ziel: {}\n  Für nicht-interaktive Verwaltung: --confirm-change {pair_digest}",
            describe_entry(local_old),
            describe_entry(local_target),
            describe_entry(sys_old),
            describe_entry(sys_target),
        );
        confirm_interactive(&summary)?;
    }
    let local_auth = WeakeningAuth {
        expected_old_binding: binding_fingerprint(local_old),
        confirm_change: Some(change_auth_fingerprint(
            "local_protect",
            local_old,
            local_target,
        )),
        interactive_confirmed: false,
    };
    let sys_auth = WeakeningAuth {
        expected_old_binding: binding_fingerprint(sys_old),
        confirm_change: Some(change_auth_fingerprint(sys_action, sys_old, sys_target)),
        interactive_confirmed: false,
    };
    Ok((local_auth, sys_auth))
}

pub(super) fn run_protect_status(
    store: &ProjectStore,
    args: ProtectStatusArgs,
    json_out: bool,
    out: &mut dyn Write,
) -> Result<i32, String> {
    let paths = status::StatusPaths::live(args.agy_path);
    let report = status::build_status_report(store, None, &paths);
    emit_report(out, json_out, &report, status::status_lines)?;
    Ok(if report.status == "broken" { 1 } else { 0 })
}

fn protect_lines(report: &ProtectReport) -> Vec<String> {
    let mut lines = vec![
        format!(
            "Projektschutz ({}): {} ({})",
            report.status, report.project, report.project_id
        ),
        format!("Ordner: {}", report.root),
        format!("Lokal: {} -> {}", report.local_previous, report.local_mode),
        format!("Effektiv: {}", report.effective_mode),
    ];
    if let Some(sys) = &report.system_mode {
        lines.push(format!("System: {sys}"));
    }
    if let Some(err) = &report.error {
        lines.push(format!("Fehler: {err}"));
    }
    for warn in &report.warnings {
        lines.push(format!("Hinweis: {warn}"));
    }
    lines
}

pub(in crate::cli) fn emit_report<T: Serialize>(
    out: &mut dyn Write,
    json_out: bool,
    value: &T,
    lines_fn: impl FnOnce(&T) -> Vec<String>,
) -> Result<(), String> {
    let text = if json_out {
        serde_json::to_string_pretty(value).map_err(|e| e.to_string())?
    } else {
        lines_fn(value).join("\n")
    };
    writeln!(out, "{text}").map_err(|e| format!("Ausgabe nicht schreibbar: {e}"))
}
