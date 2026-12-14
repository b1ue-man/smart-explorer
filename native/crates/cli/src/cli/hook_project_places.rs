//! Which project places a tool call names (split from `hook_project.rs`):
//! the files a host write/read tool touches (delegating directly to the single
//! tool->field table in `hook_paths::targets`, Tor 2 T2-18), the targets an se
//! write tool names, and whether a project path lies in a work folder.
use super::super::hook_paths::{self, resolve::patch_raw_paths, Access, Reach};
use super::super::hook_policy::HookCall;
use crate::project::{self, AccessReach, Change, ProjectRecord, ProjectStore};
use serde_json::Value;
use std::path::Path;

/// Whether `relative` lies in a work folder of `record` (Windows compares
/// names without letter case, as the project's platform adapter does).
pub(super) fn in_work_folder(record: &ProjectRecord, relative: &str) -> bool {
    project::path_facts(
        relative,
        record.work_folders(),
        Change::Entry,
        cfg!(windows),
    )
    .work_folder
    .is_some()
}

/// Raw path strings a host write tool names (Claude Code, Codex, or AGY),
/// derived directly from `hook_paths::targets` (zero duplicate field tables).
pub(in crate::cli::hook) fn host_write_raw_paths(tool: &str, tool_input: &Value) -> Vec<String> {
    match hook_paths::targets(tool, tool_input) {
        Some(Ok(items)) => items
            .into_iter()
            .filter(|t| t.access == Access::Write)
            .map(|t| t.path.to_string_lossy().into_owned())
            .collect(),
        _ => Vec::new(),
    }
}

/// Host read/search tool targets `(raw_paths, reach)` for `Strict` mode,
/// derived directly from `hook_paths::targets` (zero duplicate field tables).
pub(in crate::cli::hook) fn host_read_targets(
    tool: &str,
    input: &Value,
) -> Option<Result<(Vec<String>, AccessReach), String>> {
    match hook_paths::targets(tool, input)? {
        Err(why) => Some(Err(format!(
            "Smart Explorer Projektschutz (`strict`): `{tool}` ({why}) blockiert."
        ))),
        Ok(items) => {
            let mut paths = Vec::new();
            let mut reach = AccessReach::Entry;
            for item in items {
                if item.access != Access::Read {
                    continue;
                }
                if item.reach == Reach::Within {
                    reach = AccessReach::Tree;
                }
                paths.push(item.path.to_string_lossy().into_owned());
            }
            if paths.is_empty() {
                None
            } else {
                Some(Ok((paths, reach)))
            }
        }
    }
}

/// The projects and project paths of the files a host write tool changes;
/// relative paths use `call`'s candidate working directories (`cwd`, or AGY
/// `workspacePaths` when `cwd` is absent).
pub(super) fn host_places(
    store: &ProjectStore,
    call: &HookCall<'_>,
    tool: &str,
) -> Vec<(ProjectRecord, String)> {
    let targets = host_write_raw_paths(tool, call.tool_input);
    let cwds = hook_paths::call_cwds(call);
    let mut places = Vec::new();
    for target in targets {
        let path = Path::new(&target);
        if path.is_absolute() {
            places.extend(store.containing_all(path));
        } else {
            for cwd in &cwds {
                places.extend(store.containing_all(&cwd.join(path)));
            }
        }
    }
    places
}

/// The targets an se write tool names: `target` (`write`, `edit`, `mkdir`,
/// `remove`, `replace`), `destination` (`copy`), `source` and `destination`
/// (`move`), the patch's files below `target` (`apply_patch`).
pub(super) fn se_targets(name: &str, tool_input: &Value) -> Vec<String> {
    let field = |key: &str| text(tool_input, key).map(str::to_owned);
    match name {
        "copy" => field("destination").into_iter().collect(),
        "move" => [field("source"), field("destination")]
            .into_iter()
            .flatten()
            .collect(),
        "apply_patch" => {
            let base = text(tool_input, "target");
            patch_raw_paths(tool_input)
                .unwrap_or_default()
                .into_iter()
                .map(|path| match base {
                    Some(base) if !own_spelling(&path) => {
                        format!("{}/{path}", base.trim_end_matches(['/', '\\']))
                    }
                    _ => path,
                })
                .collect()
        }
        _ => field("target").into_iter().collect(),
    }
}

/// The project places of an se target: a `project://` locator of a
/// registered project, or an absolute local path; nothing else.
pub(super) fn se_places(store: &ProjectStore, target: &str) -> Vec<(ProjectRecord, String)> {
    if project::is_project_locator(target) {
        let Ok(locator) = project::parse_locator(target) else {
            return Vec::new();
        };
        let (Ok(record), Some(relative)) = (
            store.find(&locator.project),
            project::normalize(&locator.path),
        ) else {
            return Vec::new();
        };
        return vec![(record, relative)];
    }
    let path = Path::new(target);
    if path.is_absolute() {
        store.containing_all(path)
    } else {
        Vec::new()
    }
}

fn own_spelling(path: &str) -> bool {
    path.starts_with('/') || path.starts_with('\\') || path.contains(':')
}

fn text<'v>(value: &'v Value, key: &str) -> Option<&'v str> {
    value[key].as_str().filter(|text| !text.trim().is_empty())
}
