//! The masking set of the enabled lists: real value → placeholder for every
//! output to an agent, placeholder → real value for every input of it.
//! A placeholder needed for the first time is assigned through the store
//! (`Allocate`) and saved before it is shown, so another process resolves
//! it and never hands out the same number for another value.
use std::ops::Range;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError, RwLock};

use super::doc::{EntryDoc, StoreDoc};
use super::encodings::Encodings;
use super::lock_rules::ScopeMode;
use super::matcher::Matcher;
use super::model::{EntryKind, ListId, MaskError, UnmaskError};
use super::placeholder;
use super::random::RandomBook;
use super::scan::{self, Form, Hit, Mode, Scan};
use super::scope::Scope;
use super::stream::StreamMasker;
use super::tables::{allocate, Assignment, Need, Tables};

/// Assigns and rereads placeholders; the store implements it.
pub(crate) trait Allocate: Send + Sync {
    /// Saves assignments for `needs` and returns the tables after the save.
    fn allocate(&self, needs: &[Need]) -> Result<Tables, String>;
    /// The tables as saved now (assignments of other processes).
    fn reload(&self) -> Result<Tables, String>;
}

/// Assignments only in memory: for sets built without a store.
pub(crate) struct MemoryAllocator {
    doc: Mutex<StoreDoc>,
}

impl MemoryAllocator {
    pub(crate) fn new(doc: StoreDoc) -> Self {
        Self {
            doc: Mutex::new(doc),
        }
    }
}

impl Allocate for MemoryAllocator {
    fn allocate(&self, needs: &[Need]) -> Result<Tables, String> {
        let mut doc = self.doc.lock().unwrap_or_else(PoisonError::into_inner);
        allocate(&mut doc, needs);
        Ok(Tables::from_doc(&doc))
    }

    fn reload(&self) -> Result<Tables, String> {
        let doc = self.doc.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(Tables::from_doc(&doc))
    }
}

/// One replaced range: where it was in the original, where it is now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Edit {
    pub orig: Range<usize>,
    pub masked: Range<usize>,
}

/// A masked text with the map from original to masked byte offsets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MaskedText {
    pub text: String,
    edits: Vec<Edit>,
    complete: bool,
}

impl MaskedText {
    pub fn as_str(&self) -> &str {
        &self.text
    }

    pub fn into_string(self) -> String {
        self.text
    }

    /// Whether anything was replaced or escaped.
    pub fn is_changed(&self) -> bool {
        !self.edits.is_empty()
    }

    /// `false` when a placeholder could not be saved (store not writable):
    /// those spans show `⟦Label-0⟧`, which nothing resolves. Nothing of the
    /// value is shown either way.
    pub fn is_complete(&self) -> bool {
        self.complete
    }

    /// Maps a byte range of the original onto the masked text. A range that
    /// touches a masked value covers its whole placeholder.
    pub fn map_range(&self, range: Range<usize>) -> Range<usize> {
        let start = self.map_offset(range.start, false);
        let end = self.map_offset(range.end.max(range.start), true);
        start..end.max(start)
    }

    fn map_offset(&self, pos: usize, is_end: bool) -> usize {
        let before = self.edits.partition_point(|edit| edit.orig.end <= pos);
        if let Some(edit) = self.edits.get(before) {
            if edit.orig.start < pos {
                return if is_end {
                    edit.masked.end
                } else {
                    edit.masked.start
                };
            }
        }
        let mapped = match before.checked_sub(1).map(|index| &self.edits[index]) {
            Some(edit) => edit.masked.end + (pos - edit.orig.end),
            None => pos,
        };
        mapped.min(self.text.len())
    }
}

