//! `grep` with `⟦Label⟧` as the whole pattern (plan
//! docs/plaene/2026-11-29-namen-sperre-mcp D7, K1): every value and variant
//! of the entries with that label, found by the masking's own matching
//! (`LabelSearch`: literal, regex, fuzzy, every encoding). The content
//! search walks the files with the call's filters, folder regexes, ignore
//! files and binary rule (a match of any character, names only); each
//! reported file is read again and searched with the label, and its hit
//! lines are masked from the whole masked file as `grep_mask.rs` does
//! (placeholders keep the line count, so line numbers stay). The pattern's
//! `mode`, `match_case` and `whole_word` do not apply: the entries' own
//! options do.
use super::super::grep_records::{run_search, Records};
use super::super::jobs::{Job, JobEnd, JobStatus};
use super::super::targets::{Resolved, Targets};
use super::{skipped_value, GrepControl, GrepRequest};
use crate::agent_proto::{ContentEvent, LineHit, TextMode};
use crate::masks::{LabelSearch, MaskSet};
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashSet};
use std::io::Read;
use std::ops::Range;
use std::sync::atomic::Ordering;
use std::sync::Arc;

/// The walk's pattern: any character, so every text file with content is
/// reported once.
const ANY: &str = "(?s).";

/// The search of one job for every value of `search`'s label.
pub(super) fn work(
    job: &Arc<Job>,
    target: &Resolved,
    (set, search): (&Arc<MaskSet>, &LabelSearch),
    request: &GrepRequest,
    stream: &'static str,
    control: &GrepControl,
    targets: &Targets,
) -> JobEnd {
    let mut walk = request.query.clone();
    walk.pattern = ANY.into();
    walk.mode = TextMode::Regex;
    walk.match_case = false;
    walk.whole_word = false;
    walk.dot_matches_newline = false;
    walk.files_only = true;
    walk.max_hits = 0;
    walk.context_lines = 0;
    let context = request.query.context_lines as usize;
    let limit = request.query.max_hits;
    let mut records = Records::new(request.output, request.json, false, context > 0);
    let mut seen = HashSet::new();
    let (mut files_matched, mut hits, mut limited) = (0u64, 0u64, false);
    let mut skipped = Vec::new();
    let mut write_error = None;
    let mut buffer = Vec::new();
    let outcome = run_search(
        target.backend.clone(),
        target.path.clone(),
        walk,
        control.cancel.clone(),
        &mut |event| match event {
            ContentEvent::Hits { rel, size, .. } => {
                if write_error.is_some() || limited || !seen.insert(rel.clone()) {
                    return;
                }
                let Some(bytes) = read_file(target, &rel, size) else {
                    return;
                };
                let mut lines = lines_of(set, search, &bytes, context);
                let mut own = 0u64;
                let mut keep = lines.len();
                for (index, line) in lines.iter().enumerate() {
                    if line.context {
                        continue;
                    }
                    if limit > 0 && hits + own >= limit {
                        keep = index;
                        limited = true;
                        break;
                    }
                    own += 1;
                }
                lines.truncate(keep);
                if own == 0 {
                    return;
                }
                files_matched += 1;
                hits += own;
                control.hits.store(hits, Ordering::SeqCst);
                buffer.clear();
                records.hits(&set.mask_path(&rel), &lines, true, &mut buffer);
                if let Err(error) = job.append(stream, &buffer) {
                    write_error = Some(error);
                    control.cancel.store(true, Ordering::SeqCst);
                }
                if limited {
                    control.cancel.store(true, Ordering::SeqCst);
                }
            }
            ContentEvent::Skipped { rel, reason } => {
                if skipped.len() < super::SKIPPED_LISTED {
                    skipped.push(skipped_value(&rel, &reason));
                }
            }
            ContentEvent::Progress { files, bytes, .. } => {
                control.files.store(files, Ordering::SeqCst);
                control.bytes.store(bytes, Ordering::SeqCst);
                job.changed();
            }
        },
    );
    let mut result = json!({
        "root": target.path,
        "target": target.spec,
        "pattern": request.query.pattern,
        "label": search.label(),
        "output": request.output.key(),
        "searched_at": super::searched_at(&*target.backend),
        "skipped_items": skipped,
        "files_matched": files_matched,
        "hits": hits,
        "limited": limited,
    });
    if request.query.respect_ignore_files {
        insert(&mut result, "gitignore", json!(true));
    }
    match (outcome, write_error) {
        (_, Some(error)) => JobEnd {
            status: JobStatus::Failed,
            result,
            error: Some(error),
        },
        (Ok(summary), None) => {
            insert(&mut result, "files_searched", json!(summary.files_searched));
            insert(&mut result, "bytes", json!(summary.bytes));
            insert(&mut result, "skipped", json!(summary.skipped));
            JobEnd {
                status: if job.cancel_requested() {
                    JobStatus::Cancelled
                } else {
                    JobStatus::Completed
                },
                result,
                error: None,
            }
        }
        // The walk stopped because the limit was reached.
        (Err(_), None) if limited && !job.cancel_requested() => JobEnd {
            status: JobStatus::Completed,
            result,
            error: None,
        },
        (Err(error), None) => {
            let cancelled = job.cancel_requested();
            let text = targets.io_error(target, error);
            JobEnd {
                status: if cancelled {
                    JobStatus::Cancelled
                } else {
                    JobStatus::Failed
                },
                result,
                error: Some(text),
            }
        }
    }
}

