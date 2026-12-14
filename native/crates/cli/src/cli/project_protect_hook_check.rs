//! Strict structural verification of Claude Code hook commands for
//! `se project protect-status` (split out to avoid substring spoofing,
//! Tor 2 R2-12).

/// Validates that a Claude Code hook command is either the exact expected
/// handler or a structurally equivalent `se hook claude` wrapper/invocation
/// (rejecting spoofed substrings and injected metacharacters).
pub(super) fn is_se_claude_command(cmd: &str, expected: Option<&str>) -> bool {
    let trimmed = cmd.trim();
    if trimmed.is_empty() || trimmed.contains(['\0', '\n', '\r']) {
        return false;
    }
    if expected.is_some_and(|exp| trimmed == exp.trim()) {
        return true;
    }
    if let Some(rest) = trimmed.strip_prefix("[ -x ") {
        if let Some((q1, tail)) = rest.split_once(" ] || exit 0; exec ") {
            if let Some(q2) = tail.strip_suffix(" hook claude") {
                return q1 == q2 && unquote_sh_single(q1).is_some_and(|p| is_se_bin_name(&p));
            }
        }
    }
    if let Some(rest) = trimmed.strip_prefix("if (Test-Path -LiteralPath ") {
        if let Some((q1, tail)) = rest.split_once(" -PathType Leaf) { & ") {
            if let Some(q2) =
                tail.strip_suffix(" hook claude; exit $LASTEXITCODE } else { exit 0 }")
            {
                return q1 == q2 && unquote_ps_single(q1).is_some_and(|p| is_se_bin_name(&p));
            }
        }
    }
    if trimmed
        .chars()
        .any(|c| matches!(c, ';' | '&' | '|' | '<' | '>' | '`' | '$'))
    {
        return false;
    }
    let Some(tokens) = split_plain_tokens(trimmed) else {
        return false;
    };
    let slice = match tokens.as_slice() {
        [prog, flag, rest @ ..]
            if base_name_lower(prog).is_some_and(|b| b == "cmd" || b == "cmd.exe")
                && flag.eq_ignore_ascii_case("/c") =>
        {
            rest
        }
        other => other,
    };
    matches!(
        slice,
        [prog, sub, host]
            if is_se_bin_name(prog)
                && sub.eq_ignore_ascii_case("hook")
                && host.eq_ignore_ascii_case("claude")
    )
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

fn is_se_bin_name(prog: &str) -> bool {
    base_name_lower(prog).is_some_and(|b| b == "se" || b == "se.exe")
}
