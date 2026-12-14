//! Strict structural and identity-bound verification of Claude Code hook
//! commands for `se project protect-status` (Tor 2 R2-12, R3-10).
use std::path::Path;

use crate::project::{fold_case, path_id};

/// Validates that a Claude Code hook handler runs the exact trusted
/// `hook_program` (matching interpreter + canonical executable identity;
/// bare `se` on `$PATH` or a same-basename binary at another location is
/// rejected so readiness never misreports an untrusted/stale binary).
pub(super) fn is_se_claude_handler(
    cmd: &str,
    shell_field: Option<&str>,
    trusted_program: &Path,
    expected: Option<&str>,
) -> bool {
    let trimmed = cmd.trim();
    if trimmed.is_empty() || trimmed.contains(['\0', '\n', '\r']) {
        return false;
    }
    if expected.is_some_and(|exp| trimmed == exp.trim()) {
        if cfg!(windows) {
            return shell_field.is_some_and(|s| s.eq_ignore_ascii_case("powershell"));
        }
        return shell_field.is_none()
            || shell_field
                .is_some_and(|s| s.eq_ignore_ascii_case("sh") || s.eq_ignore_ascii_case("bash"));
    }
    let extracted = if !cfg!(windows) {
        if let Some(rest) = trimmed.strip_prefix("[ -x ") {
            rest.split_once(" ] || exit 0; exec ")
                .and_then(|(q1, tail)| tail.strip_suffix(" hook claude").map(|q2| (q1, q2)))
                .filter(|(q1, q2)| q1 == q2)
                .and_then(|(q1, _)| unquote_sh_single(q1))
        } else {
            extract_plain_invocation(trimmed)
        }
    } else if let Some(rest) = trimmed.strip_prefix("if (Test-Path -LiteralPath ") {
        if !shell_field.is_some_and(|s| s.eq_ignore_ascii_case("powershell")) {
            return false;
        }
        rest.split_once(" -PathType Leaf) { & ")
            .and_then(|(q1, tail)| {
                tail.strip_suffix(" hook claude; exit $LASTEXITCODE } else { exit 0 }")
                    .map(|q2| (q1, q2))
            })
            .filter(|(q1, q2)| q1 == q2)
            .and_then(|(q1, _)| unquote_ps_single(q1))
    } else {
        extract_plain_invocation(trimmed)
    };
    let Some(prog_str) = extracted else {
        return false;
    };
    same_executable_identity(Path::new(&prog_str), trusted_program)
}

fn extract_plain_invocation(trimmed: &str) -> Option<String> {
    if trimmed
        .chars()
        .any(|c| matches!(c, ';' | '&' | '|' | '<' | '>' | '`' | '$'))
    {
        return None;
    }
    let tokens = split_plain_tokens(trimmed)?;
    let slice = match tokens.as_slice() {
        [prog, flag, rest @ ..]
            if cfg!(windows)
                && base_name_lower(prog).is_some_and(|b| b == "cmd" || b == "cmd.exe")
                && flag.eq_ignore_ascii_case("/c") =>
        {
            rest
        }
        other => other,
    };
    match slice {
        [prog, sub, host]
            if sub.eq_ignore_ascii_case("hook") && host.eq_ignore_ascii_case("claude") =>
        {
            Some(prog.clone())
        }
        _ => None,
    }
}

fn same_executable_identity(candidate: &Path, trusted: &Path) -> bool {
    if !candidate.is_absolute() || !trusted.is_absolute() {
        return false;
    }
    let Ok(cand_meta) = std::fs::metadata(candidate) else {
        return false;
    };
    let Ok(trust_meta) = std::fs::metadata(trusted) else {
        return false;
    };
    if !cand_meta.is_file() || !trust_meta.is_file() {
        return false;
    }
    let Ok(cand_canon) = std::fs::canonicalize(candidate) else {
        return false;
    };
    let Ok(trust_canon) = std::fs::canonicalize(trusted) else {
        return false;
    };
    let c = path_id::plain_path(&cand_canon)
        .to_string_lossy()
        .into_owned();
    let t = path_id::plain_path(&trust_canon)
        .to_string_lossy()
        .into_owned();
    if fold_case() {
        c.eq_ignore_ascii_case(&t)
    } else {
        c == t
    }
}

fn unquote_sh_single(q: &str) -> Option<String> {
    let inner = q.strip_prefix('\'')?.strip_suffix('\'')?;
    let mut out = String::new();
    let mut rest = inner;
    while let Some(idx) = rest.find('\'') {
        out.push_str(&rest[..idx]);
        rest = rest[idx..].strip_prefix("'\\''")?;
        out.push('\'');
    }
    out.push_str(rest);
    (!out.is_empty()).then_some(out)
}

fn unquote_ps_single(q: &str) -> Option<String> {
    let inner = q.strip_prefix('\'')?.strip_suffix('\'')?;
    let mut out = String::new();
    let mut chars = inner.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\'' && chars.next() != Some('\'') {
            return None;
        }
        out.push(c);
    }
    (!out.is_empty()).then_some(out)
}

fn split_plain_tokens(input: &str) -> Option<Vec<String>> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut in_tok = false;
    for ch in input.chars() {
        match quote {
            Some(q) if ch == q => quote = None,
            Some(_) => cur.push(ch),
            None if ch == '\'' || ch == '"' => {
                quote = Some(ch);
                in_tok = true;
            }
            None if ch.is_whitespace() => {
                if in_tok {
                    out.push(std::mem::take(&mut cur));
                    in_tok = false;
                }
            }
            None => {
                cur.push(ch);
                in_tok = true;
            }
        }
    }
    if quote.is_some() {
        return None;
    }
    if in_tok {
        out.push(cur);
    }
    (!out.is_empty()).then_some(out)
}

fn base_name_lower(prog: &str) -> Option<String> {
    let name = prog.rsplit(['/', '\\']).next().filter(|s| !s.is_empty())?;
    Some(name.to_ascii_lowercase())
}
