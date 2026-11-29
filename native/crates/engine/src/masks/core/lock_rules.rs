//! Lock and release rules of the mask lists (plan
//! docs/plaene/2026-11-29-namen-sperre-mcp, C4 and D3; user 2026-11-29:
//! „entweder, standard freigegeben, sperrung per ordner (oder regex match)
//! oder anders herum, standard gesperrt, freigabe via pfad (oder regex pfad
//! match)“).
//!
//! Each list has a mode: `Allow` (everything free, its rules lock) or `Deny`
//! (everything locked, its rules free). A rule is a path (the whole subtree)
//! or a regular expression of the `regex` crate on the path. A path is locked
//! when an active list locks it: `Allow` when a rule meets the path or one of
//! its folders, `Deny` when no rule does. A regex is tested against the
//! absolute path of every folder from the root to the target and against the
//! target itself, written with `/` (Windows `C:/…`); `is_match` searches, so
//! a regex without `^`/`$` meets any part of the path. On hosts whose paths
//! ignore case (Windows) paths and regexes compare without case. Remote
//! targets (`@label:/…`, `sftp://…`, …) stay stored in the list but never act
//! on local paths. Platform-free: the OS adapter passes the case rule.
use std::path::Path;

use regex::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};

use super::admin::REGEX_SIZE_LIMIT;
use super::model::MaskError;

/// Mode of a list's rules.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScopeMode {
    /// „Standard freigegeben“: everything is free, the rules lock.
    #[default]
    Allow,
    /// „Standard gesperrt“: everything is locked, the rules free.
    Deny,
}

impl ScopeMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::Deny => "deny",
        }
    }

    /// `allow`/`deny` and the German forms `freigegeben`/`gesperrt`.
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_lowercase().as_str() {
            "allow" | "freigegeben" | "standard freigegeben" => Some(Self::Allow),
            "deny" | "gesperrt" | "standard gesperrt" => Some(Self::Deny),
            _ => None,
        }
    }

    /// Name on the desktop page.
    pub fn label(self) -> &'static str {
        match self {
            Self::Allow => "Standard freigegeben",
            Self::Deny => "Standard gesperrt",
        }
    }
}

/// Validates a regex rule; returns it unchanged. The message is German and
/// names the kind of error (syntax with the position the `regex` crate
/// reports, or the size limit).
pub fn validate_scope_pattern(pattern: &str) -> Result<String, MaskError> {
    if pattern.trim().is_empty() {
        return Err(MaskError::InvalidScope("leerer regulärer Ausdruck".into()));
    }
    compile(pattern, false)?;
    Ok(pattern.to_string())
}

fn compile(pattern: &str, fold: bool) -> Result<Regex, MaskError> {
    RegexBuilder::new(pattern)
        .case_insensitive(fold)
        .size_limit(REGEX_SIZE_LIMIT)
        .build()
        .map_err(|error| {
            MaskError::InvalidScope(match error {
                regex::Error::CompiledTooBig(limit) => {
                    format!("regulärer Ausdruck zu groß (Grenze {limit} Bytes)")
                }
                regex::Error::Syntax(detail) => {
                    format!("Syntaxfehler im regulären Ausdruck:\n{detail}")
                }
                other => format!("regulärer Ausdruck ungültig: {other}"),
            })
        })
}

/// The rules of one active list as `state.json` carries them (no value,
/// only local path rules and regexes).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct StateRules {
    pub mode: ScopeMode,
    pub paths: Vec<String>,
    pub patterns: Vec<String>,
}

/// What the agent hook knows about the lock without the store key.
#[derive(Clone, Debug)]
pub enum LockState {
    /// No active list locks anything.
    Off,
    /// The rules of the active lists.
    Rules(LockRules),
    /// The store exists (or existed) but its rules cannot be read: treat
    /// every path as locked.
    Unknown,
}

/// The compiled rules of the active lists.
#[derive(Clone, Debug)]
pub struct LockRules {
    lists: Vec<RuleSet>,
    fold: bool,
}

#[derive(Clone, Debug)]
struct RuleSet {
    mode: ScopeMode,
    /// Normalised path rules (see [`Norm`]).
    paths: Vec<String>,
    patterns: Vec<Regex>,
}

