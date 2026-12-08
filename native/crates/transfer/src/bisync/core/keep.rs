//! Project Sync: the re-include and fixed-exclude rules of a sync setup
//! (plan docs/plaene/2026-12-08-project-sync C3 and M5, deviation A-01).
//!
//! A setup carries three lists of globs (globset syntax, matched on the
//! relative path with `/`, a folder also with a trailing `/`):
//! - `ignore`: exclusions, as before;
//! - `keep`: ordered rule lines after `ignore`; `!<glob>` includes,
//!   `<glob>` excludes;
//! - `fixed`: always excluded, before every other rule; no `keep` line lifts
//!   it, and everything below a `fixed` folder is excluded too.
//!
//! Decision for one path: for every level (each ancestor from the top, then
//! the path itself) the last matching line of `ignore` (all excluding)
//! followed by `keep` (in order) decides that level; the deepest level with
//! a matching line decides the path; without any match it is included. A
//! walk enters an excluded folder when an anchored `!` line (not starting
//! with `**`) has a literal start (up to its first wildcard) that begins
//! with `<folder>/`.
//!
//! Setups without `keep` and `fixed` have no `KeepRules` (`compile` gives
//! `None`); their filters keep exactly their earlier meaning.
use globset::{Glob, GlobBuilder, GlobSet, GlobSetBuilder};

/// At most this many lines per list (as for `ignore`).
const MAX_RULES: usize = 4096;
/// At most this many bytes per line (as for `ignore`).
const MAX_PATTERN_LEN: usize = 4096;
/// The characters that end the literal start of a glob.
const WILDCARDS: &[char] = &['*', '?', '[', '{', '\\'];

/// The compiled `keep` and `fixed` lists of one setup.
#[derive(Clone, Debug)]
pub struct KeepRules {
    /// The globs of the `keep` lines (without `!`), index = line.
    keep: GlobSet,
    /// Per `keep` line: `true` for an including `!` line.
    include: Vec<bool>,
    /// Per `keep` line: the glob text without `!`.
    keep_globs: Vec<String>,
    /// Per `keep` line: the regular expression globset formed.
    keep_regexes: Vec<String>,
    fixed: GlobSet,
    fixed_regexes: Vec<String>,
    /// Literal starts of the anchored `!` lines (lowercase when folding).
    anchors: Vec<String>,
    fold_case: bool,
}

impl KeepRules {
    /// Compiles both lists; `None` when both are empty. A line that is
    /// empty, too long or no valid glob rejects the whole setup.
    pub fn compile(
        keep: &[String],
        fixed: &[String],
        case_insensitive: bool,
    ) -> Result<Option<Self>, String> {
        if keep.is_empty() && fixed.is_empty() {
            return Ok(None);
        }
        let mut include = Vec::with_capacity(keep.len());
        let mut keep_globs = Vec::with_capacity(keep.len());
        let mut anchors = Vec::new();
        for (index, raw) in checked_lines("keep", keep)?.into_iter().enumerate() {
            let (included, glob) = match raw.strip_prefix('!') {
                Some(glob) => (true, glob.trim()),
                None => (false, raw),
            };
            if glob.is_empty() {
                return Err(format!("keep pattern {} has no glob after `!`", index + 1));
            }
            if included && !glob.starts_with("**") {
                anchors.push(fold(literal_start(glob), case_insensitive));
            }
            include.push(included);
            keep_globs.push(glob.to_string());
        }
        let (keep, keep_regexes) = build("keep", keep_globs.as_slice(), case_insensitive)?;
        let fixed_globs = checked_lines("fixed", fixed)?;
        let (fixed, fixed_regexes) = build("fixed", fixed_globs.as_slice(), case_insensitive)?;
        Ok(Some(Self {
            keep,
            include,
            keep_globs,
            keep_regexes,
            fixed,
            fixed_regexes,
            anchors,
            fold_case: case_insensitive,
        }))
    }

