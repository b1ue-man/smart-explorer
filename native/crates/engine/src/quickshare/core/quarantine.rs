//! Platform-independent filename/path quarantine and URL safety checks for Quick Share.

use super::proto_sharing::{
    FILE_TYPE_ANDROID_APP, FILE_TYPE_AUDIO, FILE_TYPE_CONTACT_CARD, FILE_TYPE_DOCUMENT,
    FILE_TYPE_IMAGE, FILE_TYPE_UNKNOWN, FILE_TYPE_VIDEO,
};
use super::types::truncate_utf8_bytes;

pub const MAX_SEGMENT_BYTES: usize = 200;
pub const MAX_FOLDER_DEPTH: usize = 16;
pub const FALLBACK_FILENAME: &str = "attachment";

fn is_bidi_or_control(c: char) -> bool {
    let cp = c as u32;
    matches!(
        cp,
        0x0000..=0x001F
            | 0x007F..=0x009F
            | 0x061C
            | 0x200E
            | 0x200F
            | 0x202A..=0x202E
            | 0x2066..=0x2069
    )
}

fn is_forbidden_filename_char(c: char) -> bool {
    matches!(c, '/' | '\\' | '<' | '>' | ':' | '"' | '|' | '?' | '*')
}

/// Checks Windows reserved device names on the stem before the **first** dot
/// (e.g. `NUL.tar.gz`, `COM¹.txt`, `LPT³`).
pub fn is_windows_reserved_stem(name: &str) -> bool {
    let first_stem = name.split('.').next().unwrap_or("");
    let upper = first_stem.to_ascii_uppercase();
    if matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL") {
        return true;
    }
    if let Some(rest) = upper.strip_prefix("COM").or_else(|| upper.strip_prefix("LPT")) {
        let mut chars = rest.chars();
        if let (Some(ch), None) = (chars.next(), chars.next()) {
            return matches!(ch, '1'..='9' | '\u{00B9}' | '\u{00B2}' | '\u{00B3}');
        }
    }
    false
}

fn trim_edges(s: &str) -> String {
    s.trim_matches(|c: char| c.is_whitespace() || c == '.')
        .to_string()
}

fn truncate_preserving_ext(name: &str, max_bytes: usize) -> String {
    if name.len() <= max_bytes {
        return name.to_string();
    }
    if let Some(dot) = name.rfind('.') {
        let ext = &name[dot..];
        if dot > 0 && ext.len() <= 32 && ext.len() + 1 < max_bytes {
            let max_stem = max_bytes - ext.len();
            let (stem_cut, _) = truncate_utf8_bytes(&name[..dot], max_stem);
            let stem_clean = stem_cut.trim_end_matches(|c: char| c.is_whitespace() || c == '.');
            if !stem_clean.is_empty() {
                return format!("{stem_clean}{ext}");
            }
        }
    }
    let (cut, _) = truncate_utf8_bytes(name, max_bytes);
    cut.to_string()
}

/// Sanitizes a single leaf file or folder name (never splits into subpaths).
pub fn sanitize_leaf_name(raw: &str) -> String {
    let mut cleaned = String::with_capacity(raw.len());
    for c in raw.chars() {
        if is_bidi_or_control(c) {
            continue;
        }
        if is_forbidden_filename_char(c) {
            cleaned.push('_');
        } else {
            cleaned.push(c);
        }
    }
    let mut name = trim_edges(&cleaned);
    if name.is_empty() || name == "." || name == ".." {
        return FALLBACK_FILENAME.to_string();
    }
    if is_windows_reserved_stem(&name) {
        name = format!("_{name}");
    }
    name = truncate_preserving_ext(&name, MAX_SEGMENT_BYTES);
    name = trim_edges(&name);
    if name.is_empty() || name == "." || name == ".." {
        return FALLBACK_FILENAME.to_string();
    }
    if is_windows_reserved_stem(&name) {
        name = truncate_preserving_ext(&format!("_{name}"), MAX_SEGMENT_BYTES);
        name = trim_edges(&name);
    }
    if name.is_empty() {
        FALLBACK_FILENAME.to_string()
    } else {
        name
    }
}

