//! Decoded views of a buffer (plan E, R1): UTF-16 regions, a code page or
//! JSON string escapes decoded into UTF-8, so every entry kind (literal,
//! regex, fuzzy) matches there as in UTF-8 text. Each view byte remembers
//! the source offset of the unit (character, code unit, escape) it came
//! from; a match in the view maps onto the source bytes of whole units.
//!
//! Views cover windows of at most [`CHUNK`] source bytes plus an overlap of
//! the matcher's reach on both sides, so memory stays bounded for large
//! files; a match up to the overlap long is found whole in one window.
use super::encodings::Codepage;
use super::layout::Layout;

/// Source bytes one view covers at most, besides its overlap.
pub(crate) const CHUNK: usize = 1 << 20;
/// Bytes a window edge moves outwards to the start or end of a word.
const SNAP: usize = 64;

/// A decoded view; `map[i]` is the source offset (minus `base`) of the unit
/// view byte `i` belongs to, `map[len]` the end of the last unit.
pub(crate) struct View {
    pub(crate) bytes: Vec<u8>,
    map: Vec<u32>,
    base: usize,
}

impl View {
    /// Source offset where the unit of view byte `pos` starts.
    pub(crate) fn source_start(&self, pos: usize) -> usize {
        self.base + self.map[pos.min(self.bytes.len())] as usize
    }

    /// Source offset where the unit ending at or containing view byte
    /// `pos - 1` ends.
    pub(crate) fn source_end(&self, pos: usize) -> usize {
        let pos = pos.min(self.bytes.len());
        if pos == 0 {
            return self.base + self.map[0] as usize;
        }
        let unit = self.map[pos - 1];
        let mut next = pos;
        while next < self.bytes.len() && self.map[next] == unit {
            next += 1;
        }
        self.base + self.map[next] as usize
    }
}

struct Builder {
    bytes: Vec<u8>,
    map: Vec<u32>,
    base: usize,
}

impl Builder {
    fn new(base: usize, capacity: usize) -> Self {
        Self {
            bytes: Vec::with_capacity(capacity),
            map: Vec::with_capacity(capacity + 1),
            base,
        }
    }

    fn char(&mut self, c: char, source: usize) {
        let mut buffer = [0u8; 4];
        for byte in c.encode_utf8(&mut buffer).bytes() {
            self.byte(byte, source);
        }
    }

    fn byte(&mut self, byte: u8, source: usize) {
        self.bytes.push(byte);
        // Windows stay far below 4 GiB (CHUNK plus two overlaps).
        self.map.push((source - self.base) as u32);
    }

    fn finish(mut self, end: usize) -> View {
        self.map.push((end - self.base) as u32);
        View {
            bytes: self.bytes,
            map: self.map,
            base: self.base,
        }
    }
}

/// Windows over `len` bytes: each range widened by `grow` on both sides,
/// touching windows merged, windows longer than [`CHUNK`] split into
/// pieces that overlap by `overlap`. `ranges` must be sorted by start.
pub(crate) fn windows(
    ranges: impl IntoIterator<Item = (usize, usize)>,
    len: usize,
    grow: usize,
    overlap: usize,
) -> Vec<(usize, usize)> {
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for (start, end) in ranges {
        let start = start.saturating_sub(grow);
        let end = end.saturating_add(grow).min(len);
        match merged.last_mut() {
            Some(last) if start <= last.1 => last.1 = last.1.max(end),
            _ => merged.push((start, end)),
        }
    }
    let mut out = Vec::with_capacity(merged.len());
    for (start, end) in merged {
        let mut piece = start;
        loop {
            let stop = piece.saturating_add(CHUNK + overlap).min(end);
            out.push((piece.saturating_sub(overlap).max(start), stop));
            if stop >= end {
                break;
            }
            piece += CHUNK;
        }
    }
    out
}

/// A window moved outwards to word edges (at most [`SNAP`] bytes), so a
/// view never starts or ends inside a word of ASCII or UTF-8 text.
pub(crate) fn snap(bytes: &[u8], (mut start, mut end): (usize, usize)) -> (usize, usize) {
    let wordish = |byte: u8| byte.is_ascii_alphanumeric() || byte >= 0x80 || byte == b'_';
    let floor = start.saturating_sub(SNAP);
    while start > floor && wordish(bytes[start - 1]) {
        start -= 1;
    }
    let ceiling = end.saturating_add(SNAP).min(bytes.len());
    while end < ceiling && wordish(bytes[end]) {
        end += 1;
    }
    (start, end)
}

/// Whether a JSON string escape starts at `pos`.
pub(crate) fn escape_at(bytes: &[u8], pos: usize) -> bool {
    bytes[pos] == b'\\'
        && matches!(
            bytes.get(pos + 1),
            Some(b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't' | b'u')
        )
}

/// Offsets of the JSON string escapes of `bytes`, ascending.
pub(crate) fn escape_points(bytes: &[u8]) -> impl Iterator<Item = usize> + '_ {
    memchr::memchr_iter(b'\\', bytes).filter(move |pos| escape_at(bytes, *pos))
}

