//! The rest of "Replace in Files" (plan docs/plaene/2026-11-28-ersetzen-masken-shell,
//! part E, R3): the bytes a replacement writes into an ANSI file as Notepad++
//! writes them, and `$^N` as the group that closed last.
use super::super::content_query::{ContentQuery, TextMode};
use super::super::content_replace::{Pick, ReplaceProgram, ReplaceSkip};
use super::super::content_replace_format::groups::{closes, last_closed};

fn apply(
    mode: TextMode,
    pattern: &str,
    replacement: &str,
    content: &[u8],
) -> Result<Vec<u8>, ReplaceSkip> {
    let mut query = ContentQuery::text(pattern);
    query.mode = mode;
    query.match_case = true;
    let done =
        ReplaceProgram::new(&query, replacement)
            .unwrap()
            .apply(content, Pick::All, false)?;
    assert!(done.replacements > 0, "{pattern:?} found nothing");
    Ok(done.content)
}

/// An ANSI file (Windows-1252: no BOM, not UTF-8) gets the bytes Notepad++
/// v8.9.9.1 writes into an ANSI document: a character code of a regex
/// replacement is one byte (Boost over `char`, `static_cast<char>`), an
/// Extended replacement goes through Windows' best fit (`?` where 1252 has
/// nothing), a replacement whose own text lies outside 1252 is refused.
#[test]
fn replace_rest_task_ansi_bytes_follow_notepad_plus_plus() {
    let ansi = b"caf\xE9 x";
    let regex = |replacement: &str| apply(TextMode::Regex, "x", replacement, ansi);
    for byte in 0x80u8..=0x9F {
        let written = regex(&format!(r"\x{byte:02X}")).unwrap();
        assert_eq!(
            written,
            [&b"caf\xE9 "[..], &[byte][..]].concat(),
            "\\x{byte:02X}"
        );
        let braced = regex(&format!(r"\x{{{byte:X}}}")).unwrap();
        assert_eq!(braced.last(), Some(&byte), "\\x{{{byte:X}}}");
    }
    // Codes above a byte keep their low eight bits, as `static_cast<char>`.
    assert_eq!(regex(r"\x{263A}").unwrap(), b"caf\xE9 :");
    assert_eq!(regex(r"\0200").unwrap(), b"caf\xE9 \x80");
    assert_eq!(regex(r"\cA").unwrap(), b"caf\xE9 \x01");
    // Case switches stay within the code page: ä → Ä, ÿ → Ÿ (0x9F), µ has
    // no capital in 1252 and stays.
    assert_eq!(regex(r"\U\xE4\xFF\xB5").unwrap(), b"caf\xE9 \xC4\x9F\xB5");
    // The decoded file is searched for a pattern beyond ASCII: same bytes.
    assert_eq!(
        apply(TextMode::Regex, "é", r"\x9F", b"caf\xE9").unwrap(),
        b"caf\x9F"
    );
    // Extended: `\xNN` is the character U+00NN, written with best fit.
    let extended = |replacement: &str| apply(TextMode::Extended, "x", replacement, ansi);
    assert_eq!(extended(r"\x80").unwrap(), b"caf\xE9 ?");
    assert_eq!(
        extended(r"\x81\x8D\x8F\x90\x9D").unwrap(),
        b"caf\xE9 \x81\x8D\x8F\x90\x9D"
    );
    assert_eq!(
        extended(r"\xE9\d233\o351").unwrap(),
        b"caf\xE9 \xE9\xE9\xE9"
    );
    assert_eq!(extended(r"\u20AC\u0100\u263A").unwrap(), b"caf\xE9 \x80A?");
    // The replacement's own characters: refused outside 1252, also in a
    // branch that does not apply.
    assert_eq!(regex("Ω"), Err(ReplaceSkip::NotAnsi));
    assert_eq!(
        apply(TextMode::Regex, "(x)|y", "?2Ω:z", ansi),
        Err(ReplaceSkip::NotAnsi)
    );
    assert_eq!(
        apply(TextMode::Normal, "x", "€", ansi).unwrap(),
        b"caf\xE9 \x80"
    );
    // A UTF-8 file gets the character itself.
    assert_eq!(
        apply(TextMode::Regex, "x", r"\x80", "é x".as_bytes()).unwrap(),
        "é \u{80}".as_bytes()
    );
}

fn regex(pattern: &str, replacement: &str, content: &str) -> String {
    String::from_utf8(apply(TextMode::Regex, pattern, replacement, content.as_bytes()).unwrap())
        .unwrap()
}

/// `$^N` is the group that closed last: the one ending last; at the same
/// end the one whose `)` stands later (nested: the outer, siblings: the
/// later, also an empty one), through both regex engines.
#[test]
fn replace_rest_task_last_closed_group_follows_end_and_closing_parenthesis() {
    // Nested, same end: the outer group (its `)` comes later).
    assert_eq!(regex("(a(b*))", "[$^N]", "ac"), "[a]c");
    assert_eq!(regex("((a)b)", "[$^N]", "ab"), "[ab]");
    // Siblings: the later one, also when it is empty at the same end.
    assert_eq!(regex("(a)(b*)", "[$^N]", "ac"), "[]c");
    assert_eq!(regex("(a)(b)", "[$LAST_SUBMATCH_RESULT]", "ab"), "[b]");
    // A group that did not take part is passed over.
    assert_eq!(regex("(a)(x)?", "[$^N]", "a"), "[a]");
    // The backtracking engine (look-behind) gives the same groups.
    assert_eq!(regex("(?<=x)(a(b*))", "[$^N]", "xa"), "x[a]");
    // Two empty groups at one place: the later `)` wins; by spans alone the
    // first would.
    let groups = [Some((0, 0)), Some((0, 0)), Some((0, 0))];
    let order = closes("(a*)(b*)c").unwrap();
    assert_eq!(order, vec![3, 7]);
    assert_eq!(last_closed(&groups, &order), 2);
    assert_eq!(last_closed(&groups, &[]), 1);
    assert_eq!(last_closed(&[Some((0, 1)), None], &[2]), -1);
    // In a look-ahead the order stays approximated: the group in `(?=…)`
    // ends later and counts as closed later, although it closed first.
    assert_eq!(regex("(?=(ab))(a)", "[$^N]", "ab"), "[ab]b");
}

/// The pattern is read in Boost's syntax: escaped and class parentheses,
/// comments and quoting do not count, named groups do, other `(?…)` forms
/// and verbs do not; unpaired parentheses give no order.
#[test]
fn replace_rest_task_group_order_reads_boost_syntax() {
    let pattern = r"\((?:a)[)(](?<n>b)(?#(x)\Q)(\E(c)[]()](?'m'd)(?P<o>e)(?=(f))(*ACCEPT)";
    let chars: Vec<char> = pattern.chars().collect();
    let order = closes(pattern).unwrap();
    assert_eq!(order.len(), 5, "{order:?}");
    for (index, at) in order.iter().enumerate() {
        assert_eq!(chars[*at], ')', "group {}", index + 1);
    }
    assert_eq!(closes("[[:alpha:]](x)").unwrap().len(), 1);
    assert_eq!(closes("(a"), None);
    assert_eq!(closes("a)"), None);
}
