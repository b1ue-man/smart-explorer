//! Where bytes are UTF-16 (plan E, R1): a byte order mark at the start makes
//! the whole buffer UTF-16; otherwise runs of code units whose high byte is
//! zero (`M\0ü\0`, Latin text in UTF-16LE) mark UTF-16 regions, as
//! PowerShell, .NET and Windows tools write them without a BOM.
//!
//! A region starts at two consecutive units with a zero high byte and a
//! non-zero low byte. It extends over further such units and over at most
//! [`MAX_HIGH_RUN`] units with a non-zero high byte between them (`€`, `Ł`,
//! typographic quotes inside Latin text). Units after the last zero-high
//! unit, and before the first, belong to the region only below U+0600
//! (Latin Extended, Greek, Cyrillic, Hebrew): two printable ASCII or UTF-8
//! bytes never form such a unit, so a region does not swallow the UTF-8
//! text that follows it. A zero unit (U+0000) and a lone surrogate end a
//! region. When the same zeros fit UTF-16LE at `i` and UTF-16BE at `i + 1`
//! (Latin text after other bytes: `pX\0Y\0Z\0q` is `X Y Z` in UTF-16LE and
//! `Y Z q` in UTF-16BE, the bytes cannot tell), the preferred byte order
//! wins and the other reading is kept as an alternate: the scanner reads it
//! too and keeps its hits that reach beyond the chosen region, so the one
//! character the chosen reading may lose at an end never leaks.

/// Units with a non-zero high byte allowed in a row inside a region.
pub(crate) const MAX_HIGH_RUN: usize = 16;
/// Edge units below this value may extend a region.
const EDGE_LIMIT: u16 = 0x0600;

/// Byte order of UTF-16.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Endian {
    Le,
    Be,
}

impl Endian {
    /// The code unit at `pos`, if two bytes are there.
    pub(crate) fn unit(self, bytes: &[u8], pos: usize) -> Option<u16> {
        let pair = bytes.get(pos..pos.checked_add(2)?)?;
        Some(match self {
            Self::Le => u16::from_le_bytes([pair[0], pair[1]]),
            Self::Be => u16::from_be_bytes([pair[0], pair[1]]),
        })
    }

    /// Appends `text` in this byte order.
    pub(crate) fn encode(self, text: &str, out: &mut Vec<u8>) {
        for unit in text.encode_utf16() {
            match self {
                Self::Le => out.extend_from_slice(&unit.to_le_bytes()),
                Self::Be => out.extend_from_slice(&unit.to_be_bytes()),
            }
        }
    }

    /// The character at `pos`: (character, bytes). A lone surrogate is
    /// U+FFFD over two bytes; `None` without a whole unit.
    pub(crate) fn char_at(self, bytes: &[u8], pos: usize) -> Option<(char, usize)> {
        let unit = self.unit(bytes, pos)?;
        if (0xD800..0xDC00).contains(&unit) {
            if let Some(low) = self.unit(bytes, pos + 2) {
                if (0xDC00..0xE000).contains(&low) {
                    let code = 0x10000 + (((unit as u32) - 0xD800) << 10) + (low as u32 - 0xDC00);
                    return Some((char::from_u32(code).unwrap_or('\u{FFFD}'), 4));
                }
            }
            return Some(('\u{FFFD}', 2));
        }
        Some((char::from_u32(unit as u32).unwrap_or('\u{FFFD}'), 2))
    }
}

/// Decodes `bytes` as UTF-16 in `endian`; `None` unless every unit is valid
/// (even length, no lone surrogate), so encoding the text gives `bytes`.
pub(crate) fn decode_exact(bytes: &[u8], endian: Endian) -> Option<String> {
    if bytes.len() % 2 != 0 {
        return None;
    }
    let units = (0..bytes.len())
        .step_by(2)
        .filter_map(|pos| endian.unit(bytes, pos));
    char::decode_utf16(units)
        .collect::<Result<String, _>>()
        .ok()
}

/// The byte order mark at the start of `bytes`.
pub(crate) fn bom_at_start(bytes: &[u8]) -> Option<Endian> {
    match bytes {
        [0xFF, 0xFE, ..] => Some(Endian::Le),
        [0xFE, 0xFF, ..] => Some(Endian::Be),
        _ => None,
    }
}

/// One UTF-16 region; `end - start` is even.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Region {
    pub start: usize,
    pub end: usize,
    pub endian: Endian,
}

/// The UTF-16 regions of a buffer, sorted and disjoint, and the other
/// readings of ambiguous ones.
#[derive(Clone, Debug, Default)]
pub(crate) struct Layout {
    pub regions: Vec<Region>,
    pub alternates: Vec<Region>,
}

