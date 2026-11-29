//! `⟦Label⟧` without a number in the arguments of the agent (plan
//! docs/plaene/2026-11-29-namen-sperre-mcp D7): as the whole `pattern` of
//! `grep` or the whole `query` of `search` it stays as written and the tool
//! searches every value of the entries with that label
//! (`MaskSet::label_search`); in every other input it is refused, with the
//! way that works instead.
use crate::masks::{label_placeholder_in, label_query, LabelSearch, MaskSet};

/// Whether argument `key` of `tool` is a label search that the restoring
/// leaves as it is.
pub(in crate::cli::mcp) fn keeps(tool: &str, key: &str, text: &str) -> bool {
    matches!((tool, key), ("grep", "pattern") | ("search", "query")) && label_query(text).is_some()
}

/// The refusal of a placeholder without a number in argument `at` of
/// `tool`, if `text` holds one.
pub(in crate::cli::mcp) fn refusal(tool: &str, at: &str, text: &str) -> Option<String> {
    let shown = label_placeholder_in(text)?;
    let label = label_query(shown).unwrap_or_default();
    Some(if tool == "replace" {
        format!(
            "argument `{at}`: {shown} without a number stands for every value of the entries labelled {label}; `replace` does not take it: find the places with `grep` and `pattern` {shown}, then change them with `edit` (or `replace` each placeholder grep shows)"
        )
    } else {
        format!(
            "argument `{at}`: {shown} without a number stands for every value of the entries labelled {label}; only the whole `pattern` of `grep` and the whole `query` of `search` take it; elsewhere write a placeholder exactly as Smart Explorer showed it"
        )
    })
}

/// The search a `grep` pattern or a `search` query asks for: `None` for an
/// ordinary pattern or while no list is active (then `⟦Label⟧` is text).
pub(in crate::cli::mcp) fn search_of(
    set: &MaskSet,
    text: &str,
) -> Result<Option<LabelSearch>, String> {
    if set.is_empty() {
        return Ok(None);
    }
    let Some(label) = label_query(text) else {
        return Ok(None);
    };
    match set.label_search(label) {
        Some(search) => Ok(Some(search)),
        None => Err(format!(
            "no entry of an active mask list is labelled {label}; the labels are {} (a literal ⟦ is written ⟦⟦)",
            set.labels().join(", ")
        )),
    }
}
