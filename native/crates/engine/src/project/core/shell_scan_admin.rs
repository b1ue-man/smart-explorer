//! Variable expansion and central `se` administration classifier for the
//! platform-neutral shell analyzer (plan T1-10, T1-15, R2-F, R2-G).
use std::collections::BTreeMap;

use super::classify::{base_program, looks_path_like, strip_file_url};
use super::parse::{ScanBudget, ShellDialect, MAX_SCRIPT_BYTES, MAX_SCRIPT_TOKENS};

pub(super) fn expand_vars(
    text: &str,
    dialect: ShellDialect,
    env_vars: &BTreeMap<String, String>,
    ps_vars: &BTreeMap<String, String>,
    budget: &mut ScanBudget,
) -> Result<String, String> {
    let mut out = String::with_capacity(text.len().min(4096));
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if dialect == ShellDialect::Cmd && bytes[i] == b'%' {
            if let Some(end) = text[i + 1..].find('%') {
                let name = &text[i + 1..i + 1 + end];
                if let Some(val) = lookup_var(env_vars, name, true) {
                    budget.charge_expanded_bytes(val.len())?;
                    out.push_str(val);
                    i += end + 2;
                    continue;
                }
            }
        }
        if dialect != ShellDialect::Cmd && bytes[i] == b'$' {
            if dialect == ShellDialect::PowerShell {
                if let Some(rest) = text[i..]
                    .strip_prefix("$env:")
                    .or_else(|| text[i..].strip_prefix("$ENV:"))
                {
                    let len = ident_len(rest);
                    if len > 0 {
                        if let Some(val) = lookup_var(env_vars, &rest[..len], true) {
                            budget.charge_expanded_bytes(val.len())?;
                            out.push_str(val);
                            i += 5 + len;
                            continue;
                        }
                    }
                }
            }
            let (table, ignore_case) = if dialect == ShellDialect::PowerShell {
                (ps_vars, true)
            } else {
                (env_vars, false)
            };
            if bytes.get(i + 1) == Some(&b'{') {
                if let Some(end) = text[i + 2..].find('}') {
                    let name = &text[i + 2..i + 2 + end];
                    if let Some(val) = lookup_var(table, name, ignore_case) {
                        budget.charge_expanded_bytes(val.len())?;
                        out.push_str(val);
                        i += end + 3;
                        continue;
                    }
                }
            } else if i + 1 < bytes.len() {
                let len = ident_len(&text[i + 1..]);
                if len > 0 {
                    let name = &text[i + 1..i + 1 + len];
                    if let Some(val) = lookup_var(table, name, ignore_case) {
                        budget.charge_expanded_bytes(val.len())?;
                        out.push_str(val);
                        i += 1 + len;
                        continue;
                    }
                }
            }
        }
        let ch = text[i..].chars().next().unwrap();
        budget.charge_expanded_bytes(ch.len_utf8())?;
        out.push(ch);
        i += ch.len_utf8();
    }
    Ok(out)
}

fn ident_len(text: &str) -> usize {
    text.bytes()
        .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
        .count()
}

fn lookup_var<'a>(
    vars: &'a BTreeMap<String, String>,
    name: &str,
    ignore_case: bool,
) -> Option<&'a str> {
    if let Some(v) = vars.get(name) {
        return Some(v.as_str());
    }
    if ignore_case {
        for (k, v) in vars {
            if k.eq_ignore_ascii_case(name) {
                return Some(v.as_str());
            }
        }
    }
    None
}

/// Central `se` administration classifier shared by `se hook`, `mcp/shell_tool_guard.rs`
/// and `mcp/cli_tool.rs` (plan T1-15, R2-F).
pub fn se_admin_refusal(
    words: &[String],
    protection_active: bool,
    mcp_context: bool,
) -> Option<String> {
    for (at, word) in words.iter().enumerate() {
        if base_program(word) != "se" {
            continue;
        }
        let help = words[at + 1..].iter().any(|w| w == "--help" || w == "-h");
        let rest: Vec<&str> = words[at + 1..]
            .iter()
            .map(String::as_str)
            .filter(|w| !w.starts_with('-') || *w == "--help" || *w == "-h")
            .take(3)
            .collect();
        match rest.as_slice() {
            ["masks", "list" | "status" | "--help" | "-h", ..] | ["masks"] if help => {}
            ["masks", "list" | "status"] => {}
            ["masks", ..] if !help => {
                return Some(
                    "`se masks` is for the user at a terminal or in the desktop app; use the `masks` tool to list lists and add lists, entries and guarded folders".into(),
                );
            }
            ["elevated", ..] => {
                return Some(
                    "`se elevated` is an internal helper of se; give `elevated: true` to run a command with administrator or root rights".into(),
                );
            }
            ["hook", ..] => {
                return Some("`se hook` is the agent host's hook, not a command".into());
            }
            ["plugin", "uninstall" | "retire-installation", ..] => {
                return Some(
                    "removing the agent plugin is for the user; run `se plugin uninstall` in a terminal".into(),
                );
            }
            ["plugin", "install", ..] if protection_active => {
                return Some(
                    "changing agent plugin hooks while Smart Explorer project protection is active is for the user in a terminal".into(),
                );
            }
            ["project", "view-run", ..] if mcp_context || protection_active => {
                return Some("Use project view_ghost, then shell in the bound MCP session".into());
            }
            ["project", "protect", ..] if !help => {
                return Some(
                    "`se project protect` is restricted to the user at a terminal; agents cannot alter project folder protection".into(),
                );
            }
            ["project", "protect-system", "list" | "--help" | "-h", ..] => {}
            ["project", "protect-system", ..] if !help => {
                return Some(
                    "`se project protect-system` is restricted to the administrator at a terminal; agents cannot alter the system protection registry".into(),
                );
            }
            ["project", "leave", ..] if protection_active && !mcp_context && !help => {
                return Some(
                    "`se project leave` in a shell is blocked while Smart Explorer project protection is active; manage protected projects in a user terminal".into(),
                );
            }
            _ => {}
        }
    }
    None
}

/// Extracts quoted string literals from an embedded script (e.g.
/// `open('CreativeToolsHub/a','w')`) with an explicit fail-closed budget
/// instead of silent truncation (plan T1-10, Tor 2 T2-08).
pub fn extract_script_path_tokens(script: &str) -> Result<Vec<String>, String> {
    if script.len() > MAX_SCRIPT_BYTES {
        return Err(
            "Eingebettetes Skript überschreitet das Größenbudget für die statische Prüfung.".into(),
        );
    }
    let mut out = Vec::new();
    let mut total_literals = 0usize;
    let chars: Vec<char> = script.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if matches!(chars[i], '\'' | '"' | '`') {
            total_literals += 1;
            if total_literals > MAX_SCRIPT_TOKENS {
                return Err(
                    "Eingebettetes Skript überschreitet das Token-Analysebudget (zu viele Literale)."
                        .into(),
                );
            }
            let quote = chars[i];
            i += 1;
            let mut buf = String::new();
            while i < chars.len() && chars[i] != quote {
                if chars[i] == '\\' && i + 1 < chars.len() {
                    buf.push(chars[i + 1]);
                    i += 2;
                    continue;
                }
                buf.push(chars[i]);
                i += 1;
            }
            if i < chars.len() {
                i += 1;
            }
            let trimmed = buf.trim();
            if !trimmed.is_empty() && !trimmed.contains('\n') && looks_path_like(trimmed) {
                out.push(strip_file_url(trimmed));
            }
        } else {
            i += 1;
        }
    }
    Ok(out)
}
