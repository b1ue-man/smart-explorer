//! The previews of a `replace` dry run while a mask list is active (plan
//! docs/plaene/2026-11-28-ersetzen-masken-shell, part E, gap 4): `before`
//! and `after` are windows of the whole old and the whole new content of the
//! file, each masked as a whole, so a value that runs over the edge of a
//! preview (a multi-line value, a regex or fuzzy match beyond the preview's
//! lines, a long line cut to `line_bytes`) shows as its placeholder and no
//! part of it is visible.
//!
//! The previews of a file are held until its `File` event (a dry run reports
//! a file's previews, then the file). Then the file is read again, the run's
//! search and replacement applied once more with previews that are not cut
//! (`ContentQuery::max_line_bytes` at its maximum): that gives the new
//! content and the whole lines of every change. The lines of a change start
//! in the new content at its line in the file plus the line ends the earlier
//! changes added or removed, so `line` stays the line of the file. A cut
//! preview is placed inside its whole lines; where it fits more than once,
//! every place must give the same masked text.
//!
//! A preview whose file changed since the run read it, that cannot be
//! decoded as the replacement decoded it, or that does not fit its whole
//! lines keeps `line` but not its texts (`before` and `after` are null,
//! `withheld` says why): without the whole masked file nothing guarantees
//! that no part of a value is shown.
use crate::agent_proto::{
    HitRef, Pick, ReplacePreview, ReplaceProgram, ReplaceRequest, ReplaceSelection,
};
use crate::cli::mcp::targets::Resolved;
use crate::masks::{MaskSet, MaskedText};
use crate::textview::TextEncoding;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::Read;
use std::ops::Range;

/// The reason of a preview without texts.
pub(super) const WITHHELD: &str = "the file could not be read and masked whole again (changed since, or not decodable as the replacement read it); a preview is shown only from the whole masked file while a mask list is active";

/// The previews of the files of one run, until each file is reported.
pub(super) struct PreviewMasker {
    /// The run's search and replacement with previews that are never cut;
    /// `None` when it cannot be built (every preview is withheld then).
    whole: Option<ReplaceProgram>,
    selection: ReplaceSelection,
    held: HashMap<String, Vec<ReplacePreview>>,
    /// Files in the order their first preview came.
    order: Vec<String>,
}

impl PreviewMasker {
    pub(super) fn new(request: &ReplaceRequest) -> Self {
        let mut query = request.query.clone();
        query.max_line_bytes = u32::MAX;
        Self {
            whole: ReplaceProgram::new(&query, &request.replacement).ok(),
            selection: request.selection.clone(),
            held: HashMap::new(),
            order: Vec::new(),
        }
    }

    /// Keeps a preview of `rel` until the file is reported.
    pub(super) fn hold(&mut self, rel: &str, preview: ReplacePreview) {
        if !self.held.contains_key(rel) {
            self.order.push(rel.to_string());
        }
        self.held.entry(rel.to_string()).or_default().push(preview);
    }

    /// The files whose previews are still held (a run that ended before it
    /// reported them), in the order they came.
    pub(super) fn pending(&self) -> Vec<String> {
        self.order
            .iter()
            .filter(|rel| self.held.contains_key(*rel))
            .cloned()
            .collect()
    }

    /// The masked preview records of `rel` below `target`, in their order.
    pub(super) fn release(&mut self, set: &MaskSet, target: &Resolved, rel: &str) -> Vec<Value> {
        let Some(previews) = self.held.remove(rel) else {
            return Vec::new();
        };
        self.order.retain(|held| held != rel);
        let content = read_file(target, rel);
        let texts = content
            .and_then(|content| self.masked_texts(set, &content, rel, &previews))
            .unwrap_or_else(|| vec![None; previews.len()]);
        let shown_rel = set.mask_path(rel);
        previews
            .iter()
            .zip(texts)
            .map(|(preview, texts)| record(&shown_rel, preview, texts))
            .collect()
    }