/// Validates and sanitizes an optional `FileMetadata.parent_folder` into safe
/// relative subdirectory segments (rejects traversal `..`, drive prefixes, and depth > 16).
pub fn sanitize_parent_folder(raw: &str) -> Result<Vec<String>, String> {
    if raw.contains('\0') {
        return Err("parent_folder enthält NUL-Zeichen".into());
    }
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    if trimmed.starts_with("\\\\") || trimmed.starts_with("//") {
        return Err("UNC-Präfix in parent_folder abgelehnt".into());
    }
    let mut segments = Vec::new();
    for raw_seg in trimmed.split(['/', '\\']) {
        let seg = raw_seg.trim();
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            return Err("Pfad-Traversal (`..`) in parent_folder abgelehnt".into());
        }
        // Reject Windows drive prefix like "C:" or "C:foo"
        let bytes = seg.as_bytes();
        if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            return Err("Laufwerkspräfix in parent_folder abgelehnt".into());
        }
        if segments.len() >= MAX_FOLDER_DEPTH {
            return Err(format!(
                "Ordnerverschachtelung überschreitet Limit ({MAX_FOLDER_DEPTH})"
            ));
        }
        segments.push(sanitize_leaf_name(seg));
    }
    Ok(segments)
}

/// Builds a collision-free candidate filename while preserving the `200`-byte segment limit.
pub fn collision_candidate_name(sanitized: &str, attempt: u32, random_suffix: u32) -> String {
    if attempt == 0 {
        return sanitized.to_string();
    }
    let suffix = if attempt < 1000 {
        format!(" ({attempt})")
    } else {
        format!("-{random_suffix:08x}")
    };
    if let Some(dot) = sanitized.rfind('.') {
        let ext = &sanitized[dot..];
        if dot > 0 && ext.len() <= 32 && ext.len() + suffix.len() + 1 < MAX_SEGMENT_BYTES {
            let max_stem = MAX_SEGMENT_BYTES - ext.len() - suffix.len();
            let (stem, _) = truncate_utf8_bytes(&sanitized[..dot], max_stem);
            let stem = stem.trim_end_matches(|c: char| c.is_whitespace() || c == '.');
            let stem = if stem.is_empty() { FALLBACK_FILENAME } else { stem };
            return format!("{stem}{suffix}{ext}");
        }
    }
    let max_base = MAX_SEGMENT_BYTES.saturating_sub(suffix.len());
    let (base, _) = truncate_utf8_bytes(sanitized, max_base);
    format!("{base}{suffix}")
}

/// Strict `http://` / `https://` allowlist for the UI "Öffnen" action on received URLs.
/// Rejects `file://`, `ms-*`, `javascript:`, UNC paths, whitespace, and control chars.
pub fn validate_safe_http_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 8192 {
        return None;
    }
    if trimmed
        .chars()
        .any(|c| c.is_whitespace() || is_bidi_or_control(c))
    {
        return None;
    }
    let rest = if trimmed.len() >= 8 && trimmed[..8].eq_ignore_ascii_case("https://") {
        &trimmed[8..]
    } else if trimmed.len() >= 7 && trimmed[..7].eq_ignore_ascii_case("http://") {
        &trimmed[7..]
    } else {
        return None;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host_port = authority.rsplit('@').next().unwrap_or("");
    let host = if host_port.starts_with('[') {
        host_port.split(']').next().unwrap_or("").trim_start_matches('[')
    } else {
        host_port.split(':').next().unwrap_or("")
    };
    if host.is_empty() || host.starts_with('.') {
        return None;
    }
    Some(trimmed.to_string())
}

