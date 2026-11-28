//! Placeholders `⟦Label-N⟧` and `⟦Label-N.V⟧` (plan S2): U+27E6/U+27E7 close
//! the placeholder, so `⟦Name-1⟧` is never a prefix of `⟦Name-10⟧`
//! (reference §3.4). A masked match over k line endings carries the same
//! line endings before `⟧`, so line numbers stay the same. A `⟦` of the
//! original text is written as `⟦⟦`. In UTF-16 text (plan E, R1) the
//! placeholder is written and read in UTF-16 with the same grammar.
use super::layout::Endian;

/// Opening character of a placeholder.
pub const PLACEHOLDER_OPEN: char = '⟦';
/// Closing character of a placeholder.
pub const PLACEHOLDER_CLOSE: char = '⟧';

pub(crate) const OPEN: &[u8] = "⟦".as_bytes();
pub(crate) const CLOSE: &[u8] = "⟧".as_bytes();

/// A placeholder read from an input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Parsed {
    pub label: String,
    pub number: u64,
    pub variant: Option<u64>,
    /// Bytes from `⟦` to `⟧` inclusive.
    pub len: usize,
}

/// Writes `⟦label-number[.variant]<line endings>⟧`.
pub(crate) fn write(
    label: &str,
    number: u64,
    variant: Option<u64>,
    line_endings: &[u8],
    out: &mut Vec<u8>,
) {
    out.extend_from_slice(OPEN);
    out.extend_from_slice(label.as_bytes());
    out.push(b'-');
    out.extend_from_slice(number.to_string().as_bytes());
    if let Some(variant) = variant {
        out.push(b'.');
        out.extend_from_slice(variant.to_string().as_bytes());
    }
    out.extend_from_slice(line_endings);
    out.extend_from_slice(CLOSE);
}

/// The line endings of `bytes` in order (`\r\n`, `\n`, `\r`).
pub(crate) fn line_endings(bytes: &[u8]) -> Vec<u8> {
    bytes
        .iter()
        .copied()
        .filter(|b| *b == b'\r' || *b == b'\n')
        .collect()
}

/// Writes the placeholder of [`write`] in UTF-16 (`endian`).
pub(crate) fn write_utf16(
    label: &str,
    number: u64,
    variant: Option<u64>,
    line_endings: &[u8],
    endian: Endian,
    out: &mut Vec<u8>,
) {
    let mut utf8 = Vec::new();
    write(label, number, variant, line_endings, &mut utf8);
    endian.encode(&String::from_utf8_lossy(&utf8), out);
}

/// `⟦` in UTF-16.
pub(crate) fn open_utf16(endian: Endian) -> [u8; 2] {
    match endian {
        Endian::Le => OPEN_UNIT.to_le_bytes(),
        Endian::Be => OPEN_UNIT.to_be_bytes(),
    }
}

const OPEN_UNIT: u16 = 0x27E6;

/// What reading a placeholder found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Probe {
    Found(Parsed),
    /// The bytes are no placeholder.
    Mismatch,
    /// The bytes end before the placeholder could be decided.
    End,
}

/// Reads a placeholder that starts at `pos` (at `⟦`).
pub(crate) fn parse_at(bytes: &[u8], pos: usize) -> Option<Parsed> {
    match probe_at(bytes, pos) {
        Probe::Found(parsed) => Some(parsed),
        Probe::Mismatch | Probe::End => None,
    }
}

/// [`parse_at`] that tells a mismatch from bytes that end too early.
pub(crate) fn probe_at(bytes: &[u8], pos: usize) -> Probe {
    if !bytes.get(pos..).is_some_and(|rest| rest.starts_with(OPEN)) {
        return Probe::Mismatch;
    }
    read(bytes.len(), pos, pos + OPEN.len(), |at| {
        super::matcher::char_at(bytes, at).map(|c| (c, c.len_utf8()))
    })
}

/// A UTF-16 placeholder at `pos` (`⟦` in `endian`).
pub(crate) fn parse_utf16_at(bytes: &[u8], pos: usize, endian: Endian) -> Option<Parsed> {
    match probe_utf16_at(bytes, pos, endian) {
        Probe::Found(parsed) => Some(parsed),
        Probe::Mismatch | Probe::End => None,
    }
}

