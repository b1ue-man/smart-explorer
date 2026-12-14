//! Serialized mutations of the local store's protection field and the
//! system-wide trusted `protected-projects.json` registry (plan T1-08, R2-F).
//!
//! Separates optimistic old-state comparison (`expected_old_binding`) from
//! action+target authorization (`confirm_change_digest`), always re-verifies
//! under the exclusive lock, never overwrites a corrupted registry with an
//! empty one, and strictly re-reads after every write.
use std::path::Path;

use super::path_id;
use super::protect::same_root;
use super::protect::{parse_system_bytes, SystemProtection};
use super::store::ProjectStore;
use crate::project::core::protect::{
    binding_fingerprint, change_auth_fingerprint, is_weakening_or_rebinding, lexical_key,
    validate_doc, validate_entry, ProtectedProjectEntry, ProtectedProjectsDoc, PROTECTED_MAX_BYTES,
};
use crate::project::core::types::{ProjectProtection, ProjectRecord};
use crate::project::os::platform;

/// Action requested against the system protection registry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegistryAction {
    Upsert(ProtectedProjectEntry),
    Remove { root: String },
}

impl RegistryAction {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Upsert(_) => "upsert",
            Self::Remove { .. } => "remove",
        }
    }

    pub fn root(&self) -> &str {
        match self {
            Self::Upsert(e) => &e.root,
            Self::Remove { root } => root,
        }
    }

    pub fn target_binding(&self) -> Option<&ProtectedProjectEntry> {
        match self {
            Self::Upsert(e) => Some(e),
            Self::Remove { .. } => None,
        }
    }
}

/// Separated state comparison and target-bound confirmation for weakening/
/// rebinding changes (plan R2-F, Tor 2 T2-05).
///
/// NOTE: `expected_old_binding` is MANDATORY (including for absent entries via
/// `binding_fingerprint(None)`) so concurrent mutations under lock never race.
/// `confirm_change` binds an explicit confirmation in an already authorized
/// administrative path to `(action, old_binding, target_binding)`; an unkeyed
/// hash never grants privilege on its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WeakeningAuth {
    /// Mandatory expected fingerprint of the existing binding read before locking.
    pub expected_old_binding: String,
    /// Confirmation digest bound to `(action, old_binding, target_binding)`.
    pub confirm_change: Option<String>,
    /// True only when an interactive user-presence dialog or TTY prompt
    /// confirmed this exact `(action, old_binding, target_binding)` tuple.
    pub interactive_confirmed: bool,
}

impl WeakeningAuth {
    /// Explicit auth for inserting a brand-new binding (when no entry existed).
    pub fn for_initial() -> Self {
        Self::for_previous(None)
    }

    /// Explicit auth carrying the pre-lock fingerprint of `previous`.
    pub fn for_previous(previous: Option<&ProtectedProjectEntry>) -> Self {
        Self {
            expected_old_binding: binding_fingerprint(previous),
            confirm_change: None,
            interactive_confirmed: false,
        }
    }
}

/// Outcome of mutating a local project record's protection mode under lock,
/// including live read-back verification (Tor 2 R2-11).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalMutationOutcome {
    pub previous_mode: ProjectProtection,
    pub record: ProjectRecord,
    pub verified: bool,
}

/// Outcome of mutating the system protection registry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegistryMutationOutcome {
    pub previous: Option<ProtectedProjectEntry>,
    pub current: Option<ProtectedProjectEntry>,
    pub verified: bool,
}

