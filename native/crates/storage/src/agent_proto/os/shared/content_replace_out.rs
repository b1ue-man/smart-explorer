//! The output of a replacement while it is built: the new bytes in the
//! haystack's domain (UTF-8, or Windows-1252 bytes of an ANSI file) and
//! Boost's output state, which the case switches `\l \u \L \U \E` and the
//! suppressed branch of a conditional set.
//!
//! In an ANSI file the output is what Notepad++ writes into an ANSI document
//! (v8.9.9.1, read 2026-11-28): the replacement text itself must lie in the
//! code page (`FindReplaceDlg::isSearchUnicodeCharOnAnsi`, checked by
//! `ReplaceProgram`); a character code of a regex replacement (`\xDD`,
//! `\x{…}`, `\0ooo`, `\cX`) is one byte, its low eight bits, because
//! Notepad++ formats with Boost over `char` (`BoostRegexSearch::_ansi`,
//! `EncodingDependent<char, AnsiDocumentIterator>`, and Boost's
//! `basic_regex_formatter::format_escape` writes
//! `static_cast<char_type>(val)`); an Extended replacement is converted into
//! the code page with Windows' best fit, `?` where it has none
//! (`ScintillaEditView::replaceTarget` → `WideCharToMultiByte(CP_ACP, 0)`).
//! Case switches stay within the code page: a character whose other case
//! the code page lacks stays as it is (Boost's `char` traits map one byte to
//! one byte).
use super::content_replace_text::{ansi_byte, ansi_char, best_fit_byte, Domain};

/// Boost's output states (`output_copy`, `output_none`, …).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum State {
    Copy,
    None,
    NextLower,
    NextUpper,
    Lower,
    Upper,
}

/// The new text of a file while it is built, in the haystack's domain.
pub(super) struct Out {
    pub(super) bytes: Vec<u8>,
    domain: Domain,
    pub(super) state: State,
    pub(super) restore: State,
    /// The file is ANSI (also when its decoded text is the haystack).
    ansi: bool,
    /// A character Windows-1252 lacks was written into an ANSI haystack.
    pub(super) unmappable: bool,
}

impl Out {
    /// The output for a haystack of `domain`; `ansi` for an ANSI file.
    pub(super) fn new(domain: Domain, ansi: bool) -> Self {
        Self {
            bytes: Vec::new(),
            domain,
            ansi: ansi || domain == Domain::Ansi,
            state: State::Copy,
            restore: State::Copy,
            unmappable: false,
        }
    }

    /// Text between matches, unchanged.
    pub(super) fn raw(&mut self, bytes: &[u8]) {
        self.bytes.extend_from_slice(bytes);
    }

    /// Every replacement starts with plain copying, as every Boost format call.
    pub(super) fn begin_match(&mut self) {
        self.state = State::Copy;
        self.restore = State::Copy;
    }

    /// A literal replacement: Normal (`best_fit` false) or Extended after
    /// its escapes (`best_fit` true: an ANSI file gets Windows' best-fit
    /// bytes, as Notepad++ converts the text).
    pub(super) fn literal(&mut self, text: &str, best_fit: bool) {
        if !self.ansi {
            self.bytes.extend_from_slice(text.as_bytes());
            return;
        }
        for character in text.chars() {
            if best_fit {
                self.push(ansi_char(best_fit_byte(character)));
            } else {
                self.push(character);
            }
        }
    }

    /// A character code of a regex replacement (`\xDD`, `\x{…}`, `\0ooo`,
    /// `\cX`): in an ANSI file the byte of its low eight bits (Boost over
    /// `char`), else the character (U+FFFD for a code no character has).
    pub(super) fn code(&mut self, code: i64) {
        let character = if self.ansi {
            ansi_char((code & 0xFF) as u8)
        } else {
            u32::try_from(code)
                .ok()
                .and_then(char::from_u32)
                .unwrap_or(char::REPLACEMENT_CHARACTER)
        };
        self.put(character);
    }

    pub(super) fn put(&mut self, character: char) {
        let character = match self.state {
            State::None => return,
            State::Copy => character,
            State::NextLower => {
                self.state = self.restore;
                self.within(character, lower(character))
            }
            State::NextUpper => {
                self.state = self.restore;
                self.within(character, upper(character))
            }
            State::Lower => self.within(character, lower(character)),
            State::Upper => self.within(character, upper(character)),
        };
        self.push(character);
    }

    /// `mapped`, or `original` where an ANSI file cannot hold `mapped`.
    fn within(&self, original: char, mapped: char) -> char {
        if self.ansi && ansi_byte(mapped).is_none() {
            original
        } else {
            mapped
        }
    }

    fn push(&mut self, character: char) {
        match self.domain {
            Domain::Utf8 => {
                let mut buffer = [0u8; 4];
                self.bytes
                    .extend_from_slice(character.encode_utf8(&mut buffer).as_bytes());
            }
            Domain::Ansi => match ansi_byte(character) {
                Some(byte) => self.bytes.push(byte),
                None => self.unmappable = true,
            },
        }
    }

    /// Text of the haystack (a group, the prefix, the suffix).
    pub(super) fn put_span(&mut self, haystack: &[u8], span: Option<(usize, usize)>) {
        let Some((start, end)) = span else {
            return;
        };
        let bytes = &haystack[start.min(haystack.len())..end.min(haystack.len())];
        match self.domain {
            Domain::Utf8 => {
                for chunk in bytes.utf8_chunks() {
                    chunk.valid().chars().for_each(|c| self.put(c));
                    if self.state != State::None {
                        // Invalid bytes stay as they are.
                        self.bytes.extend_from_slice(chunk.invalid());
                    }
                }
            }
            Domain::Ansi => bytes.iter().for_each(|byte| self.put(ansi_char(*byte))),
        }
    }
}

/// One-to-one case mapping (Boost's `toupper`/`tolower` per character): a
/// character whose mapping has several characters stays.
fn upper(character: char) -> char {
    single(character.to_uppercase()).unwrap_or(character)
}

fn lower(character: char) -> char {
    single(character.to_lowercase()).unwrap_or(character)
}

fn single(mut mapped: impl Iterator<Item = char>) -> Option<char> {
    let first = mapped.next()?;
    mapped.next().is_none().then_some(first)
}
