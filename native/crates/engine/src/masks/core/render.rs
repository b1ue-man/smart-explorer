//! Writing masked output and reading placeholders back (plan S2, E R1).
//!
//! Text: every hit becomes its UTF-8 placeholder, every other `⟦` is
//! doubled. Bytes: a hit of UTF-16 text gets its placeholder in UTF-16 of the
//! same byte order (the agent reads it where the text was); every other hit
//! gets the UTF-8 placeholder, which no single-byte code page can show as
//! the value. `unmask_bytes` reads UTF-8 and UTF-16 placeholders and writes
//! each value in the encoding of its placeholder, so
//! `unmask_bytes(mask_bytes(x)) == x`.
//!
//! A hit of an entry with random placeholders (plan 2026-11-29 D10) gets a
//! fresh `⟦#…⟧` from the session's book, which keeps the found text in
//! memory for a while (`random.rs`); it never reaches the store's tables.
//!
//! A `⟦` of UTF-16 text (`E6 27` little endian, `27 E6` big endian, on a
//! code unit of a UTF-16 region) is doubled like `⟦` in UTF-8. The same two
//! bytes elsewhere (`æ'` in Windows-1252, binary data) stay as they are
//! unless reading them back would take them for a placeholder or for the
//! escape `⟦⟦`; then they are doubled too. A big-endian
//! `27 E6` whose `E6` starts a valid UTF-8 character (`'找`) is never read
//! as `⟦`, so valid UTF-8 is never changed by this rule.
use super::layout::{Endian, Layout};
use super::mask_set::{Edit, MaskSet};
use super::model::UnmaskError;
use super::placeholder::{self, Probe, OPEN};
use super::scan::{Form, Hit};

/// A `⟦` found while reading placeholders back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Open {
    Utf8,
    Utf16(Endian),
}

impl MaskSet {
    /// Text output: placeholders in UTF-8, the map of the replaced ranges and
    /// whether every placeholder could be assigned.
    pub(super) fn render_text(&self, bytes: &[u8], hits: &[Hit]) -> (Vec<u8>, Vec<Edit>, bool) {
        let forms: Vec<Form> = hits.iter().map(|_| Form::Plain).collect();
        self.render_with(bytes, hits, &forms)
    }

    /// Byte output with UTF-16 placeholders in UTF-16 text; `layout` holds
    /// the UTF-16 regions of `bytes` (it may reach beyond them).
    pub(crate) fn render_bytes(&self, bytes: &[u8], hits: &[Hit], layout: &Layout) -> Vec<u8> {
        let forms: Vec<Form> = hits.iter().map(|hit| self.form_of(hit)).collect();
        let (out, edits, _) = self.render_with(bytes, hits, &forms);
        double_utf16_opens(out, &edits, layout)
    }

    /// The form a hit is written in: a big-endian placeholder whose first
    /// label character would make its `⟦` read as UTF-8 falls back to the
    /// plain form.
    fn form_of(&self, hit: &Hit) -> Form {
        if self.matcher.is_random(hit.owner) {
            // `⟦#` in UTF-16BE is `27 E6 00 23`: never read as UTF-8.
            return hit.form.clone();
        }
        match &hit.form {
            Form::Utf16 {
                endian: Endian::Be, ..
            } => {
                let label = &self.matcher.entry(hit.owner).label;
                let mut probe = Vec::new();
                placeholder::write_utf16(label, 1, None, b"", Endian::Be, &mut probe);
                if be_open_at(&probe, 0) {
                    hit.form.clone()
                } else {
                    Form::Plain
                }
            }
            form => form.clone(),
        }
    }