/// Infers Quick Share `FileMetadata::Type` and MIME type from a filename extension.
pub fn guess_file_type_and_mime(name: &str) -> (i32, &'static str) {
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "jpg" | "jpeg" => (FILE_TYPE_IMAGE, "image/jpeg"),
        "png" => (FILE_TYPE_IMAGE, "image/png"),
        "webp" => (FILE_TYPE_IMAGE, "image/webp"),
        "gif" => (FILE_TYPE_IMAGE, "image/gif"),
        "bmp" => (FILE_TYPE_IMAGE, "image/bmp"),
        "heic" | "heif" => (FILE_TYPE_IMAGE, "image/heic"),
        "mp4" | "m4v" => (FILE_TYPE_VIDEO, "video/mp4"),
        "mkv" => (FILE_TYPE_VIDEO, "video/x-matroska"),
        "webm" => (FILE_TYPE_VIDEO, "video/webm"),
        "mov" => (FILE_TYPE_VIDEO, "video/quicktime"),
        "mp3" => (FILE_TYPE_AUDIO, "audio/mpeg"),
        "wav" => (FILE_TYPE_AUDIO, "audio/wav"),
        "flac" => (FILE_TYPE_AUDIO, "audio/flac"),
        "ogg" | "opus" => (FILE_TYPE_AUDIO, "audio/ogg"),
        "m4a" => (FILE_TYPE_AUDIO, "audio/mp4"),
        "pdf" => (FILE_TYPE_DOCUMENT, "application/pdf"),
        "txt" | "md" | "log" => (FILE_TYPE_DOCUMENT, "text/plain"),
        "json" => (FILE_TYPE_DOCUMENT, "application/json"),
        "csv" => (FILE_TYPE_DOCUMENT, "text/csv"),
        "docx" => (
            FILE_TYPE_DOCUMENT,
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        ),
        "xlsx" => (
            FILE_TYPE_DOCUMENT,
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        ),
        "apk" => (FILE_TYPE_ANDROID_APP, "application/vnd.android.package-archive"),
        "vcf" => (FILE_TYPE_CONTACT_CARD, "text/vcard"),
        _ => (FILE_TYPE_UNKNOWN, "application/octet-stream"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quickshare_quarantine_filenames_bidi_reserved_folders_and_urls() {
        // BiDi override & C1 controls stripped
        assert_eq!(
            sanitize_leaf_name("invoice\u{202E}gpj.exe\u{0085}"),
            "invoicegpj.exe"
        );
        // Single leaf segment: slashes become underscores, no subpath created
        assert_eq!(sanitize_leaf_name("../../evil/name.txt"), "_.._evil_name.txt");
        // Windows reserved names checked before FIRST dot including superscripts
        assert_eq!(sanitize_leaf_name("NUL.tar.gz"), "_NUL.tar.gz");
        assert_eq!(sanitize_leaf_name("con.txt"), "_con.txt");
        assert_eq!(sanitize_leaf_name("COM\u{00B9}.log"), "_COM\u{00B9}.log");
        assert_eq!(sanitize_leaf_name("lpt\u{00B3}"), "_lpt\u{00B3}");
        // Empty / dot-only fallback
        assert_eq!(sanitize_leaf_name("...   "), FALLBACK_FILENAME);
        assert_eq!(sanitize_leaf_name("\u{202E}"), FALLBACK_FILENAME);
        // Extension-preserving truncation <= 200 bytes + re-trim
        let long = format!("{}.pdf", "ä".repeat(120));
        let cut = sanitize_leaf_name(&long);
        assert!(cut.len() <= MAX_SEGMENT_BYTES);
        assert!(cut.ends_with(".pdf"));

        // parent_folder guards
        assert_eq!(
            sanitize_parent_folder("Urlaub/Tag 1\\Fotos").unwrap(),
            vec!["Urlaub", "Tag 1", "Fotos"]
        );
        assert!(sanitize_parent_folder("../secret").is_err());
        assert!(sanitize_parent_folder("C:/Windows/System32").is_err());
        assert!(sanitize_parent_folder(r"\\server\share").is_err());
        let deep = (0..17).map(|i| format!("d{i}")).collect::<Vec<_>>().join("/");
        assert!(sanitize_parent_folder(&deep).is_err());

        // URL strict allowlist
        assert_eq!(
            validate_safe_http_url("  https://example.com/a?b=1  ").as_deref(),
            Some("https://example.com/a?b=1")
        );
        assert!(validate_safe_http_url("http://192.168.1.5:8080/test").is_some());
        assert!(validate_safe_http_url("file:///etc/passwd").is_none());
        assert!(validate_safe_http_url("ms-msdt:/id").is_none());
        assert!(validate_safe_http_url(r"\\evil\share\run.exe").is_none());
        assert!(validate_safe_http_url("https://").is_none());
        assert!(validate_safe_http_url("https://example.com/a b").is_none());
    }
}