    /// Is `relative` excluded (`ignore` is the setup's compiled `ignore`
    /// list)? `directory_like` also tries the path with a trailing `/`.
    pub fn excluded(&self, ignore: &GlobSet, relative: &str, directory_like: bool) -> bool {
        let mut decision = false;
        for (path, last) in levels(relative) {
            let folder = !last || directory_like;
            if self.fixed_hit(path, folder) {
                return true;
            }
            if let Some(excluded) = self.level(ignore, path, folder) {
                decision = excluded;
            }
        }
        decision
    }

    /// Does a walk enter the folder `relative` although it is excluded? Only
    /// for an anchored `!` line below it, never into a `fixed` folder.
    pub fn enters(&self, relative: &str) -> bool {
        let prefix = format!("{}/", fold(relative, self.fold_case));
        self.anchors
            .iter()
            .any(|anchor| anchor.starts_with(&prefix))
            && !levels(relative).any(|(path, _)| self.fixed_hit(path, true))
    }

    /// Does a walk leave `relative` out (not listed, not entered)? An
    /// excluded folder that `enters` is walked; its own entries decide.
    pub fn skips(&self, ignore: &GlobSet, relative: &str, directory_like: bool) -> bool {
        self.excluded(ignore, relative, directory_like)
            && !(directory_like && self.enters(relative))
    }

    /// The regular expressions a walk next to the data may apply: the
    /// exclusions of `ignore` (`ignore_globs` with their `ignore_regexes`,
    /// index-aligned) and of `keep` that no `!` line can reach, then every
    /// `fixed` line. When a `!` line has a wildcard other than `**`, only
    /// the `fixed` lines. Such a walk never leaves out more than this device.
    pub fn host_regexes(
        &self,
        ignore_globs: &[String],
        ignore_regexes: Vec<String>,
    ) -> Vec<String> {
        let includes: Vec<&str> = self
            .keep_globs
            .iter()
            .zip(&self.include)
            .filter(|(_, included)| **included)
            .map(|(glob, _)| glob.as_str())
            .collect();
        let mut out = Vec::new();
        if !includes.iter().any(|glob| wild_include(glob)) {
            let reach = IncludeReach::new(&includes, self.fold_case);
            let ignore = ignore_globs.iter().zip(ignore_regexes);
            let keep = self
                .keep_globs
                .iter()
                .zip(self.keep_regexes.iter().cloned())
                .zip(&self.include)
                .filter(|(_, included)| !**included)
                .map(|(pair, _)| pair);
            for (glob, regex) in ignore.chain(keep) {
                if !reach.reaches(glob.trim()) {
                    out.push(regex);
                }
            }
        }
        out.extend(self.fixed_regexes.iter().cloned());
        out
    }

    fn fixed_hit(&self, path: &str, folder: bool) -> bool {
        self.fixed.is_match(path) || (folder && self.fixed.is_match(format!("{path}/")))
    }

    /// The decision of one level: `Some(true)` excluded, `Some(false)`
    /// included, `None` when no line matches it.
    fn level(&self, ignore: &GlobSet, path: &str, folder: bool) -> Option<bool> {
        let slashed = folder.then(|| format!("{path}/"));
        let last = self
            .keep
            .matches(path)
            .into_iter()
            .chain(slashed.iter().flat_map(|path| self.keep.matches(path)))
            .max();
        if let Some(line) = last {
            return Some(!self.include[line]);
        }
        (ignore.is_match(path) || slashed.is_some_and(|path| ignore.is_match(path))).then_some(true)
    }
}

/// Each ancestor of `relative` from the top, then `relative` itself (`true`).
fn levels(relative: &str) -> impl Iterator<Item = (&str, bool)> {
    relative
        .match_indices('/')
        .map(move |(at, _)| (&relative[..at], false))
        .filter(|(path, _)| !path.is_empty())
        .chain(std::iter::once((relative, true)))
}

fn literal_start(glob: &str) -> &str {
    glob.find(WILDCARDS).map_or(glob, |at| &glob[..at])
}

fn fold(text: &str, case_insensitive: bool) -> String {
    if case_insensitive {
        text.to_lowercase()
    } else {
        text.to_string()
    }
}

/// A `!` line with a wildcard other than a whole `**` component.
fn wild_include(glob: &str) -> bool {
    glob.split('/')
        .any(|name| name != "**" && name.contains(WILDCARDS))
}

