//! Lexical path splitting, component comparison and glob overlap matching for
//! project folder protection (platform-neutral, zero OS/fs calls).
use super::AccessReach;
use globset::GlobBuilder;

/// Parsed lexical root + path segments (OS-free: Unix, Windows drive, UNC
/// `\\server\share`, verbatim `\\?\C:\`, `\\?\UNC\server\share`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LexicalPath {
    /// Canonical root tag: `"/"`, `"drive:c"`, or `"unc:server/share"`.
    pub root: String,
    pub segments: Vec<String>,
}

pub fn split_absolute_lexical(raw: &str) -> Option<LexicalPath> {
    let mut text = raw.replace('\\', "/");
    let mut is_unc = false;
    if let Some(rest) = text
        .strip_prefix("//?/UNC/")
        .or_else(|| text.strip_prefix("//?/unc/"))
    {
        text = format!("//{rest}");
        is_unc = true;
    } else if let Some(rest) = text.strip_prefix("//?/") {
        text = rest.to_string();
    } else if text.starts_with("//./") || text.starts_with("/??/") {
        return None;
    } else if text.starts_with("//") && !text.starts_with("///") {
        is_unc = true;
    }

    if is_unc {
        let rest = text.trim_start_matches('/');
        let mut iter = rest.split('/').filter(|s| !s.is_empty());
        let server = iter.next()?.to_ascii_lowercase();
        let share = iter.next()?.to_ascii_lowercase();
        let segments = iter.filter(|s| *s != ".").map(String::from).collect();
        return Some(LexicalPath {
            root: format!("unc:{server}/{share}"),
            segments,
        });
    }

    let bytes = text.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        let after = &text[2..];
        if !after.is_empty() && !after.starts_with('/') {
            return None;
        }
        let drive = (bytes[0] as char).to_ascii_lowercase();
        let segments = after
            .split('/')
            .filter(|s| !s.is_empty() && *s != ".")
            .map(String::from)
            .collect();
        return Some(LexicalPath {
            root: format!("drive:{drive}"),
            segments,
        });
    }

    if text.starts_with('/') {
        let segments = text
            .split('/')
            .filter(|s| !s.is_empty() && *s != ".")
            .map(String::from)
            .collect();
        return Some(LexicalPath {
            root: "/".into(),
            segments,
        });
    }
    None
}

fn norm_segment(segment: &str, fold_case: bool) -> String {
    if fold_case {
        segment.trim_end_matches(['.', ' ']).to_lowercase()
    } else {
        segment.to_string()
    }
}

pub fn lexical_key(path: &str, fold_case: bool) -> Option<(String, Vec<String>)> {
    let parsed = split_absolute_lexical(path)?;
    let segments = parsed
        .segments
        .iter()
        .map(|s| norm_segment(s, fold_case))
        .collect();
    Some((parsed.root, segments))
}

/// Component-wise check: `inner` equals `outer` or lies beneath it.
pub fn lexical_within(inner: &str, outer: &str, fold_case: bool) -> bool {
    let (Some((ir, is)), Some((or, os))) = (
        lexical_key(inner, fold_case),
        lexical_key(outer, fold_case),
    ) else {
        return false;
    };
    ir == or && is.len() >= os.len() && is[..os.len()] == os[..]
}

/// Whether `target` overlaps `protected` according to `reach`.
pub fn lexical_overlaps(
    target: &str,
    protected: &str,
    reach: AccessReach,
    fold_case: bool,
) -> bool {
    match reach {
        AccessReach::Entry => lexical_within(target, protected, fold_case),
        AccessReach::Tree => {
            lexical_within(target, protected, fold_case)
                || lexical_within(protected, target, fold_case)
        }
    }
}

/// Whether an absolute glob `pattern` can match any concrete path inside
/// `protected` (or, for `AccessReach::Tree`, an ancestor of `protected`).
/// Handles fixed suffixes after wildcards such as `/arbeit/Creative*/src/a`.
pub fn glob_could_overlap(
    pattern: &str,
    protected: &str,
    reach: AccessReach,
    fold_case: bool,
) -> bool {
    let (Some(pat), Some(prot)) = (
        split_absolute_lexical(pattern),
        split_absolute_lexical(protected),
    ) else {
        return false;
    };
    if pat.root != prot.root {
        return false;
    }
    let pat_segs: Vec<String> = pat
        .segments
        .iter()
        .map(|s| norm_segment(s, fold_case))
        .collect();
    let prot_segs: Vec<String> = prot
        .segments
        .iter()
        .map(|s| norm_segment(s, fold_case))
        .collect();
    if pat_segs.iter().any(|s| s == "**") {
        let before: Vec<&str> = pat_segs
            .iter()
            .take_while(|s| s.as_str() != "**")
            .map(String::as_str)
            .collect();
        let cmp_len = before.len().min(prot_segs.len());
        return segments_match(&before[..cmp_len], &prot_segs[..cmp_len]);
    }
    if pat_segs.len() >= prot_segs.len() {
        let prefix: Vec<&str> = pat_segs[..prot_segs.len()]
            .iter()
            .map(String::as_str)
            .collect();
        return segments_match(&prefix, &prot_segs);
    }
    if reach == AccessReach::Tree {
        let pats: Vec<&str> = pat_segs.iter().map(String::as_str).collect();
        return segments_match(&pats, &prot_segs[..pat_segs.len()]);
    }
    false
}

fn segments_match(patterns: &[&str], literals: &[String]) -> bool {
    patterns.len() == literals.len()
        && patterns
            .iter()
            .zip(literals.iter())
            .all(|(pat, lit)| segment_matches(pat, lit))
}

fn segment_matches(pattern: &str, literal: &str) -> bool {
    if !has_glob_meta(pattern) {
        return pattern == literal;
    }
    let Ok(glob) = GlobBuilder::new(pattern).literal_separator(true).build() else {
        return true;
    };
    glob.compile_matcher().is_match(literal)
}

pub fn has_glob_meta(text: &str) -> bool {
    text.contains(['*', '?', '['])
}
