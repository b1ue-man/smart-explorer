//! Shell tokenizer, quoting, variable expansion and command-sequence splitting
//! for `shell_scan.rs`. Platform-neutral (zero OS/fs calls) and strictly
//! budget-bounded so oversized or opaque inputs fail closed.
use std::collections::BTreeMap;

pub const MAX_TOKENS: usize = 512;
pub const MAX_COMMANDS: usize = 64;
pub const MAX_DIRS: usize = 16;
pub const MAX_VARS: usize = 64;
pub const MAX_NESTING: usize = 4;

/// Shell syntax dialect passed explicitly as data (never guessed via `cfg!`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellDialect {
    Posix,
    PowerShell,
    Cmd,
}

/// Control-flow separator connecting one simple command to the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Separator {
    /// Start of command stream or start of a group.
    Start,
    /// `&&` (runs only when previous succeeded).
    And,
    /// `||` (runs only when previous failed).
    Or,
    /// `;`, `\n`, `|`, `&` (runs regardless of previous exit status).
    Seq,
}

/// One redirection attached to a simple command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Redir {
    pub is_write: bool,
    pub target: String,
}

/// One parsed simple command with its control-flow relation and nesting markers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SimpleCmd {
    pub sep: Separator,
    /// How many `(` subshell scopes opened immediately before this command.
    pub open_subshells: usize,
    /// How many `)` subshell scopes closed immediately after this command.
    pub close_subshells: usize,
    pub assignments: Vec<(String, String)>,
    pub words: Vec<String>,
    pub redirs: Vec<Redir>,
    /// Unexpanded raw words (for detecting dynamic substitutions like `$(...)`).
    pub has_dynamic_sub: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Tok {
    Word { text: String, has_sub: bool },
    And,
    Or,
    Seq,
    LParen,
    RParen,
    Redir { is_write: bool },
}

pub(super) fn parse_commands(
    input: &str,
    dialect: ShellDialect,
    initial_vars: &BTreeMap<String, String>,
) -> Result<Vec<SimpleCmd>, String> {
    let tokens = tokenize(input, dialect)?;
    build_commands(tokens, dialect, initial_vars)
}

fn tokenize(input: &str, dialect: ShellDialect) -> Result<Vec<Tok>, String> {
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    let mut out = Vec::new();
    let push = |out: &mut Vec<Tok>, tok: Tok| -> Result<(), String> {
        if out.len() >= MAX_TOKENS {
            return Err("Shell-Befehl überschreitet das Analysebudget (zu viele Tokens).".into());
        }
        out.push(tok);
        Ok(())
    };

    while i < chars.len() {
        let c = chars[i];
        match c {
            ' ' | '\t' | '\r' => { i += 1; continue; }
            '\n' | ';' | '{' | '}' => { push(&mut out, Tok::Seq)?; i += 1; continue; }
            '#' if dialect != ShellDialect::Cmd => {
                while i < chars.len() && chars[i] != '\n' { i += 1; }
                continue;
            }
            '(' => { push(&mut out, Tok::LParen)?; i += 1; continue; }
            ')' => { push(&mut out, Tok::RParen)?; i += 1; continue; }
            '&' => {
                if chars.get(i + 1) == Some(&'&') {
                    push(&mut out, Tok::And)?; i += 2;
                } else if chars.get(i + 1) == Some(&'>') {
                    push(&mut out, Tok::Redir { is_write: true })?;
                    i += if chars.get(i + 2) == Some(&'>') { 3 } else { 2 };
                } else {
                    push(&mut out, Tok::Seq)?; i += 1;
                }
                continue;
            }
            '|' => {
                if chars.get(i + 1) == Some(&'|') { push(&mut out, Tok::Or)?; i += 2; }
                else { push(&mut out, Tok::Seq)?; i += 1; }
                continue;
            }
            '>' | '<' => {
                let is_write = c == '>' || chars.get(i + 1) == Some(&'>');
                i += if matches!(chars.get(i + 1), Some('>' | '&')) { 2 } else { 1 };
                push(&mut out, Tok::Redir { is_write })?;
                continue;
            }
            d if d.is_ascii_digit() && matches!(chars.get(i + 1), Some('>' | '<')) => {
                let is_write = chars[i + 1] == '>' || chars.get(i + 2) == Some(&'>');
                i += if matches!(chars.get(i + 2), Some('>' | '&')) { 3 } else { 2 };
                push(&mut out, Tok::Redir { is_write })?;
                continue;
            }
            _ => {}
        }

        // Read one word (merging adjacent quotes like `Creative''ToolsHub`).
        let (word, has_sub) = read_word(&chars, &mut i, dialect)?;
        push(&mut out, Tok::Word { text: word, has_sub })?;
    }
    Ok(out)
}

