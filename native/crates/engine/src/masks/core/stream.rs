//! Masking of a byte stream (command output). The masker never emits a
//! part of a possible match before the match is complete: it holds back the
//! tail that a match could still reach (the matcher's hold window) and cuts
//! only before a word, never inside a match. At the end of the stream
//! (`flush`) and after [`STREAM_IDLE_RELEASE`] without new output
//! (`release_idle`) it releases the rest, so a prompt without a line ending
//! still reaches the agent.
//!
//! Every encoding of `MaskSet::mask_bytes` applies (plan E, R1): a byte
//! order mark at the start of the stream makes the whole stream UTF-16, and
//! UTF-16 regions without one are found in each scanned piece. Cuts fall on
//! code unit boundaries of UTF-16 regions and never after a byte that a code
//! page reads as part of a word, so a piece never splits a character or a
//! word of any reading; mixed sections (UTF-8, UTF-16, OEM output) in one
//! stream are masked each in its encoding.
//!
//! Limit: a regex entry's match longer than the regex window (64 KiB) that
//! is still growing at the cut is emitted in two parts.
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::encodings::Encodings;
use super::fold::is_ident_char;
use super::layout::{bom_at_start, decode_exact, Endian, Layout};
use super::mask_set::MaskSet;
use super::matcher::{char_at, char_before};
use super::scan::{Form, Hit, Mode, Scan};

/// Silence after which held output is released.
pub const STREAM_IDLE_RELEASE: Duration = Duration::from_millis(400);
/// Held bytes beyond the hold window after which the masker cuts even
/// inside an unbroken run of word characters.
const MAX_EXTRA_PENDING: usize = 4 * 1024 * 1024;
/// Smallest batch beyond the hold window that triggers a scan.
const MIN_BATCH: usize = 4096;

/// Masks a stream with one [`MaskSet`].
pub struct StreamMasker {
    set: Arc<MaskSet>,
    pending: Vec<u8>,
    /// Already matched suffix of a hit split at the hard pending limit.
    carried: Option<Hit>,
    last_push: Option<Instant>,
    /// Whether the stream start was checked for a byte order mark.
    started: bool,
    /// UTF-16 throughout (BOM at the start of the stream).
    whole: Option<Endian>,
    /// Byte order of the last UTF-16 region seen (ties of the detection).
    prefer: Endian,
}

impl StreamMasker {
    pub(crate) fn new(set: Arc<MaskSet>) -> Self {
        Self {
            set,
            pending: Vec::new(),
            carried: None,
            last_push: None,
            started: false,
            whole: None,
            prefer: Endian::Le,
        }
    }

    fn mode(&mut self) -> Mode {
        if !self.started && self.pending.len() >= 2 {
            self.started = true;
            self.whole = bom_at_start(&self.pending);
        }
        Mode {
            bytes: true,
            whole: self.whole,
            prefer: self.prefer,
        }
    }

    fn remember(&mut self, layout: &Layout) {
        if let Some(region) = layout.regions.last() {
            self.prefer = region.endian;
        }
    }

    fn scan_pending(&mut self, mode: Mode) -> Scan {
        let mut scan = self.set.scan_bytes(&self.pending, mode);
        self.remember(&scan.layout);
        if let Some(mut hit) = self.carried.take() {
            // The matching literal may be gone. Keep its known suffix
            // and any continuation of the identifier in the next chunk.
            let cuts = Cuts {
                bytes: &self.pending,
                layout: &scan.layout,
                encodings: self.set.encodings(),
            };
            hit.end = cuts.continuation(hit.end);
            let mut covered = 0;
            for next in &scan.hits {
                if next.start >= hit.end {
                    break;
                }
                hit.end = hit.end.max(next.end);
                covered += 1;
            }
            refresh_form(&mut hit, &self.pending);
            scan.hits.splice(..covered, [hit]);
        }
        scan
    }

    /// Takes more output; returns what can be shown now.
    pub fn push(&mut self, bytes: &[u8]) -> Vec<u8> {
        self.last_push = Some(Instant::now());
        if self.set.is_empty() {
            return bytes.to_vec();
        }
        self.pending.extend_from_slice(bytes);
        let hold = self.set.hold();
        // Scan only once a batch beyond the hold window arrived, so many
        // small pieces do not rescan the window each time.
        if self.pending.len() < hold + (hold / 4).max(MIN_BATCH) {
            return Vec::new();
        }
        let mode = self.mode();
        let carrying = self.carried.is_some();
        let scan = self.scan_pending(mode);
        let cuts = Cuts {
            bytes: &self.pending,
            layout: &scan.layout,
            encodings: self.set.encodings(),
        };
        let mut cut = cuts.word(self.pending.len() - hold);
        loop {
            let inside = scan
                .hits
                .iter()
                .find(|hit| hit.start < cut && cut < hit.end)
                .map(|hit| hit.start);
            match inside {
                Some(start) => cut = cuts.word(start),
                None => break,
            }
        }
        if cut == 0 {
            if self.pending.len() <= hold + MAX_EXTRA_PENDING {
                // No output: keep a prior continuation alive across rescans.
                if let Some(hit) = scan.hits.first().filter(|_| carrying) {
                    self.carried = Some(hit.clone());
                }
                return Vec::new();
            }
            cut = cuts.char(self.pending.len() - hold);
        }
        let mut before = Vec::new();
        for mut hit in scan.hits {
            if hit.start >= cut {
                break;
            }
            if hit.end > cut {
                let mut tail = Hit {
                    start: 0,
                    end: hit.end - cut,
                    owner: hit.owner,
                    form: hit.form.clone(),
                };
                refresh_form(&mut tail, &self.pending[cut..]);
                self.carried = Some(tail);
                hit.end = cut;
                refresh_form(&mut hit, &self.pending);
            }
            before.push(hit);
        }
        let out = self
            .set
            .render_bytes(&self.pending[..cut], &before, &scan.layout);
        self.pending.drain(..cut);
        out
    }

