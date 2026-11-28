//! Byte encodings the masking reads besides UTF-8 (plan E, R1): Windows-1252
//! everywhere, and the code pages the OS adapter reports for the running
//! system (Windows: ANSI and OEM code page; other systems: none). A code
//! page is a typed table, so this module stays platform-free; the tables of
//! the system come from `os/codepages_*.rs`.
use super::fold::is_word_char;

/// Code page number of Windows-1252.
pub(crate) const WINDOWS_1252: u32 = 1252;

/// How a code page maps bytes to characters.
#[derive(Clone, Debug)]
pub(crate) enum CodepageTable {
    /// One byte per character; `None` = the byte is undefined.
    Single(Box<[Option<char>; 256]>),
    /// A lead byte and a trail byte form one character (Shift-JIS, GBK,
    /// Big5, UHC); other bytes stand alone.
    Double {
        single: Box<[Option<char>; 256]>,
        lead: Box<[bool; 256]>,
        /// `pairs[lead * 256 + trail]`.
        pairs: Vec<Option<char>>,
    },
}

/// One code page with its number (`1252`, `850`, `932`, …).
#[derive(Clone, Debug)]
pub(crate) struct Codepage {
    pub(crate) id: u32,
    pub(crate) table: CodepageTable,
}

impl Codepage {
    /// A single-byte code page from its 256 characters.
    pub(crate) fn single(id: u32, table: [Option<char>; 256]) -> Self {
        Self {
            id,
            table: CodepageTable::Single(Box::new(table)),
        }
    }

    /// A double-byte code page; `pairs` holds 65 536 entries.
    pub(crate) fn double(
        id: u32,
        single: [Option<char>; 256],
        lead: [bool; 256],
        pairs: Vec<Option<char>>,
    ) -> Option<Self> {
        (pairs.len() == 256 * 256).then(|| Self {
            id,
            table: CodepageTable::Double {
                single: Box::new(single),
                lead: Box::new(lead),
                pairs,
            },
        })
    }

    /// Windows-1252 as WHATWG and Windows decode it (the five undefined
    /// bytes 0x81, 0x8D, 0x8F, 0x90, 0x9D stand for U+0081 … U+009D).
    pub(crate) fn windows_1252() -> Self {
        let mut table = [None; 256];
        for (byte, slot) in table.iter_mut().enumerate() {
            *slot = char::from_u32(byte as u32);
        }
        for (offset, code) in C1_1252.iter().enumerate() {
            table[0x80 + offset] = char::from_u32(*code);
        }
        Self::single(WINDOWS_1252, table)
    }

    /// The character at `pos` and the number of bytes it takes. An
    /// undefined byte is U+FFFD (one byte), so decoding never stops.
    pub(crate) fn decode_at(&self, bytes: &[u8], pos: usize) -> (char, usize) {
        let byte = bytes[pos];
        match &self.table {
            CodepageTable::Single(table) => (table[byte as usize].unwrap_or('\u{FFFD}'), 1),
            CodepageTable::Double {
                single,
                lead,
                pairs,
            } => {
                if lead[byte as usize] {
                    if let Some(trail) = bytes.get(pos + 1) {
                        if let Some(c) = pairs[byte as usize * 256 + *trail as usize] {
                            return (c, 2);
                        }
                    }
                }
                (single[byte as usize].unwrap_or('\u{FFFD}'), 1)
            }
        }
    }

    /// Whether `byte` (not part of valid UTF-8) may belong to a word in this
    /// code page: a letter or digit, or a lead byte.
    pub(crate) fn is_word_byte(&self, byte: u8) -> bool {
        match &self.table {
            CodepageTable::Single(table) => table[byte as usize].is_some_and(is_word_char),
            CodepageTable::Double { single, lead, .. } => {
                lead[byte as usize] || single[byte as usize].is_some_and(is_word_char)
            }
        }
    }
}

/// U+0080 … U+009F of Windows-1252 (bytes 0x80 … 0x9F).
const C1_1252: [u32; 32] = [
    0x20AC, 0x0081, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039,
    0x0152, 0x008D, 0x017D, 0x008F, 0x0090, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014,
    0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0x009D, 0x017E, 0x0178,
];

/// The code pages a masking set reads: Windows-1252 first, then those of
/// the system that differ from it and from each other.
#[derive(Clone, Debug)]
pub(crate) struct Encodings {
    codepages: Vec<Codepage>,
}

impl Default for Encodings {
    fn default() -> Self {
        Self::with_system(Vec::new())
    }
}

impl Encodings {
    /// Windows-1252 plus the code pages `system` reports (UTF-8 = 65001 is
    /// read anyway and skipped).
    pub(crate) fn with_system(system: Vec<Codepage>) -> Self {
        let mut codepages = vec![Codepage::windows_1252()];
        for codepage in system {
            if codepage.id != 65001 && codepages.iter().all(|known| known.id != codepage.id) {
                codepages.push(codepage);
            }
        }
        Self { codepages }
    }

    pub(crate) fn codepages(&self) -> &[Codepage] {
        &self.codepages
    }

    /// Numbers of the code pages in reading order.
    pub(crate) fn ids(&self) -> Vec<u32> {
        self.codepages.iter().map(|codepage| codepage.id).collect()
    }

    /// Whether a byte outside valid UTF-8 may belong to a word in any of
    /// the code pages (the stream masker does not cut there).
    pub(crate) fn is_word_byte(&self, byte: u8) -> bool {
        byte >= 0x80
            && self
                .codepages
                .iter()
                .any(|codepage| codepage.is_word_byte(byte))
    }
}
