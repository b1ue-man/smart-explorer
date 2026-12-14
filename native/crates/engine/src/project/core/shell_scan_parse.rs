//! Budgeted command-sequence builder and quote-preserving variable expansion
//! for `shell_scan.rs` (OS-free; tokenizer lives in `shell_scan_lex.rs`).
#[path = "shell_scan_lex.rs"]
mod lex;

use std::collections::BTreeMap;

pub(super) use super::admin::expand_vars;
use lex::{tokenize, Tok, WordPart};

pub const MAX_TOKENS: usize = 512;
pub const MAX_COMMANDS: usize = 64;
pub const MAX_DIRS: usize = 16;
pub const MAX_VARS: usize = 64;
pub const MAX_EXPANDED_BYTES: usize = 64 * 1024;
pub const MAX_NESTING: usize = 4;
pub const MAX_SCRIPT_BYTES: usize = 32 * 1024;
pub const MAX_SCRIPT_TOKENS: usize = 128;

/// Shared accounting budget across outer shell text, `argv`, initial/assigned
/// variables, expanded bytes, nested `sh -c`, and command substitutions (Tor 2 T2-08/R2-8).
#[derive(Clone, Debug, Default)]
pub(super) struct ScanBudget {
    pub tokens: usize,
    pub commands: usize,
    pub vars: usize,
    pub expanded_bytes: usize,
}

impl ScanBudget {
    pub fn charge_tokens(&mut self, count: usize) -> Result<(), String> {
        self.tokens = self.tokens.saturating_add(count);
        if self.tokens > MAX_TOKENS {
            return Err("Shell-Befehl überschreitet das Analysebudget (zu viele Tokens).".into());
        }
        Ok(())
    }

    pub fn charge_command(&mut self) -> Result<(), String> {
        self.commands = self.commands.saturating_add(1);
        if self.commands > MAX_COMMANDS {
            return Err(
                "Shell-Befehl überschreitet das Analysebudget (shell_command_budget_exceeded)."
                    .into(),
            );
        }
        Ok(())
    }

    pub fn charge_var(&mut self) -> Result<(), String> {
        self.vars = self.vars.saturating_add(1);
        if self.vars > MAX_VARS {
            return Err(
                "Shell-Befehl überschreitet das Variablen-Analysebudget (shell_var_budget_exceeded)."
                    .into(),
            );
        }
        Ok(())
    }

    pub fn charge_expanded_bytes(&mut self, bytes: usize) -> Result<(), String> {
        self.expanded_bytes = self.expanded_bytes.saturating_add(bytes);
        if self.expanded_bytes > MAX_EXPANDED_BYTES {
            return Err(
                "Shell-Befehl überschreitet das Expansions-Größenbudget (shell_expansion_budget_exceeded)."
                    .into(),
            );
        }
        Ok(())
    }

    pub fn charge_initial_vars(&mut self, vars: &BTreeMap<String, String>) -> Result<(), String> {
        for (k, v) in vars {
            self.charge_var()?;
            self.charge_expanded_bytes(k.len().saturating_add(v.len()))?;
        }
        Ok(())
    }
}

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
    Start,
    And,
    Or,
    Seq,
}

/// One redirection attached to a simple command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Redir {
    pub is_write: bool,
    pub target: String,
}

/// One unexpanded simple command; variables (including `PWD` / PowerShell `$PWD`)
/// are expanded per command at its exact effective working directory (Tor 2 R5-05).
#[derive(Clone, Debug)]
pub(super) struct RawCmd {
    pub sep: Separator,
    pub open_subshells: usize,
    pub close_subshells: usize,
    raw_words: Vec<(Vec<WordPart>, bool)>,
    raw_redirs: Vec<(bool, Vec<WordPart>)>,
    pub has_dynamic_sub: bool,
    pub sub_commands: Vec<String>,
}

/// One expanded simple command ready for analysis.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SimpleCmd {
    pub sep: Separator,
    pub open_subshells: usize,
    pub close_subshells: usize,
    pub assignments: Vec<(String, String)>,
    pub words: Vec<String>,
    pub redirs: Vec<Redir>,
    pub has_dynamic_sub: bool,
    pub first_word_has_sub: bool,
    pub sub_commands: Vec<String>,
}

pub(super) fn parse_raw_commands(
    input: &str,
    dialect: ShellDialect,
    budget: &mut ScanBudget,
) -> Result<Vec<RawCmd>, String> {
    let tokens = tokenize(input, dialect, budget)?;
    build_raw_commands(tokens, budget)
}

