//! System-wide protection registry CLI (`se project protect-system`),
//! interactive/headless weakening authorization, and elevated helper
//! (`se elevated project-protect <hex>`) — plan
//! `docs/plaene/2026-12-14-projektordner-schutz/plan.md` (M5, T1-08, R2-F).
use std::io::{self, IsTerminal, Write};
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::{
    ProtectSystemAddArgs, ProtectSystemArgs, ProtectSystemCommand, ProtectSystemRemoveArgs,
};
use crate::project::{
    binding_fingerprint, change_auth_fingerprint, fold_case, is_weakening_or_rebinding,
    lexical_key, load_system_protection, mutate_system_registry, path_id, system_protected_path,
    validate_entry, validate_owner_account, ProjectProtection, ProtectedProjectEntry,
    RegistryAction, RegistryMutationOutcome, SystemProtection, WeakeningAuth,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(in crate::cli) enum ElevatedAction {
    Upsert { entry: ProtectedProjectEntry },
    Remove { root: String },
}

/// Wire payload for `se elevated project-protect <hex>`.
/// Intentionally carries NO `interactive_confirmed` boolean: every weakening
/// or rebinding must carry the target-bound `confirm_change` digest verified
/// under the exclusive OS registry lock (plan R2-F).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::cli) struct ElevatedProtectRequest {
    pub action: ElevatedAction,
    pub expected_old_binding: String,
    pub confirm_change: Option<String>,
}

pub(in crate::cli) fn run_protect_system(
    args: ProtectSystemArgs,
    json_out: bool,
    out: &mut dyn Write,
    absolute_folder: &dyn Fn(&str) -> Result<String, String>,
) -> Result<i32, String> {
    let (value, code, lines) = run_protect_system_with(
        args,
        absolute_folder,
        &load_system_protection,
        &apply_system_live,
        &confirm_interactive_live,
    )?;
    super::emit_report(out, json_out, &value, |_| lines)?;
    Ok(code)
}

pub(in crate::cli) fn run_protect_system_with(
    args: ProtectSystemArgs,
    absolute_folder: &dyn Fn(&str) -> Result<String, String>,
    read_system: &dyn Fn() -> SystemProtection,
    apply_system: &dyn Fn(
        &RegistryAction,
        &WeakeningAuth,
    ) -> Result<RegistryMutationOutcome, String>,
    confirm_interactive: &dyn Fn(&str) -> Result<(), String>,
) -> Result<(Value, i32, Vec<String>), String> {
    match args.command {
        ProtectSystemCommand::List => list_system(read_system),
        ProtectSystemCommand::Add(add) => add_system(
            add,
            absolute_folder,
            read_system,
            apply_system,
            confirm_interactive,
        ),
        ProtectSystemCommand::Remove(rem) => remove_system(
            rem,
            absolute_folder,
            read_system,
            apply_system,
            confirm_interactive,
        ),
    }
}

fn list_system(
    read_system: &dyn Fn() -> SystemProtection,
) -> Result<(Value, i32, Vec<String>), String> {
    match read_system() {
        SystemProtection::Unreadable(reason) => Ok((
            json!({"status": "unreadable", "path": system_protected_path(), "error": reason}),
            1,
            vec![format!("System-Schutzliste unlesbar: {reason}")],
        )),
        SystemProtection::Absent => Ok((
            json!({"status": "absent", "path": system_protected_path(), "projects": []}),
            0,
            vec!["System-Schutzliste: keine Einträge.".into()],
        )),
        SystemProtection::Active(entries) => {
            let items: Vec<Value> = entries
                .iter()
                .map(|e| {
                    json!({
                        "root": e.root,
                        "canonical_root": e.canonical_root,
                        "mode": e.mode.label(),
                        "name": e.name,
                        "project_id": e.project_id,
                        "owner_account": e.owner_account,
                        "bound": e.project_id.is_some() && e.owner_account.is_some(),
                        "binding_fingerprint": binding_fingerprint(Some(e)),
                    })
                })
                .collect();
            let sys_display = system_protected_path()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "<nicht verfügbar>".into());
            let mut lines = vec![format!(
                "System-Schutzliste ({sys_display}): {} Eintrag/Einträge",
                entries.len()
            )];
            for e in &entries {
                let bind = match (&e.project_id, &e.owner_account) {
                    (Some(id), Some(owner)) => format!("gebunden: {id} / {owner}"),
                    _ => "ungebunden (rein sperrend)".into(),
                };
                lines.push(format!(
                    "{}\t{}\t{}\t[{}]",
                    e.mode.label(),
                    e.root,
                    bind,
                    binding_fingerprint(Some(e))
                ));
            }
            Ok((
                json!({"status": "active", "path": system_protected_path(), "projects": items}),
                0,
                lines,
            ))
        }
    }
}