impl Layout {
    /// The regions of `bytes`. `whole`: the buffer is UTF-16 from its first
    /// byte (a BOM at the start of the file or stream). `prefer`: the byte
    /// order on a tie.
    pub(crate) fn detect(bytes: &[u8], whole: Option<Endian>, prefer: Endian) -> Self {
        if let Some(endian) = whole {
            let end = bytes.len() - bytes.len() % 2;
            let regions: Vec<Region> = (end > 0)
                .then_some(Region {
                    start: 0,
                    end,
                    endian,
                })
                .into_iter()
                .collect();
            return Self {
                regions,
                alternates: Vec::new(),
            };
        }
        let mut regions: Vec<Region> = Vec::new();
        let mut alternates: Vec<Region> = Vec::new();
        let mut from = 0;
        for zero in memchr::memchr_iter(0, bytes) {
            if zero < from {
                continue;
            }
            let le_before = zero > from && seed(bytes, zero - 1, Endian::Le);
            let be_here = seed(bytes, zero, Endian::Be);
            let (le, be) = if le_before {
                (Some(zero - 1), be_here.then_some(zero))
            } else if be_here {
                (
                    seed(bytes, zero + 1, Endian::Le).then_some(zero + 1),
                    Some(zero),
                )
            } else {
                (None, None)
            };
            let region = match (le, be) {
                (Some(le), Some(be)) => {
                    let le = grow(bytes, le, Endian::Le, from);
                    let be = grow(bytes, be, Endian::Be, from);
                    let (chosen, other) = match prefer {
                        Endian::Le => (le, be),
                        Endian::Be => (be, le),
                    };
                    if alternates.last().is_none_or(|last| last.end <= other.start) {
                        alternates.push(other);
                    }
                    chosen
                }
                (Some(le), None) => grow(bytes, le, Endian::Le, from),
                (None, Some(be)) => grow(bytes, be, Endian::Be, from),
                (None, None) => continue,
            };
            from = region.end;
            regions.push(region);
        }
        Self {
            regions,
            alternates,
        }
    }

    /// The alternate readings as a layout of their own.
    pub(crate) fn alternate_layout(&self) -> Self {
        Self {
            regions: self.alternates.clone(),
            alternates: Vec::new(),
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.regions.is_empty()
    }

    /// The region with `start <= pos < end`.
    pub(crate) fn region_at(&self, pos: usize) -> Option<&Region> {
        let index = self.regions.partition_point(|region| region.end <= pos);
        self.regions
            .get(index)
            .filter(|region| region.start <= pos && pos < region.end)
    }

    /// The region whose characters end at `pos` (`start < pos <= end`).
    pub(crate) fn region_before(&self, pos: usize) -> Option<&Region> {
        let index = self.regions.partition_point(|region| region.end < pos);
        self.regions
            .get(index)
            .filter(|region| region.start < pos && pos <= region.end)
    }

    /// `pos` moved down to a unit boundary of its region.
    pub(crate) fn align_down(&self, pos: usize) -> usize {
        match self.region_at(pos) {
            Some(region) => pos - (pos - region.start) % 2,
            None => pos,
        }
    }

    /// `pos` moved up to a unit boundary of its region.
    pub(crate) fn align_up(&self, pos: usize) -> usize {
        match self.region_at(pos) {
            Some(region) => pos + (pos - region.start) % 2,
            None => pos,
        }
    }
}

/// Two units with a zero high byte and a non-zero low byte at `pos`.
fn seed(bytes: &[u8], pos: usize, endian: Endian) -> bool {
    let low_only = |at: usize| endian.unit(bytes, at).is_some_and(|u| u != 0 && u < 0x100);
    low_only(pos) && low_only(pos + 2)
}

/// The region around the seed at `start`, not reaching below `floor`.
fn grow(bytes: &[u8], start: usize, endian: Endian, floor: usize) -> Region {
    let mut pos = start;
    let mut good_end = start;
    let mut high_run = 0;
    while let Some(unit) = endian.unit(bytes, pos) {
        if unit == 0 || (0xDC00..0xE000).contains(&unit) {
            break;
        }
        let width = if (0xD800..0xDC00).contains(&unit) {
            match endian.unit(bytes, pos + 2) {
                Some(low) if (0xDC00..0xE000).contains(&low) => 4,
                _ => break,
            }
        } else {
            2
        };
        if unit < 0x100 {
            good_end = pos + width;
            high_run = 0;
        } else {
            high_run += 1;
            if high_run > MAX_HIGH_RUN {
                break;
            }
        }
        pos += width;
    }
    let mut end = good_end;
    let mut count = 0;
    while count < MAX_HIGH_RUN {
        match endian.unit(bytes, end) {
            Some(unit) if (0x100..EDGE_LIMIT).contains(&unit) => end += 2,
            _ => break,
        }
        count += 1;
    }
    let mut begin = start;
    count = 0;
    while count < MAX_HIGH_RUN && begin >= floor + 2 {
        match endian.unit(bytes, begin - 2) {
            Some(unit) if (0x100..EDGE_LIMIT).contains(&unit) => begin -= 2,
            _ => break,
        }
        count += 1;
    }
    Region {
        start: begin,
        end,
        endian,
    }
}