    /// End of the stream: masks and returns everything held.
    pub fn flush(&mut self) -> Vec<u8> {
        if self.pending.is_empty() {
            return Vec::new();
        }
        let mode = self.mode();
        self.started = true;
        let scan = self.scan_pending(mode);
        let pending = std::mem::take(&mut self.pending);
        self.set.render_bytes(&pending, &scan.hits, &scan.layout)
    }

    /// Releases the held rest once the stream was silent for
    /// [`STREAM_IDLE_RELEASE`]; otherwise returns nothing.
    pub fn release_idle(&mut self) -> Vec<u8> {
        self.release_idle_at(Instant::now())
    }

    /// [`StreamMasker::release_idle`] with an explicit clock.
    pub fn release_idle_at(&mut self, now: Instant) -> Vec<u8> {
        match self.last_push {
            Some(last) if now.saturating_duration_since(last) >= STREAM_IDLE_RELEASE => {
                self.flush()
            }
            _ => Vec::new(),
        }
    }

    /// When the held rest is released if no output follows.
    pub fn idle_deadline(&self) -> Option<Instant> {
        if self.pending.is_empty() {
            return None;
        }
        self.last_push.map(|last| last + STREAM_IDLE_RELEASE)
    }

    /// Bytes held back right now.
    pub fn pending_len(&self) -> usize {
        self.pending.len()
    }
}

/// A UTF-16 hit owns its decoded value; it must match the new byte range.
fn refresh_form(hit: &mut Hit, bytes: &[u8]) {
    if let Form::Utf16 { endian, .. } = &hit.form {
        let endian = *endian;
        hit.form = decode_exact(&bytes[hit.start..hit.end], endian)
            .map(|text| Form::Utf16 { endian, text })
            .unwrap_or(Form::Plain);
    }
}

/// Where a piece of the pending bytes may end.
struct Cuts<'a> {
    bytes: &'a [u8],
    layout: &'a Layout,
    encodings: &'a Encodings,
}

impl Cuts<'_> {
    fn continuation(&self, mut pos: usize) -> usize {
        while let Some(&byte) = self.bytes.get(pos) {
            let step = if let Some(region) = self.layout.region_at(pos) {
                region.endian.char_at(self.bytes, pos)
                    .and_then(|(c, n)| is_ident_char(c).then_some(n))
            } else if let Some(c) = char_at(self.bytes, pos) {
                is_ident_char(c).then_some(c.len_utf8())
            } else {
                self.encodings.is_word_byte(byte).then_some(1)
            };
            let Some(n) = step else { break };
            pos += n;
        }
        pos
    }

    /// The last position at or before `pos` that starts a new word: in a
    /// UTF-16 region a code unit boundary after a character that does not
    /// join (`joins`),
    /// elsewhere a character boundary whose preceding character (or byte
    /// of a code page) is not part of a word.
    fn word(&self, pos: usize) -> usize {
        let bytes = self.bytes;
        let mut pos = pos.min(bytes.len());
        while pos > 0 {
            if let Some(region) = self.layout.region_before(pos) {
                if (pos - region.start) % 2 != 0 {
                    pos -= 1;
                    continue;
                }
                let before = region.endian.unit(bytes, pos - 2).unwrap_or(0);
                let word = (0xD800..0xE000).contains(&before)
                    || char::from_u32(before as u32).is_some_and(joins);
                if !word {
                    return pos;
                }
                pos -= 2;
                continue;
            }
            let boundary = pos == bytes.len() || !is_continuation(bytes[pos]);
            let word = match char_before(bytes, pos) {
                Some(c) => joins(c),
                None => self.encodings.is_word_byte(bytes[pos - 1]),
            };
            if boundary && !word {
                return pos;
            }
            pos -= 1;
        }
        0
    }

    /// The last character boundary at or before `pos` (a code unit boundary
    /// in a UTF-16 region).
    fn char(&self, pos: usize) -> usize {
        let bytes = self.bytes;
        let pos = pos.min(bytes.len());
        if self.layout.region_at(pos).is_some() {
            return self.layout.align_down(pos);
        }
        // A valid UTF-8 scalar has at most three continuation bytes.
        // An invalid run must not force this hard cut back to zero.
        let earliest = pos.saturating_sub(3);
        let mut at = pos;
        while at > earliest && at < bytes.len() && is_continuation(bytes[at]) {
            at -= 1;
        }
        at
    }
}

/// A character the stream never cuts after: one of a word or identifier
/// (a hit inside it masks the whole run, plan 2026-11-29 D8) or a `\`,
/// which may start an escape whose letter must stay with it.
fn joins(c: char) -> bool {
    is_ident_char(c) || c == '\\'
}

fn is_continuation(byte: u8) -> bool {
    (0x80..=0xBF).contains(&byte)
}
