//! `$^N` (`$LAST_SUBMATCH_RESULT`) of a regex replacement: the group that
//! closed last. Neither regex engine (`regex` through `grep-regex`,
//! `fancy-regex`) reports the order in which groups closed, so it follows
//! from the match and the pattern: a matcher that runs from left to right
//! closes a group when it reaches the group's end, so the group that closed
//! last is the participating group that ends last; of groups ending at the
//! same position the one whose `)` stands later in the pattern closed later
//! (nested: the outer one, siblings: the later one, also an empty group at
//! that position). Inside a look-around this stays an approximation: a
//! look-ahead closes its groups before the text after them is matched, and
//! the engines do not say when.
//!
//! The pattern is read in Notepad++'s (Boost Perl) syntax: escapes (also
//! `\Q…\E`), character classes (`]` first is literal, `[:name:]`, `[=x=]`,
//! `[.x.]`), comments `(?#…)`, and the group forms of Boost: `(…)` and
//! `(?<name>…)`, `(?P<name>…)`, `(?'name'…)` capture, every other `(?…)` and
//! `(*…)` does not. Groups are numbered by their `(` as in both engines; a
//! pattern whose count differs from the match's (a form read otherwise by
//! the engine, `(?x)` comments) falls back to ends and starts alone.

/// The pattern position of the `)` of each capturing group, in group order
/// (index 0 = group 1); `None` for a pattern whose parentheses do not pair.
pub(in super::super) fn closes(pattern: &str) -> Option<Vec<usize>> {
    let chars: Vec<char> = pattern.chars().collect();
    let at = |index: usize| chars.get(index).copied();
    // Open groups: the number of a capturing one (`None`: not capturing).
    let mut open: Vec<Option<usize>> = Vec::new();
    let mut closes: Vec<Option<usize>> = Vec::new();
    let mut index = 0usize;
    while index < chars.len() {
        match chars[index] {
            '\\' if at(index + 1) == Some('Q') => {
                index += 2;
                while index < chars.len() && !(chars[index] == '\\' && at(index + 1) == Some('E')) {
                    index += 1;
                }
                index += 2;
            }
            '\\' => index += 2,
            '[' => index = class_end(&chars, index),
            '(' if at(index + 1) == Some('?') && at(index + 2) == Some('#') => {
                while index < chars.len() && chars[index] != ')' {
                    index += 1;
                }
                index += 1;
            }
            '(' => {
                let capturing = match (at(index + 1), at(index + 2), at(index + 3)) {
                    (Some('?'), Some('<'), Some('=' | '!')) => false,
                    (Some('?'), Some('<' | '\''), _) => true,
                    (Some('?'), Some('P'), Some('<')) => true,
                    (Some('?' | '*'), _, _) => false,
                    _ => true,
                };
                if capturing {
                    open.push(Some(closes.len()));
                    closes.push(None);
                } else {
                    open.push(None);
                }
                index += 1;
            }
            ')' => {
                if let Some(group) = open.pop()? {
                    closes[group] = Some(index);
                }
                index += 1;
            }
            _ => index += 1,
        }
    }
    if !open.is_empty() {
        return None;
    }
    closes.into_iter().collect()
}

/// The index after the character class that starts at `start` (`[`).
fn class_end(chars: &[char], start: usize) -> usize {
    let mut index = start + 1;
    if chars.get(index) == Some(&'^') {
        index += 1;
    }
    // A `]` right after `[` or `[^` is a member.
    if chars.get(index) == Some(&']') {
        index += 1;
    }
    while index < chars.len() {
        match chars[index] {
            '\\' => index += 2,
            '[' if matches!(chars.get(index + 1), Some(':' | '=' | '.')) => {
                let kind = chars[index + 1];
                let mut end = index + 2;
                while end + 1 < chars.len() && !(chars[end] == kind && chars[end + 1] == ']') {
                    end += 1;
                }
                index = end + 2;
            }
            ']' => return index + 1,
            _ => index += 1,
        }
    }
    chars.len()
}

/// `$^N` of a match with `groups` (0 = the whole match, `None` = did not
/// take part) and the `closes` of its pattern: the number of the group
/// that closed last, -1 without a participating group (Boost writes
/// nothing then).
pub(in super::super) fn last_closed(groups: &[Option<(usize, usize)>], closes: &[usize]) -> i64 {
    let ordered = closes.len() + 1 == groups.len();
    let mut best: Option<(usize, (usize, usize))> = None;
    for (index, span) in groups.iter().enumerate().skip(1) {
        let Some(span) = *span else { continue };
        let better = match best {
            None => true,
            Some((_, (_, end))) if span.1 != end => span.1 > end,
            // Same end: the `)` that stands later closed later.
            Some((known, _)) if ordered => closes[index - 1] > closes[known - 1],
            // Without the pattern: the group that starts later.
            Some((_, (start, _))) => span.0 > start,
        };
        if better {
            best = Some((index, span));
        }
    }
    best.map_or(-1, |(index, _)| index as i64)
}