fn add_system(
    add: ProtectSystemAddArgs,
    absolute_folder: &dyn Fn(&str) -> Result<String, String>,
    read_system: &dyn Fn() -> SystemProtection,
    apply_system: &dyn Fn(
        &RegistryAction,
        &WeakeningAuth,
    ) -> Result<RegistryMutationOutcome, String>,
    confirm_interactive: &dyn Fn(&str) -> Result<(), String>,
) -> Result<(Value, i32, Vec<String>), String> {
    let mode = ProjectProtection::parse(&add.mode)?;
    if mode == ProjectProtection::Off {
        return Err("Für `protect-system add` ist `off` ungültig – nutze `remove`.".into());
    }
    if add.project_id.is_some() != add.owner.is_some() {
        return Err(
            "`--project-id` und `--owner` müssen zusammen angegeben oder beide weggelassen werden (ungebundener rein sperrender Eintrag)."
                .into(),
        );
    }
    if let Some(owner) = &add.owner {
        validate_owner_account(owner)?;
    }
    let root = absolute_folder(&add.folder)?;
    let canon = path_id::plain_path(&path_id::resolve_best_effort(Path::new(&root)))
        .to_string_lossy()
        .into_owned();
    let entry = ProtectedProjectEntry {
        root: root.clone(),
        canonical_root: Some(canon),
        mode,
        name: add.name,
        project_id: add.project_id,
        owner_account: add.owner,
    };
    validate_entry(&entry)?;
    let existing = existing_system_entry(read_system, &root)?;
    let action = RegistryAction::Upsert(entry.clone());
    let auth = if is_weakening_or_rebinding(existing.as_ref(), Some(&entry), fold_case()) {
        build_auth(
            action.label(),
            existing.as_ref(),
            Some(&entry),
            add.confirm_change.as_deref(),
            confirm_interactive,
        )?
    } else {
        WeakeningAuth {
            expected_old_binding: binding_fingerprint(existing.as_ref()),
            confirm_change: None,
            interactive_confirmed: false,
        }
    };
    let outcome = apply_system(&action, &auth)?;
    let (status, code) = if outcome.verified {
        ("ok", 0)
    } else {
        ("unverified_after_write", 1)
    };
    Ok((
        json!({
            "status": status,
            "action": "upsert",
            "root": root,
            "mode": mode.label(),
            "bound": entry.project_id.is_some() && entry.owner_account.is_some(),
            "verified": outcome.verified,
            "binding_fingerprint": binding_fingerprint(outcome.current.as_ref()),
        }),
        code,
        vec![format!(
            "System-Schutzliste aktualisiert ({status}): {} -> {}",
            entry.root,
            mode.label()
        )],
    ))
}

fn remove_system(
    rem: ProtectSystemRemoveArgs,
    absolute_folder: &dyn Fn(&str) -> Result<String, String>,
    read_system: &dyn Fn() -> SystemProtection,
    apply_system: &dyn Fn(
        &RegistryAction,
        &WeakeningAuth,
    ) -> Result<RegistryMutationOutcome, String>,
    confirm_interactive: &dyn Fn(&str) -> Result<(), String>,
) -> Result<(Value, i32, Vec<String>), String> {
    let root = absolute_folder(&rem.folder)?;
    let Some(old) = existing_system_entry(read_system, &root)? else {
        return Ok((
            json!({"status": "absent", "removed": false, "root": root}),
            0,
            vec![format!(
                "Kein Eintrag in der System-Schutzliste für {root}."
            )],
        ));
    };
    let action = RegistryAction::Remove {
        root: old.root.clone(),
    };
    let auth = build_auth(
        action.label(),
        Some(&old),
        None,
        rem.confirm_change.as_deref(),
        confirm_interactive,
    )?;
    let outcome = apply_system(&action, &auth)?;
    let (status, code) = if outcome.verified {
        ("ok", 0)
    } else {
        ("unverified_after_write", 1)
    };
    Ok((
        json!({
            "status": status,
            "action": "remove",
            "removed": outcome.verified,
            "root": old.root,
            "verified": outcome.verified,
        }),
        code,
        vec![format!(
            "System-Schutzliste entfernt ({status}): {}",
            old.root
        )],
    ))
}

