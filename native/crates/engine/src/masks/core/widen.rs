//! Whole words around a hit (plan docs/plaene/2026-11-29-namen-sperre-mcp
//! D8, K2): a hit whose edge falls inside a longer word or identifier
//! (letters, digits, combining marks, `_`) is widened to the whole run, so
//! no fragment of the run stays beside the placeholder
//! (`Broken⟦…⟧eEventArgs.cs` showed the value through its neighbours). The
//! widened text is a variant of the value (`⟦Label-N.V⟧`) and is restored
//! exactly as found.
//!
//! The widening never takes the letter of a backslash escape (`\n`, `\t`,
//! `\u00fc`) in the reading it runs on: in JSON or source text that letter
//! belongs to the escape, and a placeholder after a lone `\` would break the
//! escape. A decoded view (`views.rs`) has no escapes, so there a run is
//! widened over the decoded characters.
use super::fold::is_ident_char;
use super::matcher::{char_at, char_before};

/// The span `start..end` of `bytes` widened to the whole words at its edges.
pub(crate) fn widen(bytes: &[u8], start: usize, end: usize) -> (usize, usize) {
    if start >= end {
        return (start, end);
    }
    let mut from = start;
    if char_at(bytes, start).is_some_and(is_ident_char) {
        while let Some(c) = char_before(bytes, from) {
            let begin = from - c.len_utf8();
            if !is_ident_char(c) || in_escape(bytes, begin, from) {
                break;
            }
            from = begin;
        }
    }
    let mut to = end;
    if char_before(bytes, end).is_some_and(is_ident_char) {
        while let Some(c) = char_at(bytes, to) {
            if !is_ident_char(c) {
                break;
            }
            to += c.len_utf8();
        }
    }
    (from, to)
}

/// Whether the one-byte character at `begin..end` belongs to a backslash
/// escape: it follows an odd run of `\`, or it is one of the four hex
/// digits of `\uXXXX`.
fn in_escape(bytes: &[u8], begin: usize, end: usize) -> bool {
    if end - begin != 1 {
        return false;
    }
    if begin >= 1 && bytes[begin - 1] == b'\\' && odd_run(bytes, begin - 1) {
        return true;
    }
    if !bytes[begin].is_ascii_hexdigit() {
        return false;
    }
    (2..=5).any(|back| {
        begin >= back && {
            let slash = begin - back;
            bytes[slash] == b'\\'
                && bytes[slash + 1] == b'u'
                && bytes[slash + 2..=begin].iter().all(u8::is_ascii_hexdigit)
                && odd_run(bytes, slash)
        }
    })
}

/// Whether the `\` at `slash` ends a run of an odd number of `\`.
fn odd_run(bytes: &[u8], slash: usize) -> bool {
    bytes[..=slash]
        .iter()
        .rev()
        .take_while(|byte| **byte == b'\\')
        .count()
        % 2
        == 1
}

#[cfg(test)]
mod tests {
    use super::widen;

    fn widened(text: &str, value: &str) -> String {
        let start = text.find(value).unwrap();
        let (from, to) = widen(text.as_bytes(), start, start + value.len());
        text[from..to].to_string()
    }

    #[test]
    fn masks_placeholder_task_hits_inside_words_cover_the_whole_word() {
        let cases = [
            ("BrokenMustermannEventArgs.cs", "BrokenMustermannEventArgs"),
            ("I_Mustermann_ing2.cs", "I_Mustermann_ing2"),
            ("x Mustermann y", "Mustermann"),
            ("/srv/Mustermann/brief", "Mustermann"),
            ("Müllers Mustermannß", "Mustermannß"),
            // The letter of an escape stays with its backslash.
            (r#""Zeile\nMustermannX""#, "MustermannX"),
            (r#""\u00fcMustermann""#, "Mustermann"),
            // An escaped backslash is no escape of the letter after it.
            (r#""C:\\Users\\BMustermann""#, "BMustermann"),
        ];
        for (text, expected) in cases {
            assert_eq!(widened(text, "Mustermann"), expected, "{text}");
        }
        // A hit that starts or ends with a separator keeps that edge.
        let text = "aa-Muster-bb";
        let start = text.find("-Muster-").unwrap();
        assert_eq!(widen(text.as_bytes(), start, start + 8), (start, start + 8));
    }
}