impl LockRules {
    /// Compiles the rules of `state.json`; `fold` = paths ignore case.
    pub(crate) fn compile(lists: &[StateRules], fold: bool) -> Result<Self, MaskError> {
        let mut sets = Vec::with_capacity(lists.len());
        for list in lists {
            let mut patterns = Vec::with_capacity(list.patterns.len());
            for pattern in &list.patterns {
                patterns.push(compile(pattern, fold)?);
            }
            sets.push(RuleSet {
                mode: list.mode,
                paths: list
                    .paths
                    .iter()
                    .map(|path| Norm::of(path, fold).full)
                    // An empty rule would meet every path's prefix; stored
                    // rules went through `Scope::parse` and are never empty.
                    .filter(|path| !path.is_empty())
                    .collect(),
                patterns,
            });
        }
        Ok(Self { lists: sets, fold })
    }

    /// `path` (absolute, as the OS names it) lies in a locked area.
    pub fn locks(&self, path: &Path) -> bool {
        let norm = Norm::of(&path.to_string_lossy(), self.fold);
        self.lists.iter().any(|list| list.locks(&norm))
    }

    /// A locked area lies at `path` or below it (a recursive read from
    /// `path` reaches it). In mode `Allow` a regex rule counts as below every
    /// free path: whether it meets a descendant is not decided.
    pub fn locks_within(&self, path: &Path) -> bool {
        let norm = Norm::of(&path.to_string_lossy(), self.fold);
        if self.lists.iter().any(|list| list.locks(&norm)) {
            return true;
        }
        // A free path of a `Deny` list is free through a folder on its way,
        // so its whole subtree is free too; only `Allow` rules lie below.
        self.lists
            .iter()
            .filter(|list| list.mode == ScopeMode::Allow)
            .any(|list| {
                !list.patterns.is_empty() || list.paths.iter().any(|rule| below(rule, &norm.full))
            })
    }
}

impl RuleSet {
    fn locks(&self, norm: &Norm) -> bool {
        let met = self.paths.iter().any(|rule| within(&norm.full, rule))
            || self
                .patterns
                .iter()
                .any(|pattern| norm.chain().any(|step| pattern.is_match(step)));
        match self.mode {
            ScopeMode::Allow => met,
            ScopeMode::Deny => !met,
        }
    }
}

/// `path` is `rule` or lies below it.
fn within(path: &str, rule: &str) -> bool {
    path == rule
        || (path.starts_with(rule)
            && (rule.ends_with('/') || path.as_bytes().get(rule.len()) == Some(&b'/')))
}

/// `rule` lies strictly below `path`.
fn below(rule: &str, path: &str) -> bool {
    rule != path && within(rule, path)
}

/// A path written with `/`, without the verbatim prefix (`\\?\`, `\\.\`,
/// `\\?\UNC\`), `.` and empty components removed, `..` applied lexically,
/// lower case when `fold`. `full` is the whole path; `ends` holds the byte
/// ends of the root and of every component, so `chain` yields the path of
/// every folder from the root to the target and the target itself.
struct Norm {
    full: String,
    ends: Vec<usize>,
}

impl Norm {
    fn of(text: &str, fold: bool) -> Self {
        let unified = text.replace('\\', "/");
        let mut rest = unified.as_str();
        let mut root = String::new();
        if let Some(tail) = rest.strip_prefix("//?/UNC/") {
            root.push_str("//");
            rest = tail;
        } else if let Some(tail) = rest
            .strip_prefix("//?/")
            .or_else(|| rest.strip_prefix("//./"))
        {
            rest = tail;
        }
        if root.is_empty() {
            let bytes = rest.as_bytes();
            if rest.starts_with("//") {
                root.push_str("//");
                rest = &rest[2..];
            } else if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
                root.push_str(&rest[..2]);
                root.push('/');
                rest = &rest[2..];
            } else if rest.starts_with('/') {
                root.push('/');
            }
        }
        let mut parts: Vec<&str> = Vec::new();
        for part in rest.split('/') {
            match part {
                "" | "." => {}
                ".." => {
                    parts.pop();
                }
                other => parts.push(other),
            }
        }
        let mut full = root;
        let mut ends = Vec::with_capacity(parts.len() + 1);
        if !full.is_empty() {
            ends.push(full.len());
        }
        for (index, part) in parts.iter().enumerate() {
            if index > 0 {
                full.push('/');
            }
            full.push_str(part);
            ends.push(full.len());
        }
        if fold {
            // Lower case can change byte lengths: recompute the ends.
            let folded = full.to_lowercase();
            if folded.len() != full.len() {
                return Self::of(&folded, false);
            }
            full = folded;
        }
        Self { full, ends }
    }

    /// The path of every folder from the root to the target, then the target.
    fn chain(&self) -> impl Iterator<Item = &str> {
        self.ends.iter().map(|end| &self.full[..*end])
    }
}