fn checked_lines<'a>(list: &str, lines: &'a [String]) -> Result<Vec<&'a str>, String> {
    if lines.len() > MAX_RULES {
        return Err(format!("{list} contains more than {MAX_RULES} patterns"));
    }
    lines
        .iter()
        .enumerate()
        .map(|(index, raw)| {
            let line = raw.trim();
            if line.is_empty() {
                Err(format!("{list} pattern {} is empty", index + 1))
            } else if line.len() > MAX_PATTERN_LEN {
                Err(format!(
                    "{list} pattern {} exceeds {MAX_PATTERN_LEN} bytes",
                    index + 1
                ))
            } else {
                Ok(line)
            }
        })
        .collect()
}

fn build(
    list: &str,
    globs: &[impl AsRef<str>],
    case_insensitive: bool,
) -> Result<(GlobSet, Vec<String>), String> {
    let mut builder = GlobSetBuilder::new();
    let mut regexes = Vec::with_capacity(globs.len());
    for (index, glob) in globs.iter().enumerate() {
        let glob = glob.as_ref();
        let compiled = GlobBuilder::new(glob)
            .case_insensitive(case_insensitive)
            .build()
            .map_err(|error| format!("invalid {list} pattern {} ({glob:?}): {error}", index + 1))?;
        regexes.push(compiled.regex().to_string());
        builder.add(compiled);
    }
    let set = builder
        .build()
        .map_err(|error| format!("{list} patterns could not be compiled: {error}"))?;
    Ok((set, regexes))
}

/// What the `!` lines (without wildcards besides `**`) can reach: their
/// names, and the paths their names form with every `**` left out.
struct IncludeReach {
    /// Some `!` line exists.
    any: bool,
    /// A `!` line without a name (`**`) reaches every path.
    everything: bool,
    names: Vec<String>,
    paths: Vec<String>,
    fold_case: bool,
}

impl IncludeReach {
    fn new(includes: &[&str], fold_case: bool) -> Self {
        let mut names = Vec::new();
        let mut paths = Vec::new();
        let mut everything = false;
        for glob in includes {
            let parts: Vec<&str> = glob
                .split('/')
                .filter(|name| !name.is_empty() && *name != "**")
                .collect();
            everything |= parts.is_empty();
            for at in 1..=parts.len() {
                paths.push(parts[..at].join("/"));
            }
            names.extend(parts.iter().map(|name| fold(name, fold_case)));
        }
        Self {
            any: !includes.is_empty(),
            everything,
            names,
            paths,
            fold_case,
        }
    }

    /// May an exclusion `glob` leave out something a `!` line includes? Yes
    /// when one of its names (whole components except `**`) is or matches a
    /// name of a `!` line, when it matches a path such a line forms, or when
    /// it or a `!` line has no name (`**`). Conservative: an unreadable
    /// name counts as reaching.
    fn reaches(&self, glob: &str) -> bool {
        if !self.any {
            return false;
        }
        let names: Vec<&str> = glob
            .split('/')
            .filter(|name| !name.is_empty() && *name != "**")
            .collect();
        if names.is_empty() || self.everything {
            return true;
        }
        let named = names.iter().any(|name| {
            let folded = fold(name, self.fold_case);
            self.names.iter().any(|include| *include == folded)
                || (name.contains(WILDCARDS)
                    && matcher(name, self.fold_case)
                        .is_none_or(|glob| self.names.iter().any(|include| glob.is_match(include))))
        });
        named
            || matcher(glob, self.fold_case).is_none_or(|glob| {
                self.paths
                    .iter()
                    .any(|path| glob.is_match(path) || glob.is_match(format!("{path}/")))
            })
    }
}

fn matcher(glob: &str, case_insensitive: bool) -> Option<globset::GlobMatcher> {
    GlobBuilder::new(glob)
        .case_insensitive(case_insensitive)
        .build()
        .ok()
        .map(|glob: Glob| glob.compile_matcher())
}

#[cfg(test)]
#[path = "keep_tests.rs"]
mod tests;