fn read_word(chars: &[char], i: &mut usize, dialect: ShellDialect) -> Result<(String, bool), String> {
    let mut buf = String::new();
    let mut has_sub = false;
    while *i < chars.len() {
        let c = chars[*i];
        if matches!(c, ' ' | '\t' | '\r' | '\n' | ';' | '|' | '&' | '(' | ')' | '>' | '<') {
            break;
        }
        match c {
            '\'' => {
                *i += 1;
                while *i < chars.len() {
                    if chars[*i] == '\'' {
                        if dialect == ShellDialect::PowerShell && chars.get(*i + 1) == Some(&'\'') {
                            buf.push('\'');
                            *i += 2;
                            continue;
                        }
                        *i += 1;
                        break;
                    }
                    buf.push(chars[*i]);
                    *i += 1;
                }
            }
            '"' => {
                *i += 1;
                while *i < chars.len() {
                    let ch = chars[*i];
                    if ch == '"' {
                        *i += 1;
                        break;
                    }
                    if ch == '\\' && dialect == ShellDialect::Posix && *i + 1 < chars.len() {
                        let next = chars[*i + 1];
                        if matches!(next, '"' | '\\' | '$' | '`' | '\n') {
                            buf.push(next);
                            *i += 2;
                            continue;
                        }
                    }
                    if ch == '`' && dialect == ShellDialect::PowerShell && *i + 1 < chars.len() {
                        buf.push(chars[*i + 1]);
                        *i += 2;
                        continue;
                    }
                    if (ch == '$' && chars.get(*i + 1) == Some(&'('))
                        || (ch == '`' && dialect == ShellDialect::Posix)
                    {
                        has_sub = true;
                    }
                    buf.push(ch);
                    *i += 1;
                }
            }
            '\\' if dialect == ShellDialect::Posix => {
                if *i + 1 < chars.len() {
                    buf.push(chars[*i + 1]);
                    *i += 2;
                } else {
                    *i += 1;
                }
            }
            '`' if dialect == ShellDialect::PowerShell => {
                if *i + 1 < chars.len() {
                    buf.push(chars[*i + 1]);
                    *i += 2;
                } else {
                    *i += 1;
                }
            }
            '^' if dialect == ShellDialect::Cmd => {
                if *i + 1 < chars.len() {
                    buf.push(chars[*i + 1]);
                    *i += 2;
                } else {
                    *i += 1;
                }
            }
            '$' if chars.get(*i + 1) == Some(&'(') => {
                has_sub = true;
                buf.push('$');
                buf.push('(');
                *i += 2;
                let mut depth = 1usize;
                while *i < chars.len() && depth > 0 {
                    let ch = chars[*i];
                    if ch == '(' {
                        depth += 1;
                    } else if ch == ')' {
                        depth -= 1;
                    }
                    buf.push(ch);
                    *i += 1;
                }
            }
            '`' if dialect == ShellDialect::Posix => {
                has_sub = true;
                buf.push('`');
                *i += 1;
                while *i < chars.len() {
                    let ch = chars[*i];
                    buf.push(ch);
                    *i += 1;
                    if ch == '`' {
                        break;
                    }
                }
            }
            _ => {
                buf.push(c);
                *i += 1;
            }
        }
    }
    Ok((buf, has_sub))
}

struct CmdBuilder {
    commands: Vec<SimpleCmd>,
    vars: BTreeMap<String, String>,
    cur_sep: Separator,
    open_subshells: usize,
    words: Vec<String>,
    assignments: Vec<(String, String)>,
    redirs: Vec<Redir>,
    has_sub: bool,
    pending_redir: Option<bool>,
}

impl CmdBuilder {
    fn flush(&mut self, close_subshells: usize) -> Result<(), String> {
        if self.words.is_empty() && self.assignments.is_empty() && self.redirs.is_empty() {
            if close_subshells > 0 {
                if let Some(last) = self.commands.last_mut() {
                    last.close_subshells += close_subshells;
                }
            }
            return Ok(());
        }
        if self.commands.len() >= MAX_COMMANDS {
            return Err("Shell-Befehl überschreitet das Analysebudget (zu viele Befehle).".into());
        }
        self.commands.push(SimpleCmd {
            sep: self.cur_sep,
            open_subshells: std::mem::take(&mut self.open_subshells),
            close_subshells,
            assignments: std::mem::take(&mut self.assignments),
            words: std::mem::take(&mut self.words),
            redirs: std::mem::take(&mut self.redirs),
            has_dynamic_sub: std::mem::take(&mut self.has_sub),
        });
        Ok(())
    }
}