pub(super) fn raw_cmd_mentions_pwd(raw: &RawCmd, dialect: ShellDialect) -> bool {
    if dialect == ShellDialect::Cmd {
        return false;
    }
    let check_parts = |parts: &[WordPart]| -> bool {
        parts.iter().any(|p| {
            if !p.expandable {
                return false;
            }
            if dialect == ShellDialect::Posix {
                contains_var_ref(&p.text, "PWD", false, false)
            } else {
                contains_var_ref(&p.text, "PWD", true, true)
            }
        })
    };
    raw.raw_words.iter().any(|(parts, _)| check_parts(parts))
        || raw.raw_redirs.iter().any(|(_, parts)| check_parts(parts))
}

pub(super) fn raw_cmd_mentions_oldpwd(raw: &RawCmd, dialect: ShellDialect) -> bool {
    if dialect != ShellDialect::Posix {
        return false;
    }
    let check_parts = |parts: &[WordPart]| -> bool {
        parts
            .iter()
            .any(|p| p.expandable && contains_var_ref(&p.text, "OLDPWD", false, false))
    };
    raw.raw_words.iter().any(|(parts, _)| check_parts(parts))
        || raw.raw_redirs.iter().any(|(_, parts)| check_parts(parts))
}

fn contains_var_ref(text: &str, name: &str, ignore_case: bool, skip_ps_env: bool) -> bool {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'$' {
            if skip_ps_env && (text[i..].starts_with("$env:") || text[i..].starts_with("$ENV:")) {
                i += 5;
                continue;
            }
            let (cand, advance) = if bytes.get(i + 1) == Some(&b'{') {
                if let Some(end) = text[i + 2..].find('}') {
                    (&text[i + 2..i + 2 + end], end + 3)
                } else {
                    ("", 1)
                }
            } else {
                let len = text[i + 1..]
                    .bytes()
                    .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
                    .count();
                (&text[i + 1..i + 1 + len], len + 1)
            };
            let matched = if ignore_case {
                cand.eq_ignore_ascii_case(name)
            } else {
                cand == name
            };
            if matched {
                return true;
            }
            i += advance.max(1);
            continue;
        }
        i += text[i..].chars().next().map_or(1, char::len_utf8);
    }
    false
}

pub(super) fn expand_cmd(
    raw: &RawCmd,
    dialect: ShellDialect,
    env_vars: &mut BTreeMap<String, String>,
    ps_vars: &mut BTreeMap<String, String>,
    budget: &mut ScanBudget,
) -> Result<SimpleCmd, String> {
    let mut redirs = Vec::with_capacity(raw.raw_redirs.len());
    for (is_write, parts) in &raw.raw_redirs {
        let target = expand_parts(parts, dialect, env_vars, ps_vars, budget)?;
        redirs.push(Redir {
            is_write: *is_write,
            target,
        });
    }
    let mut words: Vec<String> = Vec::with_capacity(raw.raw_words.len());
    let mut assignments = Vec::new();
    let mut first_word_has_sub = false;
    for (parts, has_sub) in &raw.raw_words {
        let expanded = expand_parts(parts, dialect, env_vars, ps_vars, budget)?;
        if words.is_empty() {
            if let Some((is_ps_local, k, v)) = parse_assignment(&expanded, dialect) {
                let target_map = if is_ps_local {
                    &mut *ps_vars
                } else {
                    &mut *env_vars
                };
                record_var(target_map, &k, &v, budget)?;
                assignments.push((k, v));
                continue;
            }
            if *has_sub {
                first_word_has_sub = true;
            }
        }
        if !words.is_empty()
            && (words[0].eq_ignore_ascii_case("export")
                || (dialect == ShellDialect::Cmd && words[0].eq_ignore_ascii_case("set")))
        {
            if let Some((_, k, v)) = parse_assignment(&expanded, dialect) {
                record_var(env_vars, &k, &v, budget)?;
                assignments.push((k, v));
            }
        }
        words.push(expanded);
    }
    Ok(SimpleCmd {
        sep: raw.sep,
        open_subshells: raw.open_subshells,
        close_subshells: raw.close_subshells,
        assignments,
        words,
        redirs,
        has_dynamic_sub: raw.has_dynamic_sub,
        first_word_has_sub,
        sub_commands: raw.sub_commands.clone(),
    })
}

