//! Who may change what (plan S2 and the contract): every actor may create a
//! list; strengthening changes (add entries, enable, lock, raise a
//! tolerance, add a rule in mode `Allow`, remove one in mode `Deny`, switch
//! a list without rules from `Allow` to `Deny`) are refused to the agent on
//! a locked list; weakening changes (unlock, disable, remove, delete, change
//! a value, lower a tolerance, the opposite rule changes) need
//! `VerifiedUser`; clear text only reaches `Gui`.
use super::doc::{EntryDoc, ListDoc};
use super::fold::fold_pattern;
use super::lock_rules::ScopeMode;
use super::model::{Actor, EntryKind, EntryUpdate, MaskError, RandomMode};

/// Direction of a change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Change {
    Strengthen,
    Weaken,
}

pub(crate) fn check(actor: Actor, list: &ListDoc, change: Change) -> Result<(), MaskError> {
    match change {
        Change::Weaken if actor != Actor::VerifiedUser => Err(MaskError::NotAllowed(
            "die Änderung schwächt den Schutz und braucht die Bestätigung des Nutzers".into(),
        )),
        Change::Strengthen if actor == Actor::Agent && list.locked => {
            Err(MaskError::Locked(list.name.clone()))
        }
        _ => Ok(()),
    }
}

/// Direction of adding (`adding`) or removing a rule of a list in `mode`:
/// in `Allow` a rule locks, in `Deny` it frees (plan D3).
pub(crate) fn rule_change(mode: ScopeMode, adding: bool) -> Change {
    match (mode, adding) {
        (ScopeMode::Allow, true) | (ScopeMode::Deny, false) => Change::Strengthen,
        (ScopeMode::Allow, false) | (ScopeMode::Deny, true) => Change::Weaken,
    }
}

/// Direction of a mode switch. `Deny` → `Allow` frees everything outside
/// the rules. `Allow` → `Deny` locks everything else but frees the paths the
/// rules locked, so it strengthens only for a list without rules.
pub(crate) fn mode_change(list: &ListDoc, mode: ScopeMode) -> Change {
    let without_rules = list.scopes.is_empty() && list.scope_patterns.is_empty();
    match (list.scope_mode, mode) {
        (ScopeMode::Allow, ScopeMode::Deny) if without_rules => Change::Strengthen,
        (before, after) if before == after => Change::Strengthen,
        _ => Change::Weaken,
    }
}

pub(crate) fn check_reveal(actor: Actor) -> Result<(), MaskError> {
    if actor == Actor::Gui {
        Ok(())
    } else {
        Err(MaskError::NotAllowed(
            "Klartext der Einträge zeigt nur die Desktop-Oberfläche".into(),
        ))
    }
}

/// Classifies an entry update: it strengthens only when the value stays,
/// every flag finds at least as much as before and random placeholders that
/// apply (with the general setting `general`) keep applying (plan
/// 2026-11-29 D10).
pub(crate) fn classify_update(entry: &EntryDoc, update: &EntryUpdate, general: bool) -> Change {
    if let Some(random) = update.random {
        let before = RandomMode::from_stored(entry.random).effective(general);
        if before && !random.effective(general) {
            return Change::Weaken;
        }
    }
    if update
        .value
        .as_ref()
        .is_some_and(|value| *value != entry.value)
    {
        return Change::Weaken;
    }
    if update.case_sensitive == Some(true) && !entry.case_sensitive {
        return Change::Weaken;
    }
    if update.whole_word == Some(true) && !entry.whole_word {
        return Change::Weaken;
    }
    if let Some(tolerance) = update.tolerance {
        if entry.kind == EntryKind::Fuzzy {
            let len = fold_pattern(&entry.value).len();
            if !tolerance.covers(entry.tolerance, len) {
                return Change::Weaken;
            }
        }
    }
    Change::Strengthen
}