fn build_commands(
    tokens: Vec<Tok>,
    dialect: ShellDialect,
    initial_vars: &BTreeMap<String, String>,
) -> Result<Vec<SimpleCmd>, String> {
    let mut b = CmdBuilder {
        commands: Vec::new(),
        vars: initial_vars.clone(),
        cur_sep: Separator::Start,
        open_subshells: 0,
        words: Vec::new(),
        assignments: Vec::new(),
        redirs: Vec::new(),
        has_sub: false,
        pending_redir: None,
    };
    for tok in tokens {
        match tok {
            Tok::LParen => {
                b.flush(0)?;
                b.open_subshells += 1;
            }
            Tok::RParen => b.flush(1)?,
            Tok::And => {
                b.flush(0)?;
                b.cur_sep = Separator::And;
                b.pending_redir = None;
            }
            Tok::Or => {
                b.flush(0)?;
                b.cur_sep = Separator::Or;
                b.pending_redir = None;
            }
            Tok::Seq => {
                b.flush(0)?;
                b.cur_sep = Separator::Seq;
                b.pending_redir = None;
            }
            Tok::Redir { is_write } => b.pending_redir = Some(is_write),
            Tok::Word { text, has_sub } => {
                b.has_sub |= has_sub;
                let expanded = expand_vars(&text, dialect, &b.vars);
                if let Some(is_write) = b.pending_redir.take() {
                    b.redirs.push(Redir {
                        is_write,
                        target: expanded,
                    });
                    continue;
                }
                if b.words.is_empty() {
                    if let Some((k, v)) = parse_assignment(&expanded, dialect) {
                        record_var(&mut b.vars, &k, &v)?;
                        b.assignments.push((k, v));
                        continue;
                    }
                }
                if b.words.len() == 1
                    && (b.words[0].eq_ignore_ascii_case("export")
                        || (dialect == ShellDialect::Cmd
                            && b.words[0].eq_ignore_ascii_case("set")))
                {
                    if let Some((k, v)) = parse_assignment(&expanded, dialect) {
                        record_var(&mut b.vars, &k, &v)?;
                        b.assignments.push((k, v));
                    }
                }
                b.words.push(expanded);
            }
        }
    }
    b.flush(0)?;
    Ok(b.commands)
}

fn record_var(vars: &mut BTreeMap<String, String>, k: &str, v: &str) -> Result<(), String> {
    if !vars.contains_key(k) && vars.len() >= MAX_VARS {
        return Err("Shell-Befehl überschreitet das Variablen-Analysebudget.".into());
    }
    vars.insert(k.to_string(), v.to_string());
    Ok(())
}

fn parse_assignment(word: &str, dialect: ShellDialect) -> Option<(String, String)> {
    let (lhs, rhs) = word.split_once('=')?;
    let name = if dialect == ShellDialect::PowerShell {
        lhs.strip_prefix("$env:")
            .or_else(|| lhs.strip_prefix('$'))
            .unwrap_or(lhs)
    } else {
        lhs
    };
    if !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && !name.as_bytes()[0].is_ascii_digit()
    {
        Some((name.to_string(), rhs.to_string()))
    } else {
        None
    }
}

pub(super) fn expand_vars(text: &str, dialect: ShellDialect, vars: &BTreeMap<String, String>) -> String {
    let mut out = String::with_capacity(text.len());
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        // `%VAR%` (cmd / Windows)
        if bytes[i] == b'%' {
            if let Some(end) = text[i + 1..].find('%') {
                let name = &text[i + 1..i + 1 + end];
                if let Some(val) = lookup_var(vars, name, true) {
                    out.push_str(val);
                    i += end + 2;
                    continue;
                }
            }
        }
        // `$env:VAR`, `${VAR}`, `$VAR`
        if bytes[i] == b'$' {
            if let Some(rest) = text[i..].strip_prefix("$env:").or_else(|| text[i..].strip_prefix("$ENV:")) {
                let len = ident_len(rest);
                if len > 0 {
                    if let Some(val) = lookup_var(vars, &rest[..len], true) {
                        out.push_str(val);
                        i += 5 + len;
                        continue;
                    }
                }
            } else if bytes.get(i + 1) == Some(&b'{') {
                if let Some(end) = text[i + 2..].find('}') {
                    let name = &text[i + 2..i + 2 + end];
                    if let Some(val) = lookup_var(vars, name, dialect != ShellDialect::Posix) {
                        out.push_str(val);
                        i += end + 3;
                        continue;
                    }
                }
            } else if i + 1 < bytes.len() {
                let len = ident_len(&text[i + 1..]);
                if len > 0 {
                    let name = &text[i + 1..i + 1 + len];
                    if let Some(val) = lookup_var(vars, name, dialect != ShellDialect::Posix) {
                        out.push_str(val);
                        i += 1 + len;
                        continue;
                    }
                }
            }
        }
        let ch = text[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn ident_len(text: &str) -> usize {
    text.bytes()
        .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
        .count()
}

fn lookup_var<'a>(vars: &'a BTreeMap<String, String>, name: &str, ignore_case: bool) -> Option<&'a str> {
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
