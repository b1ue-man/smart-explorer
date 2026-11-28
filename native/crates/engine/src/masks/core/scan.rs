//! Finding the spans to mask in every encoding (plan E, R1). The matcher
//! runs on the bytes as they are (UTF-8 and every ASCII-compatible text)
//! and on decoded views: the UTF-16 regions of the buffer, each code page
//! of [`Encodings`] where the bytes are not valid UTF-8, and the JSON string
//! escapes of each of those (two levels: `ü` and `\\u00fc`). Hits of
//! all passes map onto the source bytes and merge into their union, so no
//! part of a value stays visible in any of the readings.
//!
//! A union found in a UTF-16 view is aligned to whole code units and gets
//! the UTF-16 form (its placeholder is written in UTF-16) when its bytes
//! decode exactly; every other union keeps the plain form.
//!
//! Pure UTF-8 without NUL bytes and without JSON escapes runs the matcher
//! once, as before: the checks for the other passes are linear byte scans.
use super::encodings::Encodings;
use super::layout::{bom_at_start, decode_exact, Endian, Layout};
use super::matcher::Matcher;
use super::views::{self, View};

/// JSON escape levels decoded on top of a reading.
const JSON_LEVELS: u8 = 2;

/// How the placeholder of a hit is written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Form {
    /// UTF-8 placeholder; the found bytes are kept as they are.
    Plain,
    /// UTF-16 placeholder in `endian`; `text` is the found text decoded.
    Utf16 { endian: Endian, text: String },
}

/// A span to mask with the entry that names its placeholder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Hit {
    pub start: usize,
    pub end: usize,
    pub owner: usize,
    pub form: Form,
}

/// What a buffer is: text (a `&str`: no UTF-16, no code pages) or bytes,
/// with the UTF-16 facts a stream carries from earlier pieces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Mode {
    pub bytes: bool,
    /// The buffer is UTF-16 from its first byte (BOM at the start).
    pub whole: Option<Endian>,
    /// Byte order on a tie of the UTF-16 detection.
    pub prefer: Endian,
}

impl Mode {
    pub(crate) fn text() -> Self {
        Self {
            bytes: false,
            whole: None,
            prefer: Endian::Le,
        }
    }

    /// Bytes of a whole file or content: UTF-16 throughout after a BOM.
    pub(crate) fn bytes(bytes: &[u8]) -> Self {
        Self {
            bytes: true,
            whole: bom_at_start(bytes),
            prefer: Endian::Le,
        }
    }
}

/// The hits of a buffer and its UTF-16 layout (the stream cuts with it).
pub(crate) struct Scan {
    pub hits: Vec<Hit>,
    pub layout: Layout,
}

#[derive(Clone, Copy, Debug)]
struct Tagged {
    start: usize,
    end: usize,
    owner: usize,
    utf16: bool,
}

/// The merged hits of `bytes`, sorted and disjoint.
pub(crate) fn scan(matcher: &Matcher, encodings: &Encodings, bytes: &[u8], mode: Mode) -> Scan {
    if matcher.is_empty() {
        return Scan {
            hits: Vec::new(),
            layout: Layout::default(),
        };
    }
    let mut found = Vec::new();
    let reach = matcher.hold().max(64);
    collect(matcher, bytes, &[], false, 0, reach, &mut found);
    let layout = if mode.bytes {
        Layout::detect(bytes, mode.whole, mode.prefer)
    } else {
        Layout::default()
    };
    if mode.bytes {
        utf16_pass(matcher, bytes, &layout, reach, &mut found);
        if !layout.alternates.is_empty() {
            // The other reading of ambiguous regions: only its hits that
            // reach beyond the chosen region add anything.
            let mut other = Vec::new();
            utf16_pass(
                matcher,
                bytes,
                &layout.alternate_layout(),
                reach,
                &mut other,
            );
            found.extend(other.into_iter().filter(|hit| {
                layout
                    .region_at(hit.start)
                    .is_none_or(|region| hit.end > region.end)
            }));
        }
        if std::str::from_utf8(bytes).is_err() {
            let invalid = views::InvalidUtf8::new(bytes);
            let windows = views::windows(invalid, bytes.len(), reach, reach);
            for codepage in encodings.codepages() {
                for window in &windows {
                    let (start, end) = views::snap(bytes, *window);
                    let view = views::codepage_view(bytes, codepage, start, end);
                    collect(matcher, &view.bytes, &[&view], false, 0, reach, &mut found);
                }
            }
        }
    }
    let hits = finish(found, bytes, &layout);
    Scan { hits, layout }
}