/// Entrypoint for `se elevated project-protect <hex>`.
pub(in crate::cli) fn run_elevated(args: &[String]) -> Result<i32, String> {
    let encoded = args
        .first()
        .ok_or_else(|| "project_protect_request_missing".to_string())?;
    let request = decode_elevated_request(encoded)?;
    let outcome = execute_elevated_request(&request)?;
    println!(
        "{}",
        json!({"verified": outcome.verified, "current": outcome.current})
    );
    Ok(if outcome.verified { 0 } else { 1 })
}

pub(in crate::cli) fn execute_elevated_request(
    request: &ElevatedProtectRequest,
) -> Result<RegistryMutationOutcome, String> {
    let action = match &request.action {
        ElevatedAction::Upsert { entry } => RegistryAction::Upsert(entry.clone()),
        ElevatedAction::Remove { root } => RegistryAction::Remove { root: root.clone() },
    };
    let auth = WeakeningAuth {
        expected_old_binding: request.expected_old_binding.clone(),
        confirm_change: request.confirm_change.clone(),
        interactive_confirmed: false,
    };
    mutate_system_registry(&action, &auth)
}

pub(in crate::cli) fn encode_elevated_request(
    request: &ElevatedProtectRequest,
) -> Result<String, String> {
    let bytes = serde_json::to_vec(request).map_err(|e| e.to_string())?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

pub(in crate::cli) fn decode_elevated_request(
    text: &str,
) -> Result<ElevatedProtectRequest, String> {
    if text.is_empty() || text.len() % 2 != 0 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("project_protect_request_invalid".into());
    }
    let bytes = (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16))
        .collect::<Result<Vec<u8>, _>>()
        .map_err(|_| "project_protect_request_invalid".to_string())?;
    serde_json::from_slice(&bytes).map_err(|e| format!("project_protect_request_invalid: {e}"))
}

pub(super) fn apply_system_live(
    action: &RegistryAction,
    auth: &WeakeningAuth,
) -> Result<RegistryMutationOutcome, String> {
    if crate::elevate::is_elevated() {
        return mutate_system_registry(action, auth);
    }
    let request = ElevatedProtectRequest {
        action: match action {
            RegistryAction::Upsert(entry) => ElevatedAction::Upsert {
                entry: entry.clone(),
            },
            RegistryAction::Remove { root } => ElevatedAction::Remove { root: root.clone() },
        },
        expected_old_binding: auth.expected_old_binding.clone(),
        confirm_change: auth.confirm_change.clone(),
    };
    let encoded = encode_elevated_request(&request)?;
    let program = std::env::current_exe().map_err(|e| e.to_string())?;
    let args = vec![
        "elevated".to_string(),
        "project-protect".to_string(),
        encoded,
    ];
    let reason = format!(
        "Smart Explorer: System-Schutzliste aktualisieren ({} {})",
        action.label(),
        action.root()
    );
    crate::cli::hook::hook_elevate::run_elevated_program(&program, &args, &reason)?;
    verify_system_after_write(action)
}

fn verify_system_after_write(action: &RegistryAction) -> Result<RegistryMutationOutcome, String> {
    match load_system_protection() {
        SystemProtection::Unreadable(reason) => Err(format!(
            "unverified_after_write: System-Schutzliste nach erhöhtem Schreiben unlesbar ({reason})."
        )),
        SystemProtection::Absent => match action {
            RegistryAction::Remove { .. } => Ok(RegistryMutationOutcome {
                previous: None,
                current: None,
                verified: true,
            }),
            RegistryAction::Upsert(_) => Err(
                "unverified_after_write: System-Schutzliste fehlt nach dem Schreiben.".into(),
            ),
        },
        SystemProtection::Active(entries) => {
            let found = find_entry_by_root(&entries, action.root()).cloned();
            let verified = match action {
                RegistryAction::Upsert(wanted) => found.as_ref() == Some(wanted),
                RegistryAction::Remove { .. } => found.is_none(),
            };
            if !verified {
                return Err(
                    "unverified_after_write: System-Schutzliste entspricht beim Rücklesen nicht dem geschriebenen Stand."
                        .into(),
                );
            }
            Ok(RegistryMutationOutcome {
                previous: None,
                current: found,
                verified: true,
            })
        }
    }
}