/// Applies `action` to `doc` in memory with full validation, old-binding check
/// and target-bound weakening authorization (pure core helper also used by tests).
pub fn apply_doc_mutation(
    doc: &mut ProtectedProjectsDoc,
    action: &RegistryAction,
    auth: &WeakeningAuth,
    fold_case: bool,
) -> Result<(Option<ProtectedProjectEntry>, Option<ProtectedProjectEntry>), String> {
    validate_doc(doc, fold_case)?;
    if let RegistryAction::Upsert(entry) = action {
        validate_entry(entry)?;
    }
    let key = lexical_key(action.root(), fold_case)
        .ok_or_else(|| format!("Ungültiger absoluter Pfad `{}`.", action.root()))?;
    let idx = doc
        .projects
        .iter()
        .position(|e| lexical_key(&e.root, fold_case).as_ref() == Some(&key));
    let previous = idx.map(|i| doc.projects[i].clone());
    let target = action.target_binding();

    // 1. Mandatory old-state comparison under lock (rejects stale concurrent
    //    changes, including same-mode rebinding and absent -> present races!).
    if auth.expected_old_binding.trim().is_empty() {
        return Err(
            "Erwarteter Altstand (`expected_old_binding`) fehlt – Änderung unter Sperre verweigert."
                .into(),
        );
    }
    let actual_old = binding_fingerprint(previous.as_ref());
    if !auth.expected_old_binding.eq_ignore_ascii_case(&actual_old) {
        return Err(format!(
            "System-Schutzliste wurde zwischenzeitlich geändert (erwarteter Altstand {}, aktuell {actual_old}) – Vorgang abgebrochen.",
            auth.expected_old_binding
        ));
    }

    // 2. Weakening or rebinding requires explicit authorization bound to
    //    (action, old_binding, target_binding) — never just an old-state hash!
    let weakens = is_weakening_or_rebinding(previous.as_ref(), target, fold_case);
    if weakens {
        let required_digest = change_auth_fingerprint(action.label(), previous.as_ref(), target);
        if !auth.interactive_confirmed {
            match auth.confirm_change.as_deref() {
                Some(given) if given.eq_ignore_ascii_case(&required_digest) => {}
                Some(_) => {
                    return Err(format!(
                        "Bestätigung passt nicht zu Aktion `{}` und dem konkreten Zielzustand (erwartet --confirm-change {required_digest}).",
                        action.label()
                    ));
                }
                None => {
                    return Err(format!(
                        "Abschwächen oder Ändern einer bestehenden Projektbindung erfordert ausdrückliche Bestätigung (für nicht-interaktive Verwaltung: --confirm-change {required_digest})."
                    ));
                }
            }
        }
    }

    match (idx, action) {
        (Some(i), RegistryAction::Upsert(entry)) => {
            doc.projects[i] = entry.clone();
        }
        (None, RegistryAction::Upsert(entry)) => {
            doc.projects.push(entry.clone());
        }
        (Some(i), RegistryAction::Remove { .. }) => {
            doc.projects.remove(i);
        }
        (None, RegistryAction::Remove { .. }) => {}
    }
    doc.projects
        .sort_by(|a, b| a.root.to_lowercase().cmp(&b.root.to_lowercase()));
    validate_doc(doc, fold_case)?;
    Ok((previous, target.cloned()))
}

/// Executes a serialized, locked, atomic and strictly re-read mutation of the
/// OS system-wide `protected-projects.json` (plan T1-08, R2-F).
pub fn mutate_system_registry(
    action: &RegistryAction,
    auth: &WeakeningAuth,
) -> Result<RegistryMutationOutcome, String> {
    let _lock = platform::lock_system_protected()
        .map_err(|e| format!("System-Schutzliste konnte nicht gesperrt werden: {e}"))?;

    // Strict read under lock: NEVER overwrite a corrupted/untrusted registry!
    let mut doc = match platform::read_system_protected(PROTECTED_MAX_BYTES) {
        Ok(None) => ProtectedProjectsDoc::default(),
        Ok(Some(bytes)) => match parse_system_bytes(&bytes) {
            SystemProtection::Active(projects) => ProtectedProjectsDoc {
                schema: crate::project::core::protect::PROTECTED_SCHEMA,
                projects,
            },
            SystemProtection::Unreadable(reason) => {
                return Err(format!(
                    "System-Schutzliste ist beschädigt oder nicht vertrauenswürdig ({reason}) – automatisches Überschreiben verweigert."
                ));
            }
            SystemProtection::Absent => ProtectedProjectsDoc::default(),
        },
        Err(error) => {
            return Err(format!(
                "System-Schutzliste nicht vertrauenswürdig lesbar ({error}) – automatisches Überschreiben verweigert."
            ));
        }
    };

    let (previous, current) = apply_doc_mutation(&mut doc, action, auth, platform::fold_case())?;

    if doc.projects.is_empty() {
        platform::remove_system_protected()
            .map_err(|e| format!("System-Schutzliste konnte nicht entfernt werden: {e}"))?;
        let verify = platform::read_system_protected(PROTECTED_MAX_BYTES).map_err(|e| {
            format!("unverified_after_write: Rücklesen nach Entfernen fehlgeschlagen: {e}")
        })?;
        if verify.is_some() {
            return Err(
                "unverified_after_write: System-Schutzliste existiert nach Entfernen weiterhin."
                    .into(),
            );
        }
        return Ok(RegistryMutationOutcome {
            previous,
            current: None,
            verified: true,
        });
    }

    let bytes = serde_json::to_vec_pretty(&doc)
        .map_err(|e| format!("Serialisierung fehlgeschlagen: {e}"))?;
    if bytes.len() as u64 > PROTECTED_MAX_BYTES {
        return Err(format!(
            "System-Schutzliste überschreitet das zulässige Größenlimit ({} > {PROTECTED_MAX_BYTES} Bytes) – Schreiben verweigert.",
            bytes.len()
        ));
    }
    platform::write_system_protected(&bytes)
        .map_err(|e| format!("System-Schutzliste konnte nicht geschrieben werden: {e}"))?;

    // Strict re-read verification (plan T1-08, R2-F)
    let reread = platform::read_system_protected(PROTECTED_MAX_BYTES)
        .map_err(|e| format!("unverified_after_write: Rücklesen fehlgeschlagen: {e}"))?;
    let verified = match reread {
        Some(raw) => match parse_system_bytes(&raw) {
            SystemProtection::Active(projects) => projects == doc.projects,
            _ => false,
        },
        None => false,
    };
    if !verified {
        return Err(
            "unverified_after_write: System-Schutzliste stimmt beim Rücklesen nicht mit dem geschriebenen Stand überein."
                .into(),
        );
    }
    Ok(RegistryMutationOutcome {
        previous,
        current,
        verified: true,
    })
}

