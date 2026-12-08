//! Excluded folders with an ambiguous build name (plan C3 „Sichtbarkeit“,
//! B-04, B2-10): `status` names per work folder the existing folders the
//! project's rules leave out because of a name like `target` or `build`,
//! each with the rule that takes it back in („mit `!<pfad>` einschließen“).
//! The search goes at most [`MAX_DEPTH`] levels below a work folder and
//! reads at most [`MAX_ENTRIES`] entries; when it stops early, `status`
//! says so. Links are not followed. The rules decide on the path relative
//! to the work folder, as in the work folder's sync setup.
use std::path::PathBuf;

use super::jobs;
use crate::project::core::rules::{ProjectRules, AMBIGUOUS_BUILD_NAMES};
use crate::project::core::types::ProjectRecord;

/// Deepest level searched below a work folder (C3: „Suche bis Tiefe 6“).
pub const MAX_DEPTH: usize = 6;
/// Most directory entries one search reads (C3: „höchstens 10 000
/// Einträge“), for all work folders together.
pub const MAX_ENTRIES: usize = 10_000;

/// What one search found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    /// „<Pfad im Projekt> – mit `!<Regel>` einschließen“, sorted.
    pub folders: Vec<String>,
    /// The search stopped at [`MAX_ENTRIES`]: the text for `status`.
    pub stopped: Option<String>,
}

/// The ambiguous excluded folders below the work folders of `record`.
pub fn ambiguous(record: &ProjectRecord) -> Found {
    let Some(shared) = &record.shared else {
        return Found::default();
    };
    search(
        &record.root,
        &shared.work_folders,
        &shared.rules,
        crate::masks::host_setting_tails(),
        MAX_DEPTH,
        MAX_ENTRIES,
    )
}

/// Searches the work folders `folders` of the project folder `root` at
/// most `max_depth` levels deep, reading at most `max_entries` entries.
pub fn search(
    root: &str,
    folders: &[String],
    rule_lines: &[String],
    host_settings: &[&str],
    max_depth: usize,
    max_entries: usize,
) -> Found {
    let mut found = Found::default();
    let mut read = 0usize;
    'folders: for folder in folders {
        // The rules of this work folder's setup (`jobs::wanted`).
        let Ok(rules) = ProjectRules::compile_in(rule_lines, host_settings, folder) else {
            continue;
        };
        let base = PathBuf::from(jobs::folder_location(root, folder));
        // (directory, its path relative to the work folder, its level)
        let mut stack = vec![(base, String::new(), 0usize)];
        while let Some((dir, relative, level)) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                if read >= max_entries {
                    found.stopped = Some(format!(
                        "Suche nach ausgeschlossenen Build-Ordnern (`target`, `build`, `bin`, `obj`, `dist`) nach {max_entries} Einträgen in Arbeitsordner `{folder}` abgebrochen – weitere solche Ordner sind möglich."
                    ));
                    break 'folders;
                }
                read += 1;
                // `file_type` does not follow links: a link is no folder here.
                if !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().into_owned();
                let rel = if relative.is_empty() {
                    name.clone()
                } else {
                    format!("{relative}/{name}")
                };
                let excluded = rules.excludes(&rel, true);
                // Without letter case, as the pair excludes them (R13-N-02).
                let built = AMBIGUOUS_BUILD_NAMES.contains(&name.to_lowercase().as_str());
                if excluded && built {
                    found.folders.push(format!(
                        "{} – mit `{}` einschließen",
                        in_project(folder, &rel),
                        take_back(&rel)
                    ));
                }
                if (!excluded || rules.enters(&rel)) && level + 1 < max_depth {
                    stack.push((entry.path(), rel, level + 1));
                }
            }
        }
    }
    found.folders.sort();
    found
}

/// `rel` (below the work folder `folder`) as a path in the project.
fn in_project(folder: &str, rel: &str) -> String {
    if folder == "." || folder.is_empty() {
        rel.to_owned()
    } else {
        format!("{folder}/{rel}")
    }
}

/// The project rule that takes `rel` back in: anchored at the work folder
/// (a rule without `/` would apply at any depth, C3 „Semantik“).
fn take_back(rel: &str) -> String {
    if rel.contains('/') {
        format!("!{rel}")
    } else {
        format!("!/{rel}")
    }
}

#[cfg(test)]
#[path = "ambiguous_tests.rs"]
mod tests;
