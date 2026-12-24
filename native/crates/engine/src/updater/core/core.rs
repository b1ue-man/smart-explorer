//! Pure platform-independent parsing and version comparison of the updater.
use std::path::Path;

pub(super) const STAGED_SHA_MARKER: &str = ".sha256-";
/// Upper bound for feed metadata text files (`version.txt`, `.sha256` sidecars).
pub(super) const MAX_METADATA_BYTES: u64 = 64 * 1024;

pub(super) fn staged_sha256_from_path(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_str()?;
    let start = name.find(STAGED_SHA_MARKER)? + STAGED_SHA_MARKER.len();
    let token = name.get(start..start + 64)?.to_ascii_lowercase();
    if token.len() == 64 && token.chars().all(|c| c.is_ascii_hexdigit()) {
        Some(token)
    } else {
        None
    }
}

pub(super) fn parse_sha256_file(raw: &str, name: &str) -> Result<String, String> {
    let token = raw
        .split_whitespace()
        .next()
        .ok_or_else(|| format!("Hash-Datei {} ist leer", name))?
        .to_ascii_lowercase();
    if token.len() == 64 && token.chars().all(|c| c.is_ascii_hexdigit()) {
        Ok(token)
    } else {
        Err(format!(
            "Hash-Datei {} enthaelt keinen gueltigen SHA-256",
            name
        ))
    }
}

/// Validates and canonicalizes a version string (`"0.5.231"` or `"v0.5.231"`)
/// into strict `MAJOR.MINOR.PATCH` ASCII digits without a leading `'v'`.
/// Rejects path segments, query/fragment characters, repeated `'v'` prefixes,
/// pre-release suffixes and strings longer than 32 bytes (`R2-2-006`).
pub(super) fn normalize_version(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    let body = trimmed.strip_prefix('v').unwrap_or(trimmed);
    if body.is_empty() || body.len() > 32 {
        return Err(format!("Ungueltige Versionsangabe: {raw:?}"));
    }
    let mut parts = body.split('.');
    let (Some(major), Some(minor), Some(patch), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(format!("Ungueltige Versionsangabe: {raw:?}"));
    };
    for part in [major, minor, patch] {
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return Err(format!("Ungueltige Versionsangabe: {raw:?}"));
        }
        part.parse::<u64>()
            .map_err(|_| format!("Ungueltige Versionsangabe: {raw:?}"))?;
    }
    Ok(format!("{major}.{minor}.{patch}"))
}

pub(super) fn parse_ver(s: &str) -> (u64, u64, u64) {
    let mut it = s.trim().trim_start_matches('v').split('.');
    let mut next = || -> u64 {
        it.next()
            .and_then(|x| x.trim().parse::<u64>().ok())
            .unwrap_or(0)
    };
    (next(), next(), next())
}

/// True if released `candidate` is strictly newer than `current` (semver-ish).
/// Lets the UI tell apart "newer release -> offer as an update" from "older
/// release -> offer as a rollback".
pub fn is_newer(candidate: &str, current: &str) -> bool {
    parse_ver(candidate) > parse_ver(current)
}
