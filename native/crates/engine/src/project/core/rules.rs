//! Sync rules of a project (plan C3, T3; user: „Ohne jetzt so
//! Zusatzinstallationen, wie man bei Node usw. hat, das kann ja alles lokal
//! bleiben … standardmässig ausgeschlossen ist. Um. aber manuell
//! eingeschlossen werden kann. Also wie ein Standard-Git Ignore eben“).
//!
//! - Built-in excludes ([`DEFAULT_EXCLUDES`]) name dependency, tool and
//!   cache folders; sources in `docs/refs/project-sync-vorbilder-2026-12-08.md`
//!   §4. The ambiguous build outputs ([`AMBIGUOUS_BUILD_NAMES`]) are
//!   excluded only outside a folder named `src` (built-in re-include
//!   `**/src/**/<name>`, model `Gradle.gitignore`). The setup of a work
//!   folder sees paths relative to that folder, so for a work folder in a
//!   folder named `src` (any letter case, on every platform, as the pairs
//!   compare; Tor 2 R13-N-02) the re-include covers every depth
//!   ([`ProjectRules::compile_in`], Tor 2 R1-B-01, R12-N-02).
//! - Fixed excludes (`.se-project` and the agent host settings the mask
//!   lock protects, passed in from `crate::masks`) apply before every rule;
//!   no `!` takes them back.
//! - Project rules in gitignore form follow: blank lines and `#` comments
//!   are skipped, `!pattern` takes back in, a pattern without `/` (other
//!   than a trailing one) applies at any depth, one with `/` from the work
//!   folder on. `*` matches across `/` as in every `ignore` line of a setup
//!   (globset default; deviation A-02 in `fortschritt.md`).
//! - Decision for a path (C3 „Semantik“): per level (each ancestor from the
//!   top, then the path) the last matching rule of the sequence built-in
//!   excludes, built-in re-includes, project rules decides; the deepest
//!   level with a match wins. A project rule therefore beats every
//!   built-in rule.
//! - The sync setup carries the same rules as `ignore`, `keep` and `fixed`
//!   (deviation A-01 in `fortschritt.md`): `keep` is the ordered list after
//!   `ignore`, `!glob` includes, `glob` excludes.
use globset::GlobSet;

use super::types::PROJECT_DIR;

/// Built-in excludes at any depth (C3 „Eingebaute Ausschlüsse“).
pub const DEFAULT_EXCLUDES: &[&str] = &[
    "node_modules",
    "bower_components",
    "jspm_packages",
    "web_modules",
    ".npm",
    ".pnpm-store",
    ".yarn/cache",
    ".yarn/unplugged",
    "__pypackages__",
    ".venv",
    "venv",
    ".pub-cache",
    "Pods",
    "__pycache__",
    ".gradle",
    ".kotlin",
    ".dart_tool",
    ".parcel-cache",
    ".turbo",
    ".vite",
    ".next",
    ".nuxt",
    ".svelte-kit",
    ".astro",
    ".output",
    ".tox",
    ".nox",
    ".mypy_cache",
    ".pytest_cache",
    ".ruff_cache",
    ".hypothesis",
    ".vs",
    ".cxx",
    ".externalNativeBuild",
    "DerivedData",
    ".build",
    ".cache",
    "*.egg-info",
    ".eggs",
    "*.py[cod]",
    "*.class",
    "*.tsbuildinfo",
    ".DS_Store",
    "Thumbs.db",
    "desktop.ini",
    ".git",
];

/// Build output names excluded only outside a folder named `src` (C3).
pub const AMBIGUOUS_BUILD_NAMES: &[&str] = &["target", "build", "bin", "obj", "dist"];

/// Most rules a project carries.
pub const MAX_RULES: usize = 1_000;
/// Longest rule.
pub const MAX_RULE_LEN: usize = 1_024;

/// The rules of a project in the three lists of a sync setup.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SetupRules {
    /// Exclude globs: built-in, fixed and project excludes.
    pub ignore: Vec<String>,
    /// Ordered rule lines after `ignore` (`!glob` includes, `glob`
    /// excludes): built-in re-includes, then the project rules in order.
    pub keep: Vec<String>,
    /// Always excluded globs.
    pub fixed: Vec<String>,
}

/// The compiled rules of a project: the setup lists compiled exactly as a
/// project setup compiles them (`syncjobs::JobIgnore::compile_lists`,
/// `bisync::KeepRules`), so the view and the sync agree.
#[derive(Clone, Debug)]
pub struct ProjectRules {
    pub setup: SetupRules,
    ignore: GlobSet,
    keep: crate::bisync::KeepRules,
}

