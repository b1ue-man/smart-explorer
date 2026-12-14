//! Shell tokenizer and quote-context word reader for `shell_scan_parse.rs`
//! (OS-free, strictly budget-bounded, Tor 2 T2-08).
use super::{ScanBudget, ShellDialect};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct WordPart {
    pub text: String,
    pub expandable: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Tok {
    Word {
        parts: Vec<WordPart>,
        has_sub: bool,
        subs: Vec<String>,
    },
    And,
    Or,
    Seq,
    LParen,
    RParen,
    Redir {
        is_write: bool,
    },
}

pub(super) fn tokenize(
    input: &str,
    dialect: ShellDialect,
    budget: &mut ScanBudget,
) -> Result<Vec<Tok>, String> {
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    let mut out = Vec::new();
    let mut push = |tok: Tok| -> Result<(), String> {
        budget.charge_tokens(1)?;
        out.push(tok);
        Ok(())
    };

    while i < chars.len() {
        let c = chars[i];
        match c {
            ' ' | '\t' | '\r' => {
                i += 1;
                continue;
            }
            '\n' | ';' | '{' | '}' => {
                push(Tok::Seq)?;
                i += 1;
                continue;
            }
            '#' if dialect != ShellDialect::Cmd => {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
                continue;
            }
            '(' => {
                push(Tok::LParen)?;
                i += 1;
                continue;
            }
            ')' => {
                push(Tok::RParen)?;
                i += 1;
                continue;
            }
            '&' => {
                if chars.get(i + 1) == Some(&'&') {
                    push(Tok::And)?;
                    i += 2;
                } else if chars.get(i + 1) == Some(&'>') {
                    push(Tok::Redir { is_write: true })?;
                    i += if chars.get(i + 2) == Some(&'>') { 3 } else { 2 };
                } else {
                    push(Tok::Seq)?;
                    i += 1;
                }
                continue;
            }
            '|' => {
                if chars.get(i + 1) == Some(&'|') {
                    push(Tok::Or)?;
                    i += 2;
                } else {
                    push(Tok::Seq)?;
                    i += 1;
                }
                continue;
            }
            '>' | '<' => {
                let is_write = c == '>' || chars.get(i + 1) == Some(&'>');
                i += if matches!(chars.get(i + 1), Some('>' | '&')) {
                    2
                } else {
                    1
                };
                push(Tok::Redir { is_write })?;
                continue;
            }
            d if d.is_ascii_digit() && matches!(chars.get(i + 1), Some('>' | '<')) => {
                let is_write = chars[i + 1] == '>' || chars.get(i + 2) == Some(&'>');
                i += if matches!(chars.get(i + 2), Some('>' | '&')) {
                    3
                } else {
                    2
                };
                push(Tok::Redir { is_write })?;
                continue;
            }
            _ => {}
        }

        let (parts, has_sub, subs) = read_word(&chars, &mut i, dialect)?;
        push(Tok::Word {
            parts,
            has_sub,
            subs,
        })?;
    }
    Ok(out)
}

fn push_part(parts: &mut Vec<WordPart>, ch: char, expandable: bool) {
    if let Some(last) = parts.last_mut() {
        if last.expandable == expandable {
            last.text.push(ch);
            return;
        }
    }
    parts.push(WordPart {
        text: ch.to_string(),
        expandable,
    });
}

fn push_str_part(parts: &mut Vec<WordPart>, s: &str, expandable: bool) {
    if s.is_empty() {
        return;
    }
    if let Some(last) = parts.last_mut() {
        if last.expandable == expandable {
            last.text.push_str(s);
            return;
        }
    }
    parts.push(WordPart {
        text: s.to_string(),
        expandable,
    });
}

fn read_dollar_sub(chars: &[char], i: &mut usize) -> Result<String, String> {
    *i += 2;
    let mut inner = String::new();
    let mut depth = 1usize;
    let mut in_single = false;
    let mut in_double = false;
    while *i < chars.len() && depth > 0 {
        let ch = chars[*i];
        if !in_single && !in_double {
            if ch == '(' {
                depth += 1;
            } else if ch == ')' {
                depth -= 1;
                if depth == 0 {
                    *i += 1;
                    return Ok(inner);
                }
            }
        }
        if ch == '\'' && !in_double {
            in_single = !in_single;
        } else if ch == '"' && !in_single {
            in_double = !in_double;
        }
        inner.push(ch);
        *i += 1;
    }
    Err("Nicht geschlossene Befehls-Substitution `$(...)` im Shell-Befehl.".into())
}

fn read_backtick_sub(chars: &[char], i: &mut usize) -> Result<String, String> {
    *i += 1;
    let mut inner = String::new();
    while *i < chars.len() {
        let ch = chars[*i];
        *i += 1;
        if ch == '`' {
            return Ok(inner);
        }
        if ch == '\\' && *i < chars.len() {
            inner.push(chars[*i]);
            *i += 1;
            continue;
        }
        inner.push(ch);
    }
    Err("Nicht geschlossene Backtick-Substitution im Shell-Befehl.".into())
}

fn read_word(
    chars: &[char],
    i: &mut usize,
    dialect: ShellDialect,
) -> Result<(Vec<WordPart>, bool, Vec<String>), String> {
    let mut parts = Vec::new();
    let mut has_sub = false;
    let mut subs = Vec::new();
    while *i < chars.len() {
        let c = chars[*i];
        if matches!(
            c,
            ' ' | '\t' | '\r' | '\n' | ';' | '|' | '&' | '(' | ')' | '>' | '<'
        ) {
            break;
        }
        match c {
            '\'' if dialect != ShellDialect::Cmd => {
                *i += 1;
                let mut closed = false;
                while *i < chars.len() {
                    if chars[*i] == '\'' {
                        if dialect == ShellDialect::PowerShell && chars.get(*i + 1) == Some(&'\'') {
                            push_part(&mut parts, '\'', false);
                            *i += 2;
                            continue;
                        }
                        *i += 1;
                        closed = true;
                        break;
                    }
                    push_part(&mut parts, chars[*i], false);
                    *i += 1;
                }
                if !closed {
                    return Err(
                        "Nicht geschlossene einfache Anführungszeichen im Shell-Befehl.".into(),
                    );
                }
            }
            '"' => {
                *i += 1;
                let mut closed = false;
                while *i < chars.len() {
                    let ch = chars[*i];
                    if ch == '"' {
                        *i += 1;
                        closed = true;
                        break;
                    }
                    if ch == '\\' && dialect == ShellDialect::Posix && *i + 1 < chars.len() {
                        let next = chars[*i + 1];
                        if matches!(next, '"' | '\\' | '$' | '`' | '\n') {
                            push_part(&mut parts, next, false);
                            *i += 2;
                            continue;
                        }
                    }
                    if ch == '`' && dialect == ShellDialect::PowerShell && *i + 1 < chars.len() {
                        push_part(&mut parts, chars[*i + 1], false);
                        *i += 2;
                        continue;
                    }
                    if ch == '$' && chars.get(*i + 1) == Some(&'(') && dialect != ShellDialect::Cmd
                    {
                        has_sub = true;
                        let inner = read_dollar_sub(chars, i)?;
                        push_str_part(&mut parts, &format!("$({inner})"), false);
                        subs.push(inner);
                        continue;
                    }
                    if ch == '`' && dialect == ShellDialect::Posix {
                        has_sub = true;
                        let inner = read_backtick_sub(chars, i)?;
                        push_str_part(&mut parts, &format!("`{inner}`"), false);
                        subs.push(inner);
                        continue;
                    }
                    push_part(&mut parts, ch, true);
                    *i += 1;
                }
                if !closed {
                    return Err(
                        "Nicht geschlossene doppelte Anführungszeichen im Shell-Befehl.".into(),
                    );
                }
            }
            '\\' if dialect == ShellDialect::Posix => {
                if *i + 1 < chars.len() {
                    push_part(&mut parts, chars[*i + 1], false);
                    *i += 2;
                } else {
                    *i += 1;
                }
            }
            '`' if dialect == ShellDialect::PowerShell => {
                if *i + 1 < chars.len() {
                    push_part(&mut parts, chars[*i + 1], false);
                    *i += 2;
                } else {
                    *i += 1;
                }
            }
            '^' if dialect == ShellDialect::Cmd => {
                if *i + 1 < chars.len() {
                    push_part(&mut parts, chars[*i + 1], false);
                    *i += 2;
                } else {
                    *i += 1;
                }
            }
            '$' if chars.get(*i + 1) == Some(&'(') && dialect != ShellDialect::Cmd => {
                has_sub = true;
                let inner = read_dollar_sub(chars, i)?;
                push_str_part(&mut parts, &format!("$({inner})"), false);
                subs.push(inner);
            }
            '`' if dialect == ShellDialect::Posix => {
                has_sub = true;
                let inner = read_backtick_sub(chars, i)?;
                push_str_part(&mut parts, &format!("`{inner}`"), false);
                subs.push(inner);
            }
            _ => {
                push_part(&mut parts, c, true);
                *i += 1;
            }
        }
    }
    Ok((parts, has_sub, subs))
}