/// Matches in the UTF-16 regions of `layout`.
fn utf16_pass(
    matcher: &Matcher,
    bytes: &[u8],
    layout: &Layout,
    reach: usize,
    out: &mut Vec<Tagged>,
) {
    let regions = layout
        .regions
        .iter()
        .map(|region| (region.start, region.end));
    for (start, end) in views::windows(regions, bytes.len(), 0, reach) {
        if let Some(view) = views::utf16_view(bytes, layout, start, end) {
            collect(matcher, &view.bytes, &[&view], true, 0, reach, out);
        }
    }
}

/// Matches of `current` (the innermost view of `chain`, or the source
/// itself) mapped onto the source, then those of its JSON escapes.
fn collect(
    matcher: &Matcher,
    current: &[u8],
    chain: &[&View],
    utf16: bool,
    level: u8,
    reach: usize,
    out: &mut Vec<Tagged>,
) {
    for span in matcher.find(current) {
        let (start, end) = map(chain, span.start, span.end);
        out.push(Tagged {
            start,
            end,
            owner: span.owner,
            utf16,
        });
    }
    if level >= JSON_LEVELS {
        return;
    }
    let points = views::escape_points(current).map(|pos| (pos, pos + 2));
    for window in views::windows(points, current.len(), reach, reach) {
        let (start, end) = views::snap(current, window);
        let view = views::json_view(current, start, end);
        let mut inner: Vec<&View> = chain.to_vec();
        inner.push(&view);
        collect(matcher, &view.bytes, &inner, utf16, level + 1, reach, out);
    }
}

/// A span of the innermost view mapped onto the source bytes.
fn map(chain: &[&View], mut start: usize, mut end: usize) -> (usize, usize) {
    for view in chain.iter().rev() {
        let mapped_start = view.source_start(start);
        end = view.source_end(end).max(mapped_start);
        start = mapped_start;
    }
    (start, end)
}

/// Unions of overlapping hits; UTF-16 unions aligned to code units and
/// given their form.
fn finish(found: Vec<Tagged>, bytes: &[u8], layout: &Layout) -> Vec<Hit> {
    let mut unions = unite(found);
    if !layout.is_empty() {
        for union in unions.iter_mut().filter(|union| union.utf16) {
            union.start = layout.align_down(union.start);
            union.end = layout.align_up(union.end).min(bytes.len());
        }
        unions = unite(unions);
    }
    unions
        .into_iter()
        .map(|union| {
            let form = union
                .utf16
                .then(|| layout.region_at(union.start).map(|region| region.endian))
                .flatten()
                .and_then(|endian| {
                    decode_exact(&bytes[union.start..union.end], endian)
                        .map(|text| Form::Utf16 { endian, text })
                })
                .unwrap_or(Form::Plain);
            Hit {
                start: union.start,
                end: union.end,
                owner: union.owner,
                form,
            }
        })
        .collect()
}

/// Unions of overlapping spans: the longest member (then the first entry)
/// names the placeholder; a union with a UTF-16 member is UTF-16.
fn unite(mut spans: Vec<Tagged>) -> Vec<Tagged> {
    spans.retain(|span| span.start < span.end);
    spans.sort_by_key(|span| (span.start, std::cmp::Reverse(span.end), span.owner));
    let mut merged: Vec<(Tagged, usize)> = Vec::new();
    for span in spans {
        let len = span.end - span.start;
        match merged.last_mut() {
            Some((current, longest)) if span.start < current.end => {
                if len > *longest || (len == *longest && span.owner < current.owner) {
                    current.owner = span.owner;
                    *longest = len;
                }
                current.end = current.end.max(span.end);
                current.utf16 |= span.utf16;
            }
            _ => merged.push((span, len)),
        }
    }
    merged.into_iter().map(|(span, _)| span).collect()
}