/// The masking set; `MaskStore::active` hands it out.
pub struct MaskSet {
    pub(super) matcher: Matcher,
    /// The entries of the enabled lists (`label_search`, plan 2026-11-29 D7).
    pub(super) entry_docs: Vec<(ListId, EntryDoc)>,
    pub(super) encodings: Arc<Encodings>,
    /// Random placeholders issued in this session (D10), memory only.
    pub(super) book: Arc<RandomBook>,
    tables: RwLock<Tables>,
    allocator: Option<Arc<dyn Allocate>>,
    lockdown: bool,
    scopes: Vec<Scope>,
    /// Path rules of the enabled lists in mode `Allow` (they lock).
    allow_scopes: Vec<Scope>,
    /// An enabled list acts on local paths: mode `Deny`, a regex rule or a
    /// local path rule.
    local_lock: bool,
    config_generation: u64,
}

impl std::fmt::Debug for MaskSet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MaskSet")
            .field("empty", &self.is_empty())
            .field("lockdown", &self.lockdown)
            .field("config_generation", &self.config_generation)
            .finish_non_exhaustive()
    }
}

impl MaskSet {
    /// A set without lists: every text stays as it is.
    pub fn empty() -> Self {
        Self {
            matcher: Matcher::empty(),
            entry_docs: Vec::new(),
            encodings: Arc::new(Encodings::default()),
            book: Arc::default(),
            tables: RwLock::new(Tables::default()),
            allocator: None,
            lockdown: false,
            scopes: Vec::new(),
            allow_scopes: Vec::new(),
            local_lock: false,
            config_generation: 0,
        }
    }

    /// The set of the enabled lists of `doc` reading `encodings` (the OS
    /// adapter's `MaskSet::build` passes those of the system).
    pub(crate) fn build_with(
        doc: &StoreDoc,
        allocator: Option<Arc<dyn Allocate>>,
        encodings: Arc<Encodings>,
    ) -> Result<Self, MaskError> {
        let enabled = doc.lists.iter().filter(|list| list.enabled);
        let matcher = Matcher::compile(
            enabled
                .clone()
                .flat_map(|list| list.entries.iter().map(move |entry| (list.id, entry))),
        )?
        .with_random_default(doc.random_placeholders);
        Ok(Self {
            matcher,
            entry_docs: enabled
                .clone()
                .flat_map(|list| {
                    list.entries
                        .iter()
                        .map(move |entry| (list.id, entry.clone()))
                })
                .collect(),
            encodings,
            book: Arc::default(),
            tables: RwLock::new(Tables::from_doc(doc)),
            allocator,
            lockdown: doc.lockdown(),
            scopes: enabled
                .clone()
                .flat_map(|list| list.scopes.iter().cloned())
                .collect(),
            allow_scopes: enabled
                .clone()
                .filter(|list| list.scope_mode == ScopeMode::Allow)
                .flat_map(|list| list.scopes.iter().cloned())
                .collect(),
            local_lock: enabled.clone().any(|list| {
                list.scope_mode == ScopeMode::Deny
                    || !list.scope_patterns.is_empty()
                    || list.scopes.iter().any(|scope| scope.local_path().is_some())
            }),
            config_generation: doc.config_generation,
        })
    }

    /// The set with the random placeholders of `book` (one per store
    /// handle, that is per session, so every set of the session resolves
    /// the placeholders it showed).
    pub(crate) fn with_book(mut self, book: Arc<RandomBook>) -> Self {
        self.book = book;
        self
    }

    /// No enabled entry and no assigned placeholder: masking and unmasking
    /// leave every text unchanged.
    pub fn is_empty(&self) -> bool {
        self.matcher.is_empty() && self.read_tables().is_empty()
    }

    /// An enabled list is in mode `Deny` or has a rule: the agent lockdown.
    pub fn lockdown(&self) -> bool {
        self.lockdown
    }

    /// The local path rules of the enabled lists (both modes).
    pub fn local_scopes(&self) -> Vec<PathBuf> {
        self.scopes.iter().filter_map(Scope::local_path).collect()
    }

