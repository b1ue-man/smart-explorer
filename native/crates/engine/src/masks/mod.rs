//! Mask lists (plan docs/plaene/2026-11-28-ersetzen-masken-shell, S2 and the
//! contract „Verträge zwischen den Paketen“ point 1).
//!
//! A mask list holds entries (literal, Rust `regex`, fuzzy with a tolerance),
//! lock rules (a mode `Allow`/`Deny`, path rules in se target notation and
//! regex rules on local paths, plan docs/plaene/2026-11-29-namen-sperre-mcp
//! D3), an enabled and a locked flag. Every
//! output to an agent runs through [`MaskSet::mask`] (real value →
//! placeholder `⟦Label-N⟧`, a found variant `⟦Label-N.V⟧`), every input of the
//! agent through [`MaskSet::unmask`] (placeholder → real value). The
//! assignment placeholder ↔ value is kept per list and never reused, so a
//! placeholder means the same value in every process and session.
//!
//! - `core/`: data model, folding, fuzzy rule (two budgets, reference
//!   docs/refs/maskierung-fuzzy-ersetzen-2026-11-28.md §2.4), matching,
//!   placeholders, the masking set and the stream masker. Platform-free.
//! - `os/`: the sealed store under `<app data>/masks/` (ChaCha20-Poly1305,
//!   key in the se secret store), `state.json` for the agent hook, the
//!   integrity guard, the guarded paths (se app data, agent host
//!   configuration).
//!
//! Bytes (`MaskSet::mask_bytes`, the stream masker) are read in every
//! encoding the agent could see a value in (plan E, R1): UTF-8, UTF-16LE/BE
//! (BOM or NUL pattern), Windows-1252, the ANSI and OEM code pages the OS
//! adapter reports, and JSON escapes (`\uXXXX`, also escaped twice) of each.
//! A placeholder in UTF-16 text is written in UTF-16; `unmask_bytes`
//! restores the found bytes exactly.
//!
//! A hit inside a longer word or identifier masks the whole word as a
//! variant, and a fuzzy variant that is a keyword or a frequent word is no
//! hit (plan docs/plaene/2026-11-29-namen-sperre-mcp D8). `⟦Label⟧` without
//! a number finds every value of a label ([`MaskSet::label_search`], D7);
//! [`MaskStore::placeholders`] names the assigned placeholders. An entry
//! with random placeholders (its own setting or the store's general one,
//! on by default, D10) shows each hit as a fresh `⟦#xxxxxxxx⟧` that only
//! the store handle of the session resolves, from memory.
//!
//! Without an enabled entry the masking set is empty and leaves every text
//! byte-identical, so surfaces without mask lists behave as before.
// The CLI, the MCP layer and the GUI consume this API (packages P4a, P5, P6);
// helpers of the model that only they reach are unused inside this crate.
#![allow(dead_code)]

mod core;
mod os;

pub use self::core::label_search::LabelSearch;
pub use self::core::lock_rules::{validate_scope_pattern, LockRules, LockState, ScopeMode};
pub use self::core::mask_set::{MaskSet, MaskedText};
pub use self::core::model::{
    Actor, AssignedPlaceholder, EntryId, EntryKind, EntryRandom, EntrySummary, EntryUpdate,
    EntryWithValue, ListId, ListSummary, LockdownState, MaskError, NewEntry, RandomMode, Tampered,
    Tolerance, UnmaskError, DEFAULT_LABEL,
};
pub use self::core::placeholder::{
    is_placeholder_text, label_placeholder_in, label_query, PLACEHOLDER_CLOSE, PLACEHOLDER_OPEN,
};
pub use self::core::scope::{Scope, ScopeKind};
pub use self::core::stream::{StreamMasker, STREAM_IDLE_RELEASE};
pub use self::os::guard::IntegrityGuard;
pub use self::os::guarded::{
    guarded_overlap, guarded_paths, host_managed_dirs, host_setting_tails, installation_paths,
    read_guarded_paths, refers_to_any_path, refers_to_guarded,
};
pub use self::os::store::{lockdown_state, MaskStore};
pub use self::os::store_lock::lock_state;