    /// `before` and `after` of every preview of the file `content`, masked
    /// from the whole old and new content; `None` for the whole file when
    /// it no longer gives these previews.
    fn masked_texts(
        &self,
        set: &MaskSet,
        content: &[u8],
        rel: &str,
        previews: &[ReplacePreview],
    ) -> Option<Vec<Option<(String, String)>>> {
        let program = self.whole.as_ref()?;
        let hits: Vec<HitRef>;
        let pick = match &self.selection {
            ReplaceSelection::Hits(all) => {
                hits = all.iter().filter(|hit| hit.rel == rel).cloned().collect();
                Pick::Hits(&hits)
            }
            ReplaceSelection::All | ReplaceSelection::Files(_) => Pick::All,
        };
        let replaced = program.apply(content, pick, true).ok()?;
        if replaced.previews.len() != previews.len() {
            return None;
        }
        let old = MaskedDoc::new(set, decode(content)?)?;
        let new = MaskedDoc::new(set, decode(&replaced.content)?)?;
        place_previews(&old, &new, previews, &replaced.previews)
    }
}

/// The masked texts of `shown` (the run's previews) from the whole lines
/// `whole` (the same previews uncut) in the masked old and new documents;
/// `None` when the two lists do not belong together.
pub(super) fn place_previews(
    old: &MaskedDoc,
    new: &MaskedDoc,
    shown: &[ReplacePreview],
    whole: &[ReplacePreview],
) -> Option<Vec<Option<(String, String)>>> {
    // Line ends the changes so far added (removed, when negative).
    let mut shift: i64 = 0;
    let mut out = Vec::with_capacity(shown.len());
    for (shown, whole) in shown.iter().zip(whole) {
        if shown.line != whole.line {
            return None;
        }
        let new_line = i64::try_from(whole.line)
            .ok()
            .and_then(|line| line.checked_add(shift))
            .and_then(|line| u64::try_from(line).ok())?;
        let before = old.window(whole.line, &whole.before, &shown.before);
        let after = new.window(new_line, &whole.after, &shown.after);
        out.push(before.zip(after));
        shift += line_ends(&whole.after) - line_ends(&whole.before);
    }
    Some(out)
}

fn line_ends(text: &str) -> i64 {
    i64::try_from(text.matches('\n').count()).unwrap_or(i64::MAX)
}

/// One record of the `previews` stream.
fn record(rel: &str, preview: &ReplacePreview, texts: Option<(String, String)>) -> Value {
    let mut value = match texts {
        Some((before, after)) => json!({
            "rel": rel,
            "line": preview.line,
            "before": before,
            "after": after,
        }),
        None => json!({
            "rel": rel,
            "line": preview.line,
            "before": Value::Null,
            "after": Value::Null,
            "withheld": WITHHELD,
        }),
    };
    if let (true, Value::Object(fields)) = (preview.truncated, &mut value) {
        fields.insert("truncated".into(), json!(true));
    }
    value
}

/// The file `rel` of the run below `target`, as the replacement reads it
/// (`vfs::content_replace` `Run::path`: a target that is a file is read
/// itself).
fn read_file(target: &Resolved, rel: &str) -> Option<Vec<u8>> {
    let root_is_file = target
        .backend
        .stat(&target.path)
        .is_ok_and(|meta| !meta.is_dir && !meta.is_symlink && !meta.special);
    let path = if root_is_file || rel.is_empty() {
        target.path.clone()
    } else {
        crate::cli::ops::join(&target.path, rel)
    };
    let mut reader = target.backend.open_read(&path).ok()?;
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

/// A file's text as the replacement shows it (`content_replace_text.rs`):
/// UTF-8 after its BOM, UTF-16 by its BOM, UTF-8, otherwise Windows-1252.
pub(super) fn decode(bytes: &[u8]) -> Option<String> {
    let (encoding, body) = if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        (TextEncoding::Utf8Bom, rest)
    } else if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        (TextEncoding::Utf16Le, rest)
    } else if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        (TextEncoding::Utf16Be, rest)
    } else if let Ok(text) = std::str::from_utf8(bytes) {
        return Some(text.to_string());
    } else {
        (TextEncoding::Windows1252, bytes)
    };
    if encoding.unit_width() == 2 && body.len() % 2 != 0 {
        return None;
    }
    Some(encoding.decode(body))
}