    fn render_with(
        &self,
        bytes: &[u8],
        hits: &[Hit],
        forms: &[Form],
    ) -> (Vec<u8>, Vec<Edit>, bool) {
        let random: Vec<bool> = hits
            .iter()
            .map(|hit| self.matcher.is_random(hit.owner))
            .collect();
        let needs: Vec<_> = hits
            .iter()
            .zip(forms)
            .zip(&random)
            .filter(|(_, random)| !**random)
            .map(|((hit, form), _)| self.need(bytes, hit, form))
            .collect();
        let mut assignments = self.assign(&needs).into_iter();
        let mut out = Vec::with_capacity(bytes.len() + hits.len() * 16);
        let mut edits = Vec::new();
        let mut complete = true;
        let mut pos = 0;
        for ((hit, form), random) in hits.iter().zip(forms).zip(random) {
            escape_into(&bytes[pos..hit.start], pos, &mut out, &mut edits);
            let start = out.len();
            if random {
                let found = match form {
                    Form::Plain => bytes[hit.start..hit.end].to_vec(),
                    Form::Utf16 { text, .. } => text.as_bytes().to_vec(),
                };
                let endings = placeholder::line_endings(&found);
                let token = self.book.issue(found);
                match form {
                    Form::Plain => placeholder::write_random(&token, &endings, &mut out),
                    Form::Utf16 { endian, .. } => {
                        placeholder::write_random_utf16(&token, &endings, *endian, &mut out)
                    }
                }
                edits.push(Edit {
                    orig: hit.start..hit.end,
                    masked: start..out.len(),
                });
                pos = hit.end;
                continue;
            }
            let (number, variant) = assignments.next().flatten().unwrap_or_else(|| {
                complete = false;
                (0, None)
            });
            let label = &self.matcher.entry(hit.owner).label;
            match form {
                Form::Plain => {
                    let endings = placeholder::line_endings(&bytes[hit.start..hit.end]);
                    placeholder::write(label, number, variant, &endings, &mut out);
                }
                Form::Utf16 { endian, text } => {
                    let endings = placeholder::line_endings(text.as_bytes());
                    placeholder::write_utf16(label, number, variant, &endings, *endian, &mut out);
                }
            }
            edits.push(Edit {
                orig: hit.start..hit.end,
                masked: start..out.len(),
            });
            pos = hit.end;
        }
        escape_into(&bytes[pos..], pos, &mut out, &mut edits);
        (out, edits, complete)
    }

    /// Placeholders of a text input (UTF-8 only).
    pub(super) fn unmask_text(&self, bytes: &[u8]) -> Result<Vec<u8>, UnmaskError> {
        self.unmask_with(bytes, true)
    }

    /// Placeholders of a byte input (UTF-8 and UTF-16).
    pub(super) fn unmask_any(&self, bytes: &[u8]) -> Result<Vec<u8>, UnmaskError> {
        self.unmask_with(bytes, false)
    }

    fn unmask_with(&self, bytes: &[u8], text_only: bool) -> Result<Vec<u8>, UnmaskError> {
        if self.is_empty() {
            return Ok(bytes.to_vec());
        }
        let mut out = Vec::with_capacity(bytes.len());
        let mut pos = 0;
        let mut reloaded = false;
        loop {
            let found = if text_only {
                memchr::memmem::find(&bytes[pos..], OPEN).map(|at| (pos + at, Open::Utf8))
            } else {
                next_open(bytes, pos)
            };
            let Some((at, kind)) = found else {
                break;
            };
            out.extend_from_slice(&bytes[pos..at]);
            match kind {
                Open::Utf8 => {
                    if bytes[at + OPEN.len()..].starts_with(OPEN) {
                        out.extend_from_slice(OPEN);
                        pos = at + 2 * OPEN.len();
                        continue;
                    }
                    let Some(parsed) = placeholder::parse_at(bytes, at) else {
                        if placeholder::shaped_at(bytes, at) {
                            return Err(UnmaskError::Malformed { offset: at });
                        }
                        // Not meant as a placeholder: the `⟦` is text.
                        out.extend_from_slice(OPEN);
                        pos = at + OPEN.len();
                        continue;
                    };
                    let shown = String::from_utf8_lossy(&bytes[at..at + parsed.len]).into_owned();
                    let value = self.value_of(&parsed, &shown, &mut reloaded)?;
                    if text_only && std::str::from_utf8(&value).is_err() {
                        return Err(UnmaskError::NotText(shown));
                    }
                    out.extend_from_slice(&value);
                    pos = at + parsed.len;
                }
                Open::Utf16(endian) => {
                    let open = placeholder::open_utf16(endian);
                    if bytes[at + 2..].starts_with(&open) {
                        out.extend_from_slice(&open);
                        pos = at + 4;
                        continue;
                    }
                    let Some(parsed) = placeholder::parse_utf16_at(bytes, at, endian) else {
                        // Not a placeholder: an ordinary pair of bytes.
                        out.push(bytes[at]);
                        pos = at + 1;
                        continue;
                    };
                    let shown = placeholder::shown(&parsed);
                    let value = self.value_of(&parsed, &shown, &mut reloaded)?;
                    let text =
                        std::str::from_utf8(&value).map_err(|_| UnmaskError::NotText(shown))?;
                    endian.encode(text, &mut out);
                    pos = at + parsed.len;
                }
            }
        }
        out.extend_from_slice(&bytes[pos..]);
        Ok(out)
    }
}