    /// The local path rules of the enabled lists in mode `Allow`: the paths
    /// that are locked whatever the other rules say (managed host settings
    /// can express them as plain deny rules).
    pub fn local_allow_scopes(&self) -> Vec<PathBuf> {
        self.allow_scopes
            .iter()
            .filter_map(Scope::local_path)
            .collect()
    }

    /// An enabled list acts on local paths (mode `Deny`, a regex rule or a
    /// local path rule); a list with remote rules only does not.
    pub fn locks_local_paths(&self) -> bool {
        self.local_lock
    }

    /// Every protected path of the enabled lists (local and remote).
    pub fn protected_scopes(&self) -> &[Scope] {
        &self.scopes
    }

    /// Generation of the lists this set was built from.
    pub fn config_generation(&self) -> u64 {
        self.config_generation
    }

    /// Masks a text for the agent (UTF-8 and its JSON escapes).
    pub fn mask(&self, text: &str) -> MaskedText {
        if self.is_empty() {
            return MaskedText {
                text: text.to_string(),
                edits: Vec::new(),
                complete: true,
            };
        }
        let found = scan::scan(
            &self.matcher,
            &self.encodings,
            text.as_bytes(),
            Mode::text(),
        );
        let hits = char_aligned(text, found.hits);
        let (bytes, edits, complete) = self.render_text(text.as_bytes(), &hits);
        let text = String::from_utf8(bytes)
            .unwrap_or_else(|error| String::from_utf8_lossy(error.as_bytes()).into_owned());
        MaskedText {
            text,
            edits,
            complete,
        }
    }

    /// Masks a path or a name (the whole string: values may contain `/`).
    pub fn mask_path(&self, path: &str) -> String {
        self.mask(path).into_string()
    }

    /// Masks bytes (file content, content sent as Base64): every entry in
    /// UTF-8, UTF-16LE/BE (BOM or NUL pattern), Windows-1252, the code pages
    /// of the system and JSON escapes of each. Placeholders stand in UTF-16
    /// inside UTF-16 text, in UTF-8 elsewhere; [`MaskSet::unmask_bytes`]
    /// restores the found bytes exactly.
    pub fn mask_bytes(&self, bytes: &[u8]) -> Vec<u8> {
        if self.is_empty() {
            return bytes.to_vec();
        }
        let found = self.scan_bytes(bytes, Mode::bytes(bytes));
        self.render_bytes(bytes, &found.hits, &found.layout)
    }

    /// Restores the real values of every placeholder in an input. `⟦⟦` is a
    /// real `⟦`; an unknown placeholder or a lone `⟦` refuses the input.
    pub fn unmask(&self, text: &str) -> Result<String, UnmaskError> {
        let bytes = self.unmask_text(text.as_bytes())?;
        String::from_utf8(bytes).map_err(|_| UnmaskError::NotText(String::new()))
    }

    /// [`MaskSet::unmask`] for bytes (content written as Base64), with the
    /// UTF-16 placeholders of [`MaskSet::mask_bytes`]: a value is written
    /// back in the encoding of its placeholder.
    pub fn unmask_bytes(&self, bytes: &[u8]) -> Result<Vec<u8>, UnmaskError> {
        self.unmask_any(bytes)
    }

    /// A stream masker over this set (command output).
    pub fn stream(self: &Arc<Self>) -> StreamMasker {
        StreamMasker::new(Arc::clone(self))
    }

    /// Numbers of the code pages this set reads besides UTF-8 and UTF-16.
    pub fn codepage_ids(&self) -> Vec<u32> {
        self.encodings.ids()
    }

    pub(crate) fn hold(&self) -> usize {
        self.matcher.hold()
    }

    pub(crate) fn encodings(&self) -> &Encodings {
        &self.encodings
    }

    pub(crate) fn scan_bytes(&self, bytes: &[u8], mode: Mode) -> Scan {
        scan::scan(&self.matcher, &self.encodings, bytes, mode)
    }

