//! Random placeholders (plan docs/plaene/2026-11-29-namen-sperre-mcp D10):
//! a hit of an entry with random placeholders is shown as `⟦#` + eight hex
//! digits + `⟧`, fresh for every hit of every output: two hits of the same
//! value get two placeholders, the same file read twice gets new ones, and
//! no placeholder of a session is ever handed out twice. Nothing in it
//! names the entry, its label or its value, so a placeholder whose value
//! follows from its place (`C:\Users\⟦#…⟧`) tells nothing about any other.
//!
//! The book of one store handle (one `se mcp` session holds one) keeps
//! placeholder → found text in memory only, so the agent's inputs can be
//! restored; it is never written anywhere (store, journal, log) and is used
//! only to resolve inputs, never to mask an output again. User 2026-11-29:
//! „im ram speichern ist ok, wird aber nicht für widerholte reads der selben
//! datei verwendet. und ram dafür wird limitert und alte masken expiren.“
//! Values are zeroed when they leave the book.
//!
//! Tokens are the session counter through a keyed 32-bit Feistel
//! permutation: unique for 2^32 placeholders per session without keeping
//! old ones, and unpredictable without the session's random key.
use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

/// Hex digits of a random placeholder.
pub(crate) const TOKEN_DIGITS: usize = 8;

/// Most bytes of found text one session keeps (the user asked for a bound;
/// the number is our choice): 64 MiB holds the values of far more hits than
/// an agent works with at once (a value is a name, a path, a number), and
/// stays small beside the memory of the agent host. When it is reached the
/// oldest placeholders are dropped first.
pub(crate) const MAX_VALUE_BYTES: usize = 64 * 1024 * 1024;

/// How long a placeholder resolves after it was shown (the user asked for
/// expiry; the number is our choice): an hour covers reading a place and
/// editing it in the same task; later the agent reads the place again.
pub(crate) const LIFETIME: Duration = Duration::from_secs(60 * 60);

struct Held {
    value: Zeroizing<Vec<u8>>,
    created: Instant,
}

#[derive(Default)]
struct State {
    counter: u32,
    values: HashMap<String, Held>,
    /// Tokens in the order they were issued (also the order they expire).
    order: VecDeque<String>,
    bytes: usize,
}

impl State {
    fn remove_oldest(&mut self) {
        if let Some(token) = self.order.pop_front() {
            if let Some(held) = self.values.remove(&token) {
                self.bytes -= held.value.len();
            }
        }
    }

    fn expire(&mut self, now: Instant, lifetime: Duration) {
        while let Some(token) = self.order.front() {
            let old = self
                .values
                .get(token)
                .is_none_or(|held| now.saturating_duration_since(held.created) >= lifetime);
            if !old {
                break;
            }
            self.remove_oldest();
        }
    }
}

/// The random placeholders of one session and the found text of each.
pub(crate) struct RandomBook {
    key: Zeroizing<[u8; 32]>,
    max_bytes: usize,
    lifetime: Duration,
    state: Mutex<State>,
}

impl Default for RandomBook {
    fn default() -> Self {
        Self::with_limits(MAX_VALUE_BYTES, LIFETIME)
    }
}

impl std::fmt::Debug for RandomBook {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RandomBook").finish_non_exhaustive()
    }
}

impl RandomBook {
    /// A book with its own bound and lifetime (tests use small ones).
    pub(crate) fn with_limits(max_bytes: usize, lifetime: Duration) -> Self {
        let mut key = Zeroizing::new([0u8; 32]);
        // Without random numbers the tokens stay unique, only predictable;
        // they never carry a value either way.
        let _ = getrandom::getrandom(&mut key[..]);
        Self {
            key,
            max_bytes,
            lifetime,
            state: Mutex::new(State::default()),
        }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A new placeholder token for `value`.
    pub(crate) fn issue(&self, value: Vec<u8>) -> String {
        self.issue_at(value, Instant::now())
    }

    /// [`RandomBook::issue`] at `now` (an injectable clock for tests).
    pub(crate) fn issue_at(&self, value: Vec<u8>, now: Instant) -> String {
        let value = Zeroizing::new(value);
        let mut state = self.state();
        state.expire(now, self.lifetime);
        let token = format!("{:08x}", permute(&self.key, state.counter));
        state.counter = state.counter.wrapping_add(1);
        if value.len() > self.max_bytes {
            // Larger than the whole bound: shown, but not kept.
            return token;
        }
        while state.bytes + value.len() > self.max_bytes && !state.order.is_empty() {
            state.remove_oldest();
        }
        state.bytes += value.len();
        state.order.push_back(token.clone());
        state.values.insert(
            token.clone(),
            Held {
                value,
                created: now,
            },
        );
        token
    }

    /// The found text `token` stands for, while this session holds it.
    pub(crate) fn value_of(&self, token: &str) -> Option<Vec<u8>> {
        self.value_of_at(token, Instant::now())
    }

    /// [`RandomBook::value_of`] at `now`.
    pub(crate) fn value_of_at(&self, token: &str, now: Instant) -> Option<Vec<u8>> {
        let mut state = self.state();
        state.expire(now, self.lifetime);
        state.values.get(token).map(|held| held.value.to_vec())
    }

    /// Number of placeholders held now.
    pub(crate) fn len(&self) -> usize {
        self.state().values.len()
    }
}

/// A keyed permutation of 32-bit numbers: four Feistel rounds over 16-bit
/// halves with SHA-256 of key, round and half as the round function.
fn permute(key: &[u8; 32], number: u32) -> u32 {
    let (mut left, mut right) = ((number >> 16) as u16, number as u16);
    for round in 0u8..4 {
        let digest = Sha256::new()
            .chain_update(key)
            .chain_update([round])
            .chain_update(right.to_le_bytes())
            .finalize();
        let mixed = left ^ u16::from_le_bytes([digest[0], digest[1]]);
        left = right;
        right = mixed;
    }
    (u32::from(left) << 16) | u32::from(right)
}
