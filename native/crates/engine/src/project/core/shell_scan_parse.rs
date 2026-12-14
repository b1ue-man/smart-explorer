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

/// One parsed simple command with its control-flow relation and nesting markers.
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

pub(super) fn parse_commands(
    input: &str,
    dialect: ShellDialect,
    initial_vars: &BTreeMap<String, String>,
    budget: &mut ScanBudget,
) -> Result<Vec<SimpleCmd>, String> {
    let tokens = tokenize(input, dialect, budget)?;
    build_commands(tokens, dialect, initial_vars, budget)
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
    first_word_has_sub: bool,
    sub_commands: Vec<String>,
    pending_redir: Option<bool>,
}

impl CmdBuilder {
    fn flush(&mut self, close_subshells: usize, budget: &mut ScanBudget) -> Result<(), String> {
        if self.words.is_empty() && self.assignments.is_empty() && self.redirs.is_empty() {
            if close_subshells > 0 {
                if let Some(last) = self.commands.last_mut() {
                    last.close_subshells += close_subshells;
                }
            }
            return Ok(());
        }
        budget.charge_command()?;
        self.commands.push(SimpleCmd {
            sep: self.cur_sep,
            open_subshells: std::mem::take(&mut self.open_subshells),
            close_subshells,
            assignments: std::mem::take(&mut self.assignments),
            words: std::mem::take(&mut self.words),
            redirs: std::mem::take(&mut self.redirs),
            has_dynamic_sub: std::mem::take(&mut self.has_sub),
            first_word_has_sub: std::mem::take(&mut self.first_word_has_sub),
            sub_commands: std::mem::take(&mut self.sub_commands),
        });
        Ok(())
    }
}

fn expand_parts(
    parts: &[WordPart],
    dialect: ShellDialect,
    vars: &BTreeMap<String, String>,
    budget: &mut ScanBudget,
) -> Result<String, String> {
    let mut out = String::new();
    for p in parts {
        if p.expandable {
            let chunk = expand_vars(&p.text, dialect, vars, budget)?;
            out.push_str(&chunk);
        } else {
            budget.charge_expanded_bytes(p.text.len())?;
            out.push_str(&p.text);
        }
    }
    Ok(out)
}

fn build_commands(
    tokens: Vec<Tok>,
    dialect: ShellDialect,
    initial_vars: &BTreeMap<String, String>,
    budget: &mut ScanBudget,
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
        first_word_has_sub: false,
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
                let expanded = expand_parts(&parts, dialect, &b.vars, budget)?;
                if let Some(is_write) = b.pending_redir.take() {
                    b.redirs.push(Redir {
                        is_write,
                        target: expanded,
                    });
                    continue;
                }
                if b.words.is_empty() {
                    if let Some((k, v)) = parse_assignment(&expanded, dialect) {
                        record_var(&mut b.vars, &k, &v, budget)?;
                        b.assignments.push((k, v));
                        continue;
                    }
                    if has_sub {
                        b.first_word_has_sub = true;
                    }
                }
                if b.words.len() == 1
                    && (b.words[0].eq_ignore_ascii_case("export")
                        || (dialect == ShellDialect::Cmd && b.words[0].eq_ignore_ascii_case("set")))
                {
                    if let Some((k, v)) = parse_assignment(&expanded, dialect) {
                        record_var(&mut b.vars, &k, &v, budget)?;
                        b.assignments.push((k, v));
                    }
                }
                b.words.push(expanded);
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
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && !name.as_bytes()[0].is_ascii_digit()
    {
        Some((name.to_string(), rhs.to_string()))
    } else {
        None
    }
}
