//! Combine only independent edits expressed in coordinates of the same
//! base. No newline normalization, marker insertion, or last-writer-wins.
use similar::{DiffTag, TextDiff};
use std::ops::Range;
use std::time::{Duration, Instant};

#[derive(PartialEq)]
struct Edit {
    span: Range<usize>,
    replacement: String,
}

fn edits(base: &[&str], side: &[&str], deadline: Instant) -> Option<Vec<Edit>> {
    let diff = TextDiff::configure()
        .deadline(deadline)
        .diff_slices(base, side);
    let mut result = Vec::new();
    for op in diff.ops() {
        if Instant::now() >= deadline {
            return None;
        }
        if op.tag() != DiffTag::Equal {
            result.push(Edit {
                span: op.old_range(),
                replacement: side[op.new_range()].concat(),
            });
        }
    }
    Some(result)
}

pub(crate) fn combine(base: &str, mine: &str, current: &str) -> Option<String> {
    let deadline = Instant::now().checked_add(Duration::from_secs(2))?;
    fn lines(text: &str) -> Option<Vec<&str>> {
        let v: Vec<_> = text.split_inclusive('\n').take(100_001).collect();
        (v.len() <= 100_000).then_some(v)
    }
    let base = lines(base)?;
    let mut changes = edits(&base, &lines(mine)?, deadline)?;
    changes.extend(edits(&base, &lines(current)?, deadline)?);
    changes.sort_by_key(|e| (e.span.start, e.span.end));
    changes.dedup();
    let mut result = String::new();
    let mut cursor = 0;
    let mut insertion = None;
    for edit in changes {
        if edit.span.start < cursor || insertion == Some(edit.span.start) {
            return None;
        }
        insertion = edit.span.is_empty().then_some(edit.span.start);
        result.extend(base[cursor..edit.span.start].iter().copied());
        result.push_str(&edit.replacement);
        cursor = edit.span.end;
    }
    result.extend(base[cursor..].iter().copied());
    (Instant::now() < deadline).then_some(result)
}