/// A whole text and its masked form, with the lines of both.
pub(super) struct MaskedDoc {
    text: String,
    /// Start of every line of `text`.
    starts: Vec<usize>,
    masked: MaskedText,
    /// Start of every line of the masked text.
    masked_starts: Vec<usize>,
}

impl MaskedDoc {
    /// `None` when the masking changed the number of lines (a placeholder
    /// keeps the line ends of its value, so it never should).
    pub(super) fn new(set: &MaskSet, text: String) -> Option<Self> {
        let masked = set.mask(&text);
        let starts = line_starts(&text);
        let masked_starts = line_starts(&masked.text);
        (starts.len() == masked_starts.len()).then_some(Self {
            text,
            starts,
            masked,
            masked_starts,
        })
    }

    /// The masked text of `shown`, which lies in the lines `whole` that
    /// start at the start of line `line` (1-based). The window is the masked
    /// range of `shown` (a value it touches is its whole placeholder),
    /// limited to the masked lines `shown` covers.
    pub(super) fn window(&self, line: u64, whole: &str, shown: &str) -> Option<String> {
        let first = usize::try_from(line.checked_sub(1)?).ok()?;
        let start = *self.starts.get(first)?;
        if self.text.get(start..start.checked_add(whole.len())?)? != whole {
            return None;
        }
        let mut found: Option<&str> = None;
        for offset in places(whole, shown) {
            let from = start + offset;
            let top = first + whole[..offset].matches('\n').count();
            let bottom = top + shown.matches('\n').count();
            let bounds = self.masked_start(top)?..self.masked_end(bottom, shown.ends_with('\r'));
            let window = clamp(self.masked.map_range(from..from + shown.len()), &bounds);
            let piece = self.masked.text.get(window)?;
            match found {
                None => found = Some(piece),
                Some(seen) if seen == piece => {}
                // The cut fits at places that mask differently: which one
                // the run showed is not known.
                Some(_) => return None,
            }
        }
        found.map(str::to_string)
    }

    fn masked_start(&self, line: usize) -> Option<usize> {
        self.masked_starts.get(line).copied()
    }

    /// End of masked line `line` without its line end (`\n`, `\r\n`; the
    /// `\r` stays with `keep_cr`, for a preview that ends with it).
    fn masked_end(&self, line: usize, keep_cr: bool) -> usize {
        let Some(next) = self.masked_starts.get(line + 1) else {
            return self.masked.text.len();
        };
        let end = next - 1;
        let cr = end > 0 && self.masked.text.as_bytes()[end - 1] == b'\r';
        if cr && !keep_cr {
            end - 1
        } else {
            end
        }
    }
}

/// Where a line starts (after every `\n`, as the replacement counts lines).
fn line_starts(text: &str) -> Vec<usize> {
    std::iter::once(0)
        .chain(text.match_indices('\n').map(|(at, _)| at + 1))
        .collect()
}

fn clamp(range: Range<usize>, bounds: &Range<usize>) -> Range<usize> {
    let from = range.start.clamp(bounds.start, bounds.end);
    from..range.end.clamp(from, bounds.end)
}

/// Every byte offset at which `part` occurs in `whole`, overlapping ones
/// included.
fn places<'a>(whole: &'a str, part: &'a str) -> impl Iterator<Item = usize> + 'a {
    let mut from = Some(0usize);
    std::iter::from_fn(move || {
        let at = from?;
        let found = at + whole.get(at..)?.find(part)?;
        from = whole[found..]
            .chars()
            .next()
            .map(|next| found + next.len_utf8())
            .filter(|_| !part.is_empty());
        Some(found)
    })
}

#[cfg(test)]
#[path = "replace_tool_preview_tests.rs"]
mod tests;
