//! Strict structural, interpreter-bound, and identity-bound verification of
//! Claude Code hook commands for `se project protect-status` (Tor 2 R2-12,
//! R3-10, R4-07).
use std::path::Path;

use crate::project::{fold_case, path_id};

/// Validates that a Claude Code hook handler runs the exact trusted
/// `hook_program` with a matching interpreter (`shell` field) and supported
/// invocation form (bare `se` on `$PATH`, another binary at a different path,
/// mismatched `shell`, or unsupported `cmd /c` wrappers are rejected).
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
    if !cfg!(windows) {
        if !is_unix_shell(shell_field) {
            return false;
        }
        if expected.is_some_and(|exp| trimmed == exp.trim()) {
            return same_executable_identity(trusted_program, trusted_program);
        }
        let extracted =
            extract_unix_template(trimmed).or_else(|| extract_plain_posix_invocation(trimmed));
        return extracted
            .is_some_and(|prog| same_executable_identity(Path::new(&prog), trusted_program));
    }

    // Windows: validate interpreter AND invocation syntax together (R4-07).
    if shell_field.is_some_and(|s| s.eq_ignore_ascii_case("powershell")) {
        if expected.is_some_and(|exp| trimmed == exp.trim()) {
            return same_executable_identity(trusted_program, trusted_program);
        }
        let extracted =
            extract_ps_template(trimmed).or_else(|| extract_ps_call_invocation(trimmed));
        return extracted
            .is_some_and(|prog| same_executable_identity(Path::new(&prog), trusted_program));
    }
    if is_unix_shell(shell_field) {
        let extracted =
            extract_unix_template(trimmed).or_else(|| extract_plain_posix_invocation(trimmed));
        return extracted
            .is_some_and(|prog| same_executable_identity(Path::new(&prog), trusted_program));
    }
    false
}

fn is_unix_shell(shell_field: Option<&str>) -> bool {
    match shell_field {
        None => true,
        Some(s) => s.eq_ignore_ascii_case("sh") || s.eq_ignore_ascii_case("bash"),
    }
}

fn extract_unix_template(trimmed: &str) -> Option<String> {
    let rest = trimmed.strip_prefix("[ -x ")?;
    rest.split_once(" ] || exit 0; exec ")
        .and_then(|(q1, tail)| tail.strip_suffix(" hook claude").map(|q2| (q1, q2)))
        .filter(|(q1, q2)| q1 == q2)
        .and_then(|(q1, _)| unquote_sh_single(q1))
}

fn extract_ps_template(trimmed: &str) -> Option<String> {
    let rest = trimmed.strip_prefix("if (Test-Path -LiteralPath ")?;
    rest.split_once(" -PathType Leaf) { & ")
        .and_then(|(q1, tail)| {
            tail.strip_suffix(" hook claude; exit $LASTEXITCODE } else { exit 0 }")
                .map(|q2| (q1, q2))
        })
        .filter(|(q1, q2)| q1 == q2)
        .and_then(|(q1, _)| unquote_ps_single(q1))
}

fn extract_plain_posix_invocation(trimmed: &str) -> Option<String> {
    if trimmed
        .chars()
        .any(|c| matches!(c, ';' | '&' | '|' | '<' | '>' | '`' | '$'))
    {
        return None;
    }
    let tokens = split_plain_tokens(trimmed)?;
    match tokens.as_slice() {
        [prog, sub, host]
            if sub.eq_ignore_ascii_case("hook") && host.eq_ignore_ascii_case("claude") =>
        {
            Some(prog.clone())
        }
        _ => None,
    }
}

fn extract_ps_call_invocation(trimmed: &str) -> Option<String> {
    if let Some(rest) = trimmed.strip_prefix("& ") {
        let rest = rest.trim_start();
        if let Some(tail) = rest.strip_suffix(" hook claude") {
            let tail = tail.trim_end();
            if let Some(unq) = unquote_ps_single(tail) {
                return Some(unq);
            }
            if !tail
                .chars()
                .any(|c| matches!(c, ';' | '&' | '|' | '<' | '>' | '`' | '$' | '\''))
            {
                let tokens = split_plain_tokens(tail)?;
                if let [prog] = tokens.as_slice() {
                    return Some(prog.clone());
                }
            }
        }
        return None;
    }
    // Unquoted direct executable path (PowerShell does NOT execute a bare quoted string without `&`).
    if trimmed
        .chars()
        .any(|c| matches!(c, ';' | '&' | '|' | '<' | '>' | '`' | '$' | '\'' | '"'))
    {
        return None;
    }
    let tokens = split_plain_tokens(trimmed)?;
    match tokens.as_slice() {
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