fn insert(result: &mut Value, key: &str, value: Value) {
    if let Value::Object(fields) = result {
        fields.insert(key.into(), value);
    }
}

/// The bytes of file `rel` below the target (a search of one file names it
/// by its name, below no folder).
fn read_file(target: &Resolved, rel: &str, size: u64) -> Option<Vec<u8>> {
    let path = if rel.is_empty() {
        target.path.clone()
    } else {
        crate::cli::ops::join(&target.path, rel)
    };
    let mut reader = target
        .backend
        .open_read(&path)
        .or_else(|_| {
            if target.path.rsplit(['/', '\\']).next() == Some(rel) {
                target.backend.open_read(&target.path)
            } else {
                Err(std::io::Error::from(std::io::ErrorKind::NotFound))
            }
        })
        .ok()?;
    let mut bytes = Vec::new();
    bytes.try_reserve(usize::try_from(size).ok()?).ok()?;
    reader.read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

/// The text of a file as the search shows it: UTF-16 by its BOM, UTF-8
/// without its BOM; `None` for anything else.
fn decode(bytes: &[u8]) -> Option<String> {
    let utf16 = |little: bool| {
        let units = bytes[2..].chunks_exact(2).map(|pair| {
            if little {
                u16::from_le_bytes([pair[0], pair[1]])
            } else {
                u16::from_be_bytes([pair[0], pair[1]])
            }
        });
        char::decode_utf16(units)
            .collect::<Result<String, _>>()
            .ok()
    };
    match bytes {
        [0xFF, 0xFE, ..] => utf16(true),
        [0xFE, 0xFF, ..] => utf16(false),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8(rest.to_vec()).ok(),
        _ => String::from_utf8(bytes.to_vec()).ok(),
    }
}

/// `[start, end)` of each line of `bytes` without `\n` or `\r\n`.
fn line_ranges(bytes: &[u8]) -> Vec<(usize, usize)> {
    let mut lines = Vec::new();
    let mut start = 0;
    for (index, byte) in bytes.iter().enumerate() {
        if *byte == b'\n' {
            let end = if index > start && bytes[index - 1] == b'\r' {
                index - 1
            } else {
                index
            };
            lines.push((start, end));
            start = index + 1;
        }
    }
    lines.push((start, bytes.len()));
    lines
}

/// The indices of the lines `ranges` touch, and those within `context`
/// lines of them.
fn line_indices(
    lines: &[(usize, usize)],
    ranges: &[Range<usize>],
    context: usize,
) -> (BTreeSet<usize>, BTreeSet<usize>) {
    let mut hit = BTreeSet::new();
    let last = lines.len().saturating_sub(1);
    for range in ranges {
        let first = lines.partition_point(|line| line.1 < range.start).min(last);
        hit.insert(first);
        let mut index = first + 1;
        while index < lines.len() && lines[index].0 < range.end {
            hit.insert(index);
            index += 1;
        }
    }
    let mut near = BTreeSet::new();
    for &index in &hit {
        let from = index.saturating_sub(context);
        let to = (index + context).min(last);
        near.extend((from..=to).filter(|near| !hit.contains(near)));
    }
    (hit, near)
}

/// The hit and context lines of one file, masked.
pub(super) fn lines_of(
    set: &MaskSet,
    search: &LabelSearch,
    bytes: &[u8],
    context: usize,
) -> Vec<LineHit> {
    match decode(bytes) {
        Some(text) => text_lines(set, search, &text, context),
        None => byte_lines(set, search, bytes, context),
    }
}

fn text_lines(set: &MaskSet, search: &LabelSearch, text: &str, context: usize) -> Vec<LineHit> {
    let ranges = search.find(text);
    if ranges.is_empty() {
        return Vec::new();
    }
    let lines = line_ranges(text.as_bytes());
    let (hit, near) = line_indices(&lines, &ranges, context);
    let masked = set.mask(text);
    let masked_lines = line_ranges(masked.text.as_bytes());
    let whole = masked_lines.len() == lines.len();
    let mut out = Vec::new();
    for index in hit.union(&near).copied() {
        let (start, end) = lines[index];
        let is_hit = hit.contains(&index);
        let own: Vec<Range<usize>> = ranges
            .iter()
            .filter(|range| range.start < end.max(start + 1) && range.end > start)
            .map(|range| range.start.max(start)..range.end.min(end))
            .collect();
        let line = if whole {
            let bounds = masked_lines[index];
            let shown = masked.text.get(bounds.0..bounds.1).unwrap_or_default();
            let mapped = own
                .iter()
                .map(|range| masked.map_range(range.clone()))
                .map(|range| clamp(range, bounds))
                .collect();
            (bounds.0, shown.to_string(), mapped)
        } else {
            // Masked alone: a value over several lines shows in each.
            let alone = set.mask(&text[start..end]);
            let mapped = own
                .iter()
                .map(|range| alone.map_range(range.start - start..range.end - start))
                .collect();
            (start, alone.text, mapped)
        };
        out.push(line_hit(index, line, is_hit));
    }
    out
}

fn byte_lines(set: &MaskSet, search: &LabelSearch, bytes: &[u8], context: usize) -> Vec<LineHit> {
    let ranges = search.find_bytes(bytes);
    if ranges.is_empty() {
        return Vec::new();
    }
    let lines = line_ranges(bytes);
    let (hit, near) = line_indices(&lines, &ranges, context);
    hit.union(&near)
        .copied()
        .map(|index| {
            let (start, end) = lines[index];
            // Masked in every encoding before the line is shown as UTF-8;
            // the ranges cannot be placed in that text.
            let text = String::from_utf8_lossy(&set.mask_bytes(&bytes[start..end])).into_owned();
            line_hit(index, (start, text, Vec::new()), hit.contains(&index))
        })
        .collect()
}

/// `range` of the masked file within the line `start..end`, relative to it.
fn clamp(range: Range<usize>, (start, end): (usize, usize)) -> Range<usize> {
    let from = range.start.clamp(start, end);
    let to = range.end.clamp(from, end);
    from - start..to - start
}

fn line_hit(
    index: usize,
    (offset, text, ranges): (usize, String, Vec<Range<usize>>),
    is_hit: bool,
) -> LineHit {
    LineHit {
        line: index as u64 + 1,
        offset: offset as u64,
        text,
        ranges: if is_hit {
            ranges
                .into_iter()
                .filter(|range| range.start < range.end)
                .filter_map(|range| {
                    Some((
                        u32::try_from(range.start).ok()?,
                        u32::try_from(range.end).ok()?,
                    ))
                })
                .collect()
        } else {
            Vec::new()
        },
        truncated: false,
        context: !is_hit,
    }
}
