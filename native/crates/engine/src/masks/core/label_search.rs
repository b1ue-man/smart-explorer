//! Searching for every value of the entries with one label (plan
//! docs/plaene/2026-11-29-namen-sperre-mcp D7, K1): `⟦Label⟧` without a
//! number as the whole pattern of `grep` or `search`. The search runs the
//! matching of the masking itself (literal, regex, fuzzy with the widening
//! and the word rule of D8, every encoding and JSON escape) with only the
//! entries of that label, so it finds exactly what the masking shows as
//! `⟦Label-N⟧` or `⟦Label-N.V⟧`. The caller masks what it shows with the
//! whole set as always.
use std::ops::Range;
use std::sync::Arc;

use super::encodings::Encodings;
use super::mask_set::{char_aligned, MaskSet};
use super::matcher::Matcher;
use super::scan::{self, Mode};

/// The values of one label, ready to search texts and bytes.
pub struct LabelSearch {
    label: String,
    matcher: Matcher,
    encodings: Arc<Encodings>,
}

impl std::fmt::Debug for LabelSearch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LabelSearch")
            .field("label", &self.label)
            .finish_non_exhaustive()
    }
}

impl LabelSearch {
    /// The label searched for.
    pub fn label(&self) -> &str {
        &self.label
    }

    /// Byte ranges of the values in `text` (UTF-8 and its JSON escapes),
    /// sorted, disjoint and on character boundaries.
    pub fn find(&self, text: &str) -> Vec<Range<usize>> {
        let found = scan::scan(
            &self.matcher,
            &self.encodings,
            text.as_bytes(),
            Mode::text(),
        );
        char_aligned(text, found.hits)
            .into_iter()
            .map(|hit| hit.start..hit.end)
            .collect()
    }

    /// Byte ranges of the values in `bytes` in every encoding the masking
    /// reads (UTF-8, UTF-16, the code pages, JSON escapes).
    pub fn find_bytes(&self, bytes: &[u8]) -> Vec<Range<usize>> {
        scan::scan(&self.matcher, &self.encodings, bytes, Mode::bytes(bytes))
            .hits
            .into_iter()
            .map(|hit| hit.start..hit.end)
            .collect()
    }
}

impl MaskSet {
    /// The search for every value of the enabled entries labelled `label`
    /// (exactly as written); `None` when no enabled entry has it.
    pub fn label_search(&self, label: &str) -> Option<LabelSearch> {
        let entries: Vec<_> = self
            .entry_docs
            .iter()
            .filter(|(_, entry)| entry.label == label)
            .map(|(list, entry)| (*list, entry))
            .collect();
        if entries.is_empty() {
            return None;
        }
        let matcher = Matcher::compile(entries)
            .ok()?
            .with_own_words_of(&self.matcher);
        Some(LabelSearch {
            label: label.to_string(),
            matcher,
            encodings: Arc::clone(&self.encodings),
        })
    }

    /// The labels of the enabled entries, sorted, each once.
    pub fn labels(&self) -> Vec<String> {
        let mut labels: Vec<String> = self
            .entry_docs
            .iter()
            .map(|(_, entry)| entry.label.clone())
            .collect();
        labels.sort();
        labels.dedup();
        labels
    }
}