struct RawBuilder {
    commands: Vec<RawCmd>,
    cur_sep: Separator,
    open_subshells: usize,
    raw_words: Vec<(Vec<WordPart>, bool)>,
    raw_redirs: Vec<(bool, Vec<WordPart>)>,
    has_sub: bool,
    sub_commands: Vec<String>,
    pending_redir: Option<bool>,
}

impl RawBuilder {
    fn flush(&mut self, close_subshells: usize, budget: &mut ScanBudget) -> Result<(), String> {
        if self.raw_words.is_empty() && self.raw_redirs.is_empty() {
            if close_subshells > 0 {
                if let Some(last) = self.commands.last_mut() {
                    last.close_subshells += close_subshells;
                }
            }
            return Ok(());
        }
        budget.charge_command()?;
        self.commands.push(RawCmd {
            sep: self.cur_sep,
            open_subshells: std::mem::take(&mut self.open_subshells),
            close_subshells,
            raw_words: std::mem::take(&mut self.raw_words),
            raw_redirs: std::mem::take(&mut self.raw_redirs),
            has_dynamic_sub: std::mem::take(&mut self.has_sub),
            sub_commands: std::mem::take(&mut self.sub_commands),
        });
        Ok(())
    }
}

fn expand_parts(
    parts: &[WordPart],
    dialect: ShellDialect,
    env_vars: &BTreeMap<String, String>,
    ps_vars: &BTreeMap<String, String>,
    budget: &mut ScanBudget,
) -> Result<String, String> {
    let mut out = String::new();
    for p in parts {
        if p.expandable {
            let chunk = expand_vars(&p.text, dialect, env_vars, ps_vars, budget)?;
            out.push_str(&chunk);
        } else {
            budget.charge_expanded_bytes(p.text.len())?;
            out.push_str(&p.text);
        }
    }
    Ok(out)
}

fn build_raw_commands(tokens: Vec<Tok>, budget: &mut ScanBudget) -> Result<Vec<RawCmd>, String> {
    let mut b = RawBuilder {
        commands: Vec::new(),
        cur_sep: Separator::Start,
        open_subshells: 0,
        raw_words: Vec::new(),
        raw_redirs: Vec::new(),
        has_sub: false,
        sub_commands: Vec::new(),
        pending_redir: None,
    };
    for tok in tokens {
        match tok {
            Tok::LParen => {
                b.flush(0, budget)?;
                b.open_subshells += 1;
            }
            Tok::RParen => b.flush(1, budget)?,
            Tok::And => {
                b.flush(0, budget)?;
                b.cur_sep = Separator::And;
                b.pending_redir = None;
            }
            Tok::Or => {
                b.flush(0, budget)?;
                b.cur_sep = Separator::Or;
                b.pending_redir = None;
            }
            Tok::Seq => {
                b.flush(0, budget)?;
                b.cur_sep = Separator::Seq;
                b.pending_redir = None;
            }
            Tok::Redir { is_write } => b.pending_redir = Some(is_write),
            Tok::Word {
                parts,
                has_sub,
                subs,
            } => {
                b.has_sub |= has_sub;
                b.sub_commands.extend(subs);
                if let Some(is_write) = b.pending_redir.take() {
                    b.raw_redirs.push((is_write, parts));
                } else {
                    b.raw_words.push((parts, has_sub));
                }
            }
        }
    }
    b.flush(0, budget)?;
    Ok(b.commands)
}

fn record_var(
    vars: &mut BTreeMap<String, String>,
    k: &str,
    v: &str,
    budget: &mut ScanBudget,
) -> Result<(), String> {
    if !vars.contains_key(k) {
        budget.charge_var()?;
    }
    budget.charge_expanded_bytes(k.len().saturating_add(v.len()))?;
    vars.insert(k.to_string(), v.to_string());
    Ok(())
}

/// Returns `(is_powershell_local_var, name, value)`.
fn parse_assignment(word: &str, dialect: ShellDialect) -> Option<(bool, String, String)> {
    let (lhs, rhs) = word.split_once('=')?;
    let (is_ps_local, name) = if dialect == ShellDialect::PowerShell {
        if let Some(n) = lhs
            .strip_prefix("$env:")
            .or_else(|| lhs.strip_prefix("$ENV:"))
        {
            (false, n)
        } else if let Some(n) = lhs.strip_prefix('$') {
            (true, n)
        } else {
            return None;
        }
    } else {
        (false, lhs)
    };
    if !name.is_empty()
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && !name.as_bytes()[0].is_ascii_digit()
    {
        Some((is_ps_local, name.to_string(), rhs.to_string()))
    } else {
        None
    }
}