/// `source[start..end]` with its JSON string escapes decoded: `\"`, `\\`,
/// `\/`, `\b`, `\f`, `\n`, `\r`, `\t`, `\uXXXX` (hex digits in any case)
/// and surrogate pairs `😀`. A lone surrogate escape and any
/// other byte stay as they are.
pub(crate) fn json_view(source: &[u8], start: usize, end: usize) -> View {
    let mut view = Builder::new(start, end - start);
    let mut pos = start;
    while pos < end {
        if source[pos] == b'\\' && pos + 1 < end {
            let (decoded, width) = match source[pos + 1] {
                b'"' => (Some('"'), 2),
                b'\\' => (Some('\\'), 2),
                b'/' => (Some('/'), 2),
                b'b' => (Some('\u{8}'), 2),
                b'f' => (Some('\u{c}'), 2),
                b'n' => (Some('\n'), 2),
                b'r' => (Some('\r'), 2),
                b't' => (Some('\t'), 2),
                b'u' => unicode_escape(source, pos, end),
                _ => (None, 1),
            };
            if let Some(c) = decoded {
                view.char(c, pos);
                pos += width;
                continue;
            }
        }
        view.byte(source[pos], pos);
        pos += 1;
    }
    view.finish(end)
}

/// The character of `\uXXXX` (or a surrogate pair of two) at `pos`.
fn unicode_escape(source: &[u8], pos: usize, end: usize) -> (Option<char>, usize) {
    let Some(unit) = hex4(source, pos + 2, end) else {
        return (None, 1);
    };
    if (0xD800..0xDC00).contains(&unit) {
        let low = (pos + 12 <= end && source[pos + 6] == b'\\' && source[pos + 7] == b'u')
            .then(|| hex4(source, pos + 8, end))
            .flatten()
            .filter(|low| (0xDC00..0xE000).contains(low));
        return match low {
            Some(low) => {
                let code = 0x10000 + ((unit - 0xD800) << 10) + (low - 0xDC00);
                (char::from_u32(code), 12)
            }
            None => (None, 1),
        };
    }
    if (0xDC00..0xE000).contains(&unit) {
        return (None, 1);
    }
    (char::from_u32(unit), 6)
}

fn hex4(source: &[u8], pos: usize, end: usize) -> Option<u32> {
    if pos + 4 > end {
        return None;
    }
    let mut value = 0u32;
    for byte in &source[pos..pos + 4] {
        value = value * 16 + (*byte as char).to_digit(16)?;
    }
    Some(value)
}

/// The UTF-16 regions of `layout` inside `bytes[start..end]` decoded, the
/// bytes between them each run as one NUL; `None` without a region there.
pub(crate) fn utf16_view(bytes: &[u8], layout: &Layout, start: usize, end: usize) -> Option<View> {
    let start = layout.align_down(start);
    let first = layout.regions.partition_point(|region| region.end <= start);
    if layout
        .regions
        .get(first)
        .is_none_or(|region| region.start >= end)
    {
        return None;
    }
    let mut view = Builder::new(start, (end - start) / 2 + 16);
    let mut pos = start;
    while pos < end {
        match layout.region_at(pos) {
            Some(region) => {
                let stop = region.end.min(end);
                while pos < stop {
                    match region.endian.char_at(bytes, pos) {
                        Some((c, width)) if pos + width <= stop => {
                            view.char(c, pos);
                            pos += width;
                        }
                        _ => {
                            view.byte(0, pos);
                            pos = stop;
                        }
                    }
                }
            }
            None => {
                let next = layout.regions.partition_point(|region| region.end <= pos);
                let stop = layout
                    .regions
                    .get(next)
                    .map_or(end, |region| region.start)
                    .clamp(pos + 1, end);
                view.byte(0, pos);
                pos = stop;
            }
        }
    }
    Some(view.finish(end))
}

/// `bytes[start..end]` decoded in `codepage` (a lead byte at `end` stands
/// alone).
pub(crate) fn codepage_view(bytes: &[u8], codepage: &Codepage, start: usize, end: usize) -> View {
    let window = &bytes[..end];
    let mut view = Builder::new(start, (end - start) * 2);
    let mut pos = start;
    while pos < end {
        let (c, width) = codepage.decode_at(window, pos);
        view.char(c, pos);
        pos += width;
    }
    view.finish(end)
}

/// Offsets of the bytes that are not part of valid UTF-8, ascending.
pub(crate) struct InvalidUtf8<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> InvalidUtf8<'a> {
    pub(crate) fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }
}

impl Iterator for InvalidUtf8<'_> {
    type Item = (usize, usize);

    fn next(&mut self) -> Option<(usize, usize)> {
        while self.pos < self.bytes.len() {
            match std::str::from_utf8(&self.bytes[self.pos..]) {
                Ok(_) => {
                    self.pos = self.bytes.len();
                    return None;
                }
                Err(error) => {
                    let at = self.pos + error.valid_up_to();
                    let width = error.error_len().unwrap_or(self.bytes.len() - at).max(1);
                    self.pos = at + width;
                    return Some((at, at + width));
                }
            }
        }
        None
    }
}
