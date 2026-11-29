//! Management of the regex rules and the mode of a list (plan D3), with the
//! direction rules of `rights::rule_change` and `rights::mode_change`. Path
//! rules stay in `admin::add_scope`/`admin::remove_scope`.
use super::doc::StoreDoc;
use super::lock_rules::{validate_scope_pattern, ScopeMode};
use super::model::{Actor, ListId, MaskError};
use super::rights::{check, mode_change, rule_change};

/// Adds a regex rule; returns it as stored.
pub(crate) fn add_scope_pattern(
    doc: &mut StoreDoc,
    actor: Actor,
    list: ListId,
    pattern: &str,
) -> Result<String, MaskError> {
    let pattern = validate_scope_pattern(pattern)?;
    let list_doc = doc.list_mut(list).ok_or(MaskError::NoSuchList(list))?;
    check(actor, list_doc, rule_change(list_doc.scope_mode, true))?;
    if !list_doc.scope_patterns.contains(&pattern) {
        list_doc.scope_patterns.push(pattern.clone());
        doc.config_generation += 1;
    }
    Ok(pattern)
}

/// Removes a regex rule (exactly as stored).
pub(crate) fn remove_scope_pattern(
    doc: &mut StoreDoc,
    actor: Actor,
    list: ListId,
    pattern: &str,
) -> Result<(), MaskError> {
    let list_doc = doc.list_mut(list).ok_or(MaskError::NoSuchList(list))?;
    if !list_doc.scope_patterns.iter().any(|p| p == pattern) {
        return Err(MaskError::NoSuchScope(pattern.to_string()));
    }
    check(actor, list_doc, rule_change(list_doc.scope_mode, false))?;
    list_doc.scope_patterns.retain(|p| p != pattern);
    doc.config_generation += 1;
    Ok(())
}

/// Switches the mode of a list; the rules stay.
pub(crate) fn set_scope_mode(
    doc: &mut StoreDoc,
    actor: Actor,
    list: ListId,
    mode: ScopeMode,
) -> Result<(), MaskError> {
    let list_doc = doc.list_mut(list).ok_or(MaskError::NoSuchList(list))?;
    if list_doc.scope_mode == mode {
        return Ok(());
    }
    check(actor, list_doc, mode_change(list_doc, mode))?;
    list_doc.scope_mode = mode;
    doc.config_generation += 1;
    Ok(())
}