/// [`parse_utf16_at`] that tells a mismatch from bytes that end too early.
pub(crate) fn probe_utf16_at(bytes: &[u8], pos: usize, endian: Endian) -> Probe {
    match endian.unit(bytes, pos) {
        Some(OPEN_UNIT) => {}
        Some(_) => return Probe::Mismatch,
        None => return Probe::End,
    }
    read(bytes.len(), pos, pos + 2, |at| endian.char_at(bytes, at))
}

/// The grammar after `⟦`: label (letters, digits, `_`), `-`, number,
/// optional `.` and variant, line endings, `⟧`. `char_at` decodes the
/// character at a byte offset with its width.
fn read(
    len: usize,
    start: usize,
    mut pos: usize,
    char_at: impl Fn(usize) -> Option<(char, usize)>,
) -> Probe {
    let next = |pos: usize| match char_at(pos) {
        Some(found) => Ok(found),
        None if pos >= len || pos + 4 > len => Err(Probe::End),
        None => Err(Probe::Mismatch),
    };
    let mut label = String::new();
    loop {
        let (c, width) = match next(pos) {
            Ok(found) => found,
            Err(stop) => return stop,
        };
        if !(c.is_alphanumeric() || c == '_') {
            break;
        }
        label.push(c);
        if label.chars().count() > super::model::MAX_LABEL_CHARS {
            return Probe::Mismatch;
        }
        pos += width;
    }
    if label.is_empty() {
        return Probe::Mismatch;
    }
    match next(pos) {
        Ok(('-', width)) => pos += width,
        Ok(_) => return Probe::Mismatch,
        Err(stop) => return stop,
    }
    let number = match digits(&next, &mut pos) {
        Ok(Some(number)) => number,
        Ok(None) => return Probe::Mismatch,
        Err(stop) => return stop,
    };
    let mut variant = None;
    match next(pos) {
        Ok(('.', width)) => {
            pos += width;
            match digits(&next, &mut pos) {
                Ok(Some(found)) => variant = Some(found),
                Ok(None) => return Probe::Mismatch,
                Err(stop) => return stop,
            }
        }
        Ok(_) => {}
        Err(stop) => return stop,
    }
    // The line endings may be many (a long multi-line match).
    loop {
        match next(pos) {
            Ok(('\r' | '\n', width)) => pos += width,
            Ok((c, width)) if c == PLACEHOLDER_CLOSE => {
                return Probe::Found(Parsed {
                    label,
                    number,
                    variant,
                    len: pos + width - start,
                });
            }
            Ok(_) => return Probe::Mismatch,
            Err(stop) => return stop,
        }
    }
}

/// Up to 19 ASCII digits as a number; `Ok(None)` without one.
fn digits(
    next: &impl Fn(usize) -> Result<(char, usize), Probe>,
    pos: &mut usize,
) -> Result<Option<u64>, Probe> {
    let mut text = String::new();
    loop {
        match next(*pos) {
            Ok((c, width)) if c.is_ascii_digit() && text.len() < 19 => {
                text.push(c);
                *pos += width;
            }
            Ok(_) => return Ok(text.parse().ok()),
            Err(stop) => return Err(stop),
        }
    }
}

/// Whether `text` is exactly one placeholder (surfaces that want to tell a
/// masked name from a real one).
pub fn is_placeholder_text(text: &str) -> bool {
    parse_at(text.as_bytes(), 0).is_some_and(|parsed| parsed.len == text.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_task_placeholders_parse_with_variants_and_line_endings() {
        let mut out = Vec::new();
        write("Adresse", 12, Some(3), b"\r\n\n", &mut out);
        let text = String::from_utf8(out).unwrap();
        assert_eq!(text, "⟦Adresse-12.3\r\n\n⟧");
        let parsed = parse_at(text.as_bytes(), 0).unwrap();
        assert_eq!(
            parsed,
            Parsed {
                label: "Adresse".into(),
                number: 12,
                variant: Some(3),
                len: text.len()
            }
        );
        assert!(is_placeholder_text("⟦Maske-1⟧"));
        for bad in [
            "⟦Maske-⟧",
            "⟦-1⟧",
            "⟦Maske1⟧",
            "⟦Maske-1",
            "⟦Ma ske-1⟧",
            "⟦Maske-1.⟧",
        ] {
            assert!(parse_at(bad.as_bytes(), 0).is_none(), "{bad}");
        }
        assert_eq!(line_endings(b"a\r\nb\nc"), b"\r\n\n");
    }
}
