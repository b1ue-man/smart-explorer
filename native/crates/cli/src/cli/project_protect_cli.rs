//! `se project protect` and `se project protect-status` CLI handlers (plan
//! `docs/plaene/2026-12-14-projektordner-schutz/plan.md`, M5, T1-08, R2-F).
#[path = "project_protect_args.rs"]
mod args;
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

use serde::Serialize;

pub(in crate::cli) use self::args::{
    ProtectArgs, ProtectStatusArgs, ProtectSystemAddArgs, ProtectSystemArgs, ProtectSystemCommand,
    ProtectSystemRemoveArgs,
};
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

#[derive(Clone, Debug, Serialize)]
pub(in crate::cli) struct ProtectReport {
    pub status: String,
    pub project: String,
    pub project_id: String,
    pub root: String,
    pub local_previous: String,
    pub local_mode: String,
    pub local_updated: bool,
    pub local_verified: Option<bool>,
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

    let mut initial_sys_unreadable: Option<String> = None;
    let existing_sys = match read_system() {
        SystemProtection::Absent => None,
        SystemProtection::Active(entries) => find_entry_by_root(&entries, &record.root).cloned(),
        SystemProtection::Unreadable(reason) => {
            if system {
                return Err(format!(
                    "System-Schutzliste nicht vertrauenswürdig/unlesbar ({reason}) – Abbruch ohne Änderung."
                ));
            }
            initial_sys_unreadable = Some(reason);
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
            WeakeningAuth::for_previous(old_local_entry.as_ref())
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
            WeakeningAuth::for_previous(existing_sys.as_ref())
        };
        (la, sa)
    };

    let mut local_updated = false;
    let mut local_verified = None;
    let mut system_updated = false;
    let mut system_verified = None;
    let mut final_sys_mode = existing_sys.as_ref().map(|e| e.mode);
    let mut final_sys_label = final_sys_mode.map(|m| m.label().to_string());
    let mut error_msg: Option<String> = None;