/// Builds a bound `ProtectedProjectEntry` for a local `ProjectRecord` using
/// canonical root and the current OS account identity (plan R2-A).
pub fn entry_for_record(
    record: &ProjectRecord,
    mode: ProjectProtection,
) -> Result<ProtectedProjectEntry, String> {
    let canon = path_id::plain_path(&path_id::resolve_best_effort(Path::new(&record.root)))
        .to_string_lossy()
        .into_owned();
    let owner = platform::current_os_account()?;
    let entry = ProtectedProjectEntry {
        root: record.root.clone(),
        canonical_root: Some(canon),
        mode,
        name: Some(record.name.clone()),
        project_id: Some(record.id.clone()),
        owner_account: Some(owner),
    };
    validate_entry(&entry)?;
    Ok(entry)
}

/// Updates only `ProjectRecord.protection` in `store` under the private store
/// lock, re-reading the fresh record before AND after writing to verify persistence.
pub fn set_local_protection(
    store: &ProjectStore,
    project_id: &str,
    new_mode: ProjectProtection,
    auth: &WeakeningAuth,
) -> Result<LocalMutationOutcome, String> {
    let _guard = store.lock()?;
    let mut fresh = store.read_record(project_id)?;
    let old_mode = fresh.protection;
    let old_entry = (old_mode != ProjectProtection::Off)
        .then(|| entry_for_record(&fresh, old_mode))
        .transpose()?;
    let new_entry = (new_mode != ProjectProtection::Off)
        .then(|| entry_for_record(&fresh, new_mode))
        .transpose()?;
    if auth.expected_old_binding.trim().is_empty() {
        return Err(
            "Erwarteter lokaler Altstand (`expected_old_binding`) fehlt – Änderung verweigert."
                .into(),
        );
    }
    let actual = binding_fingerprint(old_entry.as_ref());
    if !auth.expected_old_binding.eq_ignore_ascii_case(&actual) {
        return Err(format!(
            "Lokaler Projektschutz wurde zwischenzeitlich geändert (erwartet {}, aktuell {actual}).",
            auth.expected_old_binding
        ));
    }
    if is_weakening_or_rebinding(
        old_entry.as_ref(),
        new_entry.as_ref(),
        platform::fold_case(),
    ) && !auth.interactive_confirmed
    {
        let required =
            change_auth_fingerprint("local_protect", old_entry.as_ref(), new_entry.as_ref());
        match auth.confirm_change.as_deref() {
            Some(given) if given.eq_ignore_ascii_case(&required) => {}
            _ => {
                return Err(format!(
                    "Abschwächen des lokalen Projektschutzes von `{}` auf `{}` erfordert Bestätigung (--confirm-change {required}).",
                    old_mode.label(),
                    new_mode.label()
                ));
            }
        }
    }
    fresh.protection = new_mode;
    store.save_locked(&fresh)?;
    match store.read_record(project_id) {
        Ok(reread) => {
            let verified = reread.protection == new_mode
                && reread.id == fresh.id
                && same_root(&reread.root, &fresh.root, platform::fold_case());
            Ok(LocalMutationOutcome {
                previous_mode: old_mode,
                record: reread,
                verified,
            })
        }
        Err(_) => Ok(LocalMutationOutcome {
            previous_mode: old_mode,
            record: fresh,
            verified: false,
        }),
    }
}
