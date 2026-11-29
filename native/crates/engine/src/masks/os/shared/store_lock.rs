//! The lock rules for the agent hook without the store key (plan D3/D4):
//! `state.json` carries the rules of the enabled lists that lock something,
//! the side flag in the secret store guards the switch-off as before
//! (`lockdown_state`). Fail closed: whenever the lockdown is on but the
//! rules cannot be trusted (an older `state.json` without rules, a state
//! that says off while the side flag says on, an unreadable file, a regex
//! that no longer compiles) the answer is `Unknown`.
use std::path::Path;

use super::platform;
use super::side::Side;
use super::store::{default_dir, lockdown_state_in, read_bounded, MaskStore, STATE_FILE};
use crate::masks::core::doc::{StateDoc, MAX_STATE_BYTES};
use crate::masks::core::lock_rules::{LockRules, LockState};
use crate::masks::core::model::LockdownState;

/// The lock rules of the user's store, without its key (agent hook).
pub fn lock_state() -> LockState {
    lock_state_in(
        &default_dir(),
        &Side::Secrets,
        platform::CASE_INSENSITIVE_PATHS,
    )
}

impl MaskStore {
    /// The lock rules of this store (`lock_state` for its directory).
    pub fn lock_state(&self) -> LockState {
        lock_state_in(
            &self.inner.dir,
            &self.inner.side,
            platform::CASE_INSENSITIVE_PATHS,
        )
    }
}

/// `fold`: paths of this host ignore case.
pub(crate) fn lock_state_in(dir: &Path, side: &Side, fold: bool) -> LockState {
    match lockdown_state_in(dir, side) {
        LockdownState::Off => LockState::Off,
        LockdownState::Unknown => LockState::Unknown,
        LockdownState::On => rules_in(dir, fold).map_or(LockState::Unknown, LockState::Rules),
    }
}

fn rules_in(dir: &Path, fold: bool) -> Option<LockRules> {
    let bytes = read_bounded(&dir.join(STATE_FILE), MAX_STATE_BYTES).ok()??;
    let state = StateDoc::decode(&bytes).ok()?;
    if !state.lockdown {
        // The side flag holds the lockdown on, the file says off: the file
        // was changed, its rules are not the store's.
        return None;
    }
    let lists = state.lists.filter(|lists| !lists.is_empty())?;
    LockRules::compile(&lists, fold).ok()
}