/// One gitignore line as glob patterns (`None` for blank lines and
/// comments); `.1` says whether it takes back in (`!`).
pub fn rule_globs(line: &str) -> Option<(Vec<String>, bool)> {
    let line = line.trim_end();
    if line.trim().is_empty() || line.starts_with('#') {
        return None;
    }
    let (keep, body) = match line.strip_prefix('!') {
        Some(rest) => (true, rest),
        None => (
            false,
            line.strip_prefix('\\')
                .filter(|rest| rest.starts_with('!'))
                .unwrap_or(line),
        ),
    };
    let body = body.trim_end_matches('/');
    if body.is_empty() {
        return None;
    }
    let anchored = body.starts_with('/') || body.trim_start_matches('/').contains('/');
    let body = body.trim_start_matches('/');
    let globs = if anchored || body.starts_with("**/") {
        vec![body.to_string()]
    } else {
        vec![body.to_string(), format!("**/{body}")]
    };
    Some((globs, keep))
}

/// A built-in name at any depth.
fn anywhere(name: &str) -> [String; 2] {
    [name.to_string(), format!("**/{name}")]
}

impl ProjectRules {
    /// The built-in rules, the fixed excludes (`.se-project` plus
    /// `host_settings`, the tails `crate::masks::host_setting_tails`
    /// returns) and `rules`, for paths relative to the project folder.
    pub fn compile(rules: &[String], host_settings: &[&str]) -> Result<Self, String> {
        Self::compile_in(rules, host_settings, ".")
    }

    /// [`compile`](Self::compile) for paths relative to the work folder
    /// `work_folder` (relative to the project folder, `.` for the project
    /// folder itself). In a work folder inside a folder named `src` every
    /// path lies in that `src`, so the ambiguous build names are taken back
    /// at every depth (C3: excluded „nur außerhalb eines Ordners namens
    /// `src`“). That name compares without letter case on every platform,
    /// as the managed pairs compare paths (`bisync::KeyPolicy::for_pair`
    /// folds unless both sides prove case-sensitive lookup, which neither
    /// the local nor the Share backend does; Tor 2 R12-N-02, R13-N-02).
    pub fn compile_in(
        rules: &[String],
        host_settings: &[&str],
        work_folder: &str,
    ) -> Result<Self, String> {
        if rules.len() > MAX_RULES {
            return Err(format!("Ein Projekt hat höchstens {MAX_RULES} Regeln."));
        }
        let mut setup = SetupRules::default();
        for name in DEFAULT_EXCLUDES.iter().chain(AMBIGUOUS_BUILD_NAMES) {
            setup.ignore.extend(anywhere(name));
        }
        for tail in std::iter::once(&PROJECT_DIR).chain(host_settings) {
            setup.fixed.extend(anywhere(tail));
        }
        setup.ignore.extend(setup.fixed.iter().cloned());
        let in_src = work_folder
            .split(['/', '\\'])
            .any(|part| part.to_lowercase() == "src");
        for name in AMBIGUOUS_BUILD_NAMES {
            if in_src {
                setup
                    .keep
                    .extend(anywhere(name).map(|glob| format!("!{glob}")));
            } else {
                setup.keep.push(format!("!**/src/**/{name}"));
            }
        }
        for (index, rule) in rules.iter().enumerate() {
            if rule.len() > MAX_RULE_LEN {
                return Err(format!(
                    "Regel {} ist länger als {MAX_RULE_LEN} Bytes.",
                    index + 1
                ));
            }
            if rule.contains(['\r', '\n', '\0']) {
                return Err(format!(
                    "Regel {} enthält einen Zeilenumbruch oder NUL.",
                    index + 1
                ));
            }
            let Some((globs, keep)) = rule_globs(rule) else {
                continue;
            };
            for glob in globs {
                if keep {
                    setup.keep.push(format!("!{glob}"));
                } else {
                    // Also in `ignore` for se versions that know no `keep=`;
                    // its twin in `keep` comes later and decides.
                    setup.ignore.push(glob.clone());
                    setup.keep.push(glob);
                }
            }
        }
        Self::from_setup(setup)
    }

    /// Compiles the three lists of a sync setup, without letter case as
    /// its pair compiles them (Tor 2 R13-N-02).
    pub fn from_setup(setup: SetupRules) -> Result<Self, String> {
        let compiled = crate::syncjobs::JobIgnore::compile_lists(
            &setup.ignore,
            &setup.keep,
            &setup.fixed,
            true,
        )?;
        let keep = compiled
            .keep
            .ok_or_else(|| "Projektregeln ohne feste Ausschlüsse".to_string())?;
        Ok(Self {
            ignore: compiled.globs,
            keep,
            setup,
        })
    }

    /// Whether the sync leaves `relative` (relative to a work folder, `/`)
    /// out; `directory` for folders.
    pub fn excludes(&self, relative: &str, directory: bool) -> bool {
        self.keep.excluded(&self.ignore, relative, directory)
    }

    /// Whether an excluded folder is entered because an anchored `!` rule
    /// starts below it (C3).
    pub fn enters(&self, folder: &str) -> bool {
        self.keep.enters(folder.trim_end_matches('/'))
    }
}

#[cfg(test)]
#[path = "rules_tests.rs"]
mod tests;