    /// What the placeholder of `hit` stands for: the list value, a found
    /// variant (in a UTF-16 hit its decoded text) or a regex match.
    pub(super) fn need(&self, bytes: &[u8], hit: &Hit, form: &Form) -> Need {
        let entry = self.matcher.entry(hit.owner);
        let found = match form {
            Form::Plain => bytes[hit.start..hit.end].to_vec(),
            Form::Utf16 { text, .. } => text.as_bytes().to_vec(),
        };
        let (canonical, variant) = match entry.kind {
            EntryKind::Regex => (found, None),
            EntryKind::Literal | EntryKind::Fuzzy if found == entry.value => (found, None),
            EntryKind::Literal | EntryKind::Fuzzy => (entry.value.clone(), Some(found)),
        };
        Need {
            list: entry.list,
            entry: entry.entry,
            label: entry.label.clone(),
            canonical,
            variant,
        }
    }

    pub(super) fn assign(&self, needs: &[Need]) -> Vec<Option<Assignment>> {
        let mut result: Vec<Option<Assignment>> = {
            let tables = self.read_tables();
            needs.iter().map(|need| tables.resolve(need)).collect()
        };
        let mut missing: Vec<Need> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for (need, assigned) in needs.iter().zip(&result) {
            if assigned.is_none() && seen.insert(need) {
                missing.push(need.clone());
            }
        }
        if missing.is_empty() {
            return result;
        }
        let Some(allocator) = &self.allocator else {
            return result;
        };
        if let Ok(fresh) = allocator.allocate(&missing) {
            for (need, assigned) in needs.iter().zip(result.iter_mut()) {
                if assigned.is_none() {
                    *assigned = fresh.resolve(need);
                }
            }
            *self.tables.write().unwrap_or_else(PoisonError::into_inner) = fresh;
        }
        result
    }

    pub(super) fn value_of(
        &self,
        parsed: &placeholder::Parsed,
        shown: &str,
        reloaded: &mut bool,
    ) -> Result<Vec<u8>, UnmaskError> {
        if let Some(token) = &parsed.random {
            return self
                .book
                .value_of(token)
                .ok_or_else(|| UnmaskError::Random(shown.to_string()));
        }
        let lookup = |tables: &Tables| {
            tables
                .value_of(&parsed.label, parsed.number, parsed.variant)
                .map(<[u8]>::to_vec)
        };
        if let Some(value) = lookup(&*self.read_tables()) {
            return Ok(value);
        }
        if !*reloaded {
            *reloaded = true;
            if let Some(allocator) = &self.allocator {
                let fresh = allocator.reload().map_err(UnmaskError::Store)?;
                let value = lookup(&fresh);
                *self.tables.write().unwrap_or_else(PoisonError::into_inner) = fresh;
                if let Some(value) = value {
                    return Ok(value);
                }
            }
        }
        Err(UnmaskError::Unknown(shown.to_string()))
    }

    /// Values the set's tables hold (tests: random placeholders add none).
    #[cfg(test)]
    pub(crate) fn assigned_len(&self) -> usize {
        self.read_tables().len()
    }

    fn read_tables(&self) -> std::sync::RwLockReadGuard<'_, Tables> {
        self.tables.read().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Hits widened to character boundaries of `text`, merged again.
pub(super) fn char_aligned(text: &str, hits: Vec<Hit>) -> Vec<Hit> {
    let mut out: Vec<Hit> = Vec::with_capacity(hits.len());
    for mut hit in hits {
        while hit.start > 0 && !text.is_char_boundary(hit.start) {
            hit.start -= 1;
        }
        while hit.end < text.len() && !text.is_char_boundary(hit.end) {
            hit.end += 1;
        }
        match out.last_mut() {
            Some(last) if hit.start < last.end => last.end = last.end.max(hit.end),
            _ => out.push(hit),
        }
    }
    out
}
