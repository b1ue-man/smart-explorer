//! Bounded run-header persistence for the replace journal (`run.sealed` plus
//! optional sealed companion files `pattern.sealed` and `replacement.sealed`
//! when pattern or replacement texts exceed `INLINE_TEXT_LIMIT`).
use std::io;
use std::path::Path;

use super::super::replace_journal_seal::{
    open_file, seal_new_file, seal_replace_file, sealed_len, JournalKey,
};
use super::space::{record_need, FILE_SLACK};
use super::{header_label, RunRecord, RunState, HEADER_NAME};

const PATTERN_NAME: &str = "pattern.sealed";
const REPLACEMENT_NAME: &str = "replacement.sealed";

/// Inline UTF-8 byte budget per text field in newly created `run.sealed`
/// headers; even with 6x JSON escaping (`\u00XX`), two 64-KiB fields stay well
/// inside the 1-MiB `HEADER_RECORD_LIMIT`.
pub(super) const INLINE_TEXT_LIMIT: usize = 64 * 1024;

/// Maximum serialized JSON size of newly created `run.sealed` headers.
pub(super) const HEADER_RECORD_LIMIT: u64 = 1024 * 1024;

/// Maximum plain byte size of companion `pattern.sealed` / `replacement.sealed`
/// payloads and of pre-existing legacy `run.sealed` headers written before
/// companion files existed.
pub(super) const LARGE_HEADER_LIMIT: u64 = 64 * 1024 * 1024;

pub(super) fn is_false(flag: &bool) -> bool {
    !*flag
}

fn pattern_label(id: &str) -> String {
    format!("{id}/pattern")
}

fn replacement_label(id: &str) -> String {
    format!("{id}/replacement")
}

/// UTF-8 character-boundary prefix of at most `max_bytes` bytes.
pub(super) fn preview_prefix(text: &str, max_bytes: usize) -> &str {
    if text.len() <= max_bytes {
        return text;
    }
    let mut end = max_bytes;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// Validates text bounds and computes the disk reservation needed for the run
/// header (written at start and rewritten at finish) plus any one-time sealed
/// companion files for oversized pattern/replacement texts.
pub(super) fn header_space_need(
    location: &str,
    root: &str,
    pattern: &str,
    replacement: &str,
) -> io::Result<u64> {
    if pattern.len() as u64 > LARGE_HEADER_LIMIT || replacement.len() as u64 > LARGE_HEADER_LIMIT {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Such- oder Ersatztext überschreitet die Lesegrenze des Ersetzungsjournals",
        ));
    }
    let pattern_inline = preview_prefix(pattern, INLINE_TEXT_LIMIT);
    let replacement_inline = preview_prefix(replacement, INLINE_TEXT_LIMIT);
    let mut total = 2 * record_need(&[location, root, pattern_inline, replacement_inline]);
    if pattern.len() > INLINE_TEXT_LIMIT {
        total = total.saturating_add(sealed_len(pattern.len() as u64) + FILE_SLACK);
    }
    if replacement.len() > INLINE_TEXT_LIMIT {
        total = total.saturating_add(sealed_len(replacement.len() as u64) + FILE_SLACK);
    }
    Ok(total)
}

/// Creates the initial `RunRecord` and any companion files in `dir`, enforcing
/// that the serialized `run.sealed` fits `HEADER_RECORD_LIMIT`.
pub(super) fn create_initial_header(
    key: &JournalKey,
    dir: &Path,
    id: &str,
    created_ms: i64,
    (location, root, mode): (&str, &str, &str),
    (pattern, replacement): (&str, &str),
) -> io::Result<RunRecord> {
    let pattern_external = pattern.len() > INLINE_TEXT_LIMIT;
    let replacement_external = replacement.len() > INLINE_TEXT_LIMIT;
    if pattern_external {
        seal_new_file(
            key,
            &pattern_label(id),
            pattern.as_bytes(),
            &dir.join(PATTERN_NAME),
        )?;
    }
    if replacement_external {
        seal_new_file(
            key,
            &replacement_label(id),
            replacement.as_bytes(),
            &dir.join(REPLACEMENT_NAME),
        )?;
    }
    let record = RunRecord {
        id: id.to_string(),
        created_ms,
        location: location.to_string(),
        root: root.to_string(),
        pattern: preview_prefix(pattern, INLINE_TEXT_LIMIT).to_string(),
        replacement: preview_prefix(replacement, INLINE_TEXT_LIMIT).to_string(),
        mode: mode.to_string(),
        state: RunState::Running.key().to_string(),
        files_changed: 0,
        replacements: 0,
        names_changed: 0,
        pattern_external,
        replacement_external,
    };
    write_header_bounded(key, dir, &record, HEADER_RECORD_LIMIT)?;
    Ok(record)
}

/// Writes `record` to `run.sealed` while refusing any payload that exceeds `limit`.
pub(super) fn write_header_bounded(
    key: &JournalKey,
    dir: &Path,
    record: &RunRecord,
    limit: u64,
) -> io::Result<()> {
    let plain = serde_json::to_vec(record).map_err(|error| io::Error::other(error.to_string()))?;
    if plain.len() as u64 > limit {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Kopf des Ersetzungslaufs überschreitet die zulässige Journalgröße",
        ));
    }
    seal_replace_file(
        key,
        &header_label(&record.id),
        &plain,
        &dir.join(HEADER_NAME),
    )
}

/// Reads `run.sealed` without loading external pattern/replacement companion
/// files (sufficient for `undo`, and supports legacy headers up to `LARGE_HEADER_LIMIT`).
pub(super) fn read_header(key: &JournalKey, dir: &Path, id: &str) -> io::Result<RunRecord> {
    let plain = open_file(
        key,
        &header_label(id),
        &dir.join(HEADER_NAME),
        LARGE_HEADER_LIMIT,
    )?;
    serde_json::from_slice(&plain)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))
}

/// Reads `run.sealed` and resolves external `pattern.sealed` / `replacement.sealed`
/// texts for `history`.
pub(super) fn read_full_header(key: &JournalKey, dir: &Path, id: &str) -> io::Result<RunRecord> {
    let mut record = read_header(key, dir, id)?;
    if record.pattern_external {
        let bytes = open_file(
            key,
            &pattern_label(id),
            &dir.join(PATTERN_NAME),
            LARGE_HEADER_LIMIT,
        )?;
        record.pattern = String::from_utf8(bytes)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))?;
    }
    if record.replacement_external {
        let bytes = open_file(
            key,
            &replacement_label(id),
            &dir.join(REPLACEMENT_NAME),
            LARGE_HEADER_LIMIT,
        )?;
        record.replacement = String::from_utf8(bytes)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))?;
    }
    Ok(record)
}