    if need_system_call && local_weakens {
        apply_sys_step(
            &sys_action,
            &sys_auth,
            apply_system,
            &mut system_updated,
            &mut system_verified,
            &mut final_sys_mode,
            &mut final_sys_label,
            &mut error_msg,
        );
        if error_msg.is_none() {
            match set_local_protection(store, &record.id, mode, &local_auth) {
                Ok(outcome) if outcome.verified => {
                    local_updated = true;
                    local_verified = Some(true);
                }
                Ok(_) => {
                    local_verified = Some(false);
                    error_msg = Some(
                        "unverified_after_write: Lokale Projektkonfiguration weicht nach dem Schreiben vom Zielmodus ab."
                            .into(),
                    );
                }
                Err(err) => {
                    local_verified = Some(false);
                    error_msg = Some(err);
                }
            }
        }
    } else {
        let outcome = set_local_protection(store, &record.id, mode, &local_auth)?;
        if outcome.verified {
            local_updated = true;
            local_verified = Some(true);
        } else {
            local_verified = Some(false);
            error_msg = Some(
                "unverified_after_write: Lokale Projektkonfiguration weicht nach dem Schreiben vom Zielmodus ab."
                    .into(),
            );
        }

        if need_system_call && error_msg.is_none() {
            apply_sys_step(
                &sys_action,
                &sys_auth,
                apply_system,
                &mut system_updated,
                &mut system_verified,
                &mut final_sys_mode,
                &mut final_sys_label,
                &mut error_msg,
            );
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

    // Always re-read live local & system states so status/modes/verification never lie (T2-12, R2-11, R3-09).
    let (final_local_mode, final_local_label) = match store.read_record(&record.id) {
        Ok(fresh_rec) => {
            let fresh_entry = (fresh_rec.protection != ProjectProtection::Off)
                .then(|| entry_for_record(&fresh_rec, fresh_rec.protection))
                .transpose()
                .ok()
                .flatten();
            let binding_ok = fresh_rec.protection == mode && fresh_entry == new_local_entry;
            if local_updated && !binding_ok {
                local_verified = Some(false);
                if error_msg.is_none() {
                    error_msg = Some(
                        "unverified_after_write: Lokale Projektkonfiguration (Modus/Bindung) weicht beim Rücklesen vom Zielzustand ab."
                            .into(),
                    );
                }
            }
            (
                Some(fresh_rec.protection),
                fresh_rec.protection.label().into(),
            )
        }
        Err(read_err) => {
            local_verified = Some(false);
            if error_msg.is_none() || local_updated {
                error_msg = Some(format!(
                    "unverified_after_write: Lokale Projektkonfiguration beim Rücklesen unlesbar ({read_err})."
                ));
            }
            (None, "unreadable".into())
        }
    };
    match read_system() {
        SystemProtection::Active(entries) => {
            let found = find_entry_by_root(&entries, &record.root);
            final_sys_mode = found.map(|e| e.mode);
            final_sys_label = found.map(|e| e.mode.label().into());
            if need_system_call && system_updated && found != sys_action.target_binding() {
                system_verified = Some(false);
                if error_msg.is_none() {
                    error_msg = Some(
                        "unverified_after_write: System-Schutzliste (Modus/Bindung) weicht beim Rücklesen vom Zielzustand ab."
                            .into(),
                    );
                }
            }
        }
        SystemProtection::Absent => {
            final_sys_mode = None;
            final_sys_label = None;
            if need_system_call && system_updated && sys_action.target_binding().is_some() {
                system_verified = Some(false);
                if error_msg.is_none() {
                    error_msg = Some(
                        "unverified_after_write: System-Schutzliste fehlt beim Rücklesen.".into(),
                    );
                }
            }
        }
        SystemProtection::Unreadable(reason) => {
            let detail = initial_sys_unreadable.unwrap_or(reason);
            final_sys_mode = None;
            final_sys_label = Some("unreadable".into());
            system_verified = Some(false);
            if error_msg.is_none() || system_updated {
                error_msg = Some(format!(
                    "unverified_after_write: System-Schutzliste unlesbar ({detail})."
                ));
            }
        }
    }
    let status = match &error_msg {
        None => "ok",
        Some(err) if err.contains("unverified_after_write") => "unverified_after_write",
        Some(_) => "partial",
    }
    .to_string();
    let effective_mode =
        if final_local_mode.is_none() || final_sys_label.as_deref() == Some("unreadable") {
            "unknown".into()
        } else {
            final_local_mode
                .unwrap_or(ProjectProtection::Off)
                .max(final_sys_mode.unwrap_or(ProjectProtection::Off))
                .label()
                .into()
        };
    Ok(ProtectReport {
        status,
        project: record.name,
        project_id: record.id,
        root: record.root,
        local_previous: old_local_mode.label().into(),
        local_mode: final_local_label,
        local_updated,
        local_verified,
        system_requested: system,
        system_updated,
        system_verified,
        system_mode: final_sys_label,
        effective_mode,
        error: error_msg,
        warnings,
    })
}

#[allow(clippy::too_many_arguments)]
fn apply_sys_step(
    sys_action: &RegistryAction,
    sys_auth: &WeakeningAuth,
    apply_system: &dyn Fn(
        &RegistryAction,
        &WeakeningAuth,
    ) -> Result<RegistryMutationOutcome, String>,
    system_updated: &mut bool,
    system_verified: &mut Option<bool>,
    final_sys_mode: &mut Option<ProjectProtection>,
    final_sys_label: &mut Option<String>,
    error_msg: &mut Option<String>,
) {
    match apply_system(sys_action, sys_auth) {
        Ok(outcome) if outcome.verified => {
            *system_updated = true;
            *system_verified = Some(true);
            *final_sys_mode = outcome.current.as_ref().map(|e| e.mode);
            *final_sys_label = final_sys_mode.map(|m| m.label().into());
        }
        Ok(_) => {
            *system_verified = Some(false);
            *error_msg = Some(
                "unverified_after_write: System-Schutzliste konnte nach dem Schreiben nicht verifiziert werden."
                    .into(),
            );
        }
        Err(err) => {
            *system_verified = Some(false);
            *error_msg = Some(err);
        }
    }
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