/// Doubles every `⟦` of an unmasked segment that starts at `offset`.
fn escape_into(segment: &[u8], offset: usize, out: &mut Vec<u8>, edits: &mut Vec<Edit>) {
    let mut last = 0;
    for found in memchr::memmem::find_iter(segment, OPEN) {
        out.extend_from_slice(&segment[last..found]);
        let start = out.len();
        out.extend_from_slice(OPEN);
        out.extend_from_slice(OPEN);
        edits.push(Edit {
            orig: offset + found..offset + found + OPEN.len(),
            masked: start..out.len(),
        });
        last = found + OPEN.len();
    }
    out.extend_from_slice(&segment[last..]);
}

/// The next `⟦` at or after `from` as `unmask_bytes` reads it: UTF-8
/// `E2 9F A6`, UTF-16LE `E6 27`, UTF-16BE `27 E6` (not when `E6` starts a
/// valid UTF-8 character).
fn next_open(bytes: &[u8], from: usize) -> Option<(usize, Open)> {
    let mut search = from;
    loop {
        let at = search + memchr::memchr2(0xE2, 0xE6, bytes.get(search..)?)?;
        if bytes[at] == 0xE2 {
            if bytes[at..].starts_with(OPEN) {
                return Some((at, Open::Utf8));
            }
        } else {
            if at > from && be_open_at(bytes, at - 1) {
                return Some((at - 1, Open::Utf16(Endian::Be)));
            }
            if bytes.get(at + 1) == Some(&0x27) {
                return Some((at, Open::Utf16(Endian::Le)));
            }
        }
        search = at + 1;
    }
}

/// `27 E6` at `pos` whose `E6` does not start a three-byte UTF-8 character.
fn be_open_at(bytes: &[u8], pos: usize) -> bool {
    let continuation = |at: usize| bytes.get(at).is_some_and(|b| (0x80..=0xBF).contains(b));
    bytes.get(pos..pos + 2) == Some(&[0x27, 0xE6][..])
        && !(continuation(pos + 2) && continuation(pos + 3))
}

/// Doubles each UTF-16 `⟦` of the original (outside `own`, the ranges this
/// rendering wrote): on a code unit of a UTF-16 region of `layout`, or
/// where reading back would take it for a placeholder or for `⟦⟦`, or where
/// the end of the bytes leaves that undecided.
fn double_utf16_opens(out: Vec<u8>, own: &[Edit], layout: &Layout) -> Vec<u8> {
    if memchr::memchr(0xE6, &out).is_none() {
        return out;
    }
    let mut result = Vec::with_capacity(out.len() + 8);
    let mut pos = 0;
    let mut index = 0;
    // Output offset minus original offset after the edits before `index`.
    let mut shift: isize = 0;
    while let Some((at, kind)) = next_open(&out, pos) {
        while let Some(edit) = own.get(index).filter(|edit| edit.masked.end <= at) {
            shift += edit.masked.len() as isize - edit.orig.len() as isize;
            index += 1;
        }
        if let Some(edit) = own.get(index).filter(|edit| edit.masked.start <= at) {
            result.extend_from_slice(&out[pos..edit.masked.end]);
            pos = edit.masked.end;
            continue;
        }
        match kind {
            Open::Utf8 => {
                result.extend_from_slice(&out[pos..at + OPEN.len()]);
                pos = at + OPEN.len();
            }
            Open::Utf16(endian) => {
                let open = placeholder::open_utf16(endian);
                let orig = (at as isize - shift).max(0) as usize;
                let in_text = layout.region_at(orig).is_some_and(|region| {
                    region.endian == endian && (orig - region.start) % 2 == 0
                });
                let doubled = out.get(at + 2..at + 4) == Some(&open[..]);
                let acts = in_text
                    || doubled
                    || out.len() < at + 4
                    || !matches!(
                        placeholder::probe_utf16_at(&out, at, endian),
                        Probe::Mismatch
                    );
                if acts {
                    result.extend_from_slice(&out[pos..at]);
                    result.extend_from_slice(&open);
                    result.extend_from_slice(&open);
                    pos = at + 2;
                } else {
                    result.extend_from_slice(&out[pos..at + 1]);
                    pos = at + 1;
                }
            }
        }
    }
    result.extend_from_slice(&out[pos..]);
    result
}