pub(super) fn build_auth(
    action: &str,
    old_entry: Option<&ProtectedProjectEntry>,
    target_entry: Option<&ProtectedProjectEntry>,
    confirm_change: Option<&str>,
    confirm_interactive: &dyn Fn(&str) -> Result<(), String>,
) -> Result<WeakeningAuth, String> {
    let old_fp = binding_fingerprint(old_entry);
    let required = change_auth_fingerprint(action, old_entry, target_entry);
    if let Some(given) = confirm_change {
        if !given.eq_ignore_ascii_case(&required) {
            return Err(format!(
                "Bestätigung `--confirm-change {given}` passt nicht zu Aktion `{action}` und Zielzustand (erwartet `--confirm-change {required}`)."
            ));
        }
        return Ok(WeakeningAuth {
            expected_old_binding: old_fp,
            confirm_change: Some(given.to_string()),
            interactive_confirmed: false,
        });
    }
    let summary = format_confirmation_summary(action, old_entry, target_entry, &required);
    confirm_interactive(&summary)?;
    Ok(WeakeningAuth {
        expected_old_binding: old_fp,
        confirm_change: Some(required),
        interactive_confirmed: false,
    })
}

pub(super) fn confirm_interactive_live(summary: &str) -> Result<(), String> {
    if !crate::elevate::is_elevated() && crate::elevate::confirm_user_presence(summary).is_ok() {
        return Ok(());
    }
    if io::stdin().is_terminal() && io::stderr().is_terminal() {
        let mut err = io::stderr();
        let _ = writeln!(err, "{summary}");
        let _ = write!(err, "Zur Bestätigung `ja` eingeben: ");
        let _ = err.flush();
        let mut line = String::new();
        io::stdin()
            .read_line(&mut line)
            .map_err(|e| format!("Bestätigung konnte nicht gelesen werden: {e}"))?;
        if line.trim().eq_ignore_ascii_case("ja") {
            return Ok(());
        }
        return Err("Änderung durch den Nutzer abgebrochen.".into());
    }
    Err(format!(
        "Nicht-interaktives Abschwächen/Umbinden ohne bestätigten Ziel-Prüfcode verweigert.\n{summary}"
    ))
}

pub(super) fn describe_entry(entry: Option<&ProtectedProjectEntry>) -> String {
    match entry {
        None => "<kein Eintrag / off>".to_string(),
        Some(e) => format!(
            "root={}, canonical={}, mode={}, project_id={}, owner={}",
            e.root,
            e.canonical_root.as_deref().unwrap_or("-"),
            e.mode.label(),
            e.project_id.as_deref().unwrap_or("<ungebunden>"),
            e.owner_account.as_deref().unwrap_or("<ungebunden>")
        ),
    }
}

fn format_confirmation_summary(
    action: &str,
    old_entry: Option<&ProtectedProjectEntry>,
    target_entry: Option<&ProtectedProjectEntry>,
    required_digest: &str,
) -> String {
    format!(
        "Smart Explorer Projektschutz-Änderung ({action}):\n  Alt:  {}\n  Ziel: {}\n  Für nicht-interaktive Verwaltung: --confirm-change {required_digest}",
        describe_entry(old_entry),
        describe_entry(target_entry),
    )
}

fn existing_system_entry(
    read_system: &dyn Fn() -> SystemProtection,
    root: &str,
) -> Result<Option<ProtectedProjectEntry>, String> {
    match read_system() {
        SystemProtection::Absent => Ok(None),
        SystemProtection::Active(entries) => Ok(find_entry_by_root(&entries, root).cloned()),
        SystemProtection::Unreadable(reason) => Err(format!(
            "System-Schutzliste beschädigt/unlesbar ({reason}) – automatisches Überschreiben verweigert."
        )),
    }
}

pub(super) fn find_entry_by_root<'a>(
    entries: &'a [ProtectedProjectEntry],
    root: &str,
) -> Option<&'a ProtectedProjectEntry> {
    let key = lexical_key(root, fold_case())?;
    entries
        .iter()
        .find(|e| lexical_key(&e.root, fold_case()).as_ref() == Some(&key))
}
