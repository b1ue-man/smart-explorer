//! Which project places a tool call names (split from `hook_project.rs`):
//! the files a host write tool changes (Claude Code, Codex, AGY), the targets
//! an se write tool names, and whether a project path lies in a work folder.
//! Shares the single `patch_raw_paths` parser with `hook_paths.rs`.
use super::super::hook_paths::{self, resolve::patch_raw_paths};
use super::super::hook_policy::HookCall;
use crate::project::{self, Change, ProjectRecord, ProjectStore};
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

/// Raw path strings a host write tool names (Claude Code, Codex, or AGY).
pub(in crate::cli::hook) fn host_write_raw_paths(tool: &str, tool_input: &Value) -> Vec<String> {
    let field = |keys: &[&str]| {
        keys.iter()
            .find_map(|key| text(tool_input, key))
            .map(str::to_owned)
    };
    match tool {
        "Write" | "Edit" | "MultiEdit" => field(&["file_path"]).into_iter().collect(),
        "NotebookEdit" => field(&["notebook_path"]).into_iter().collect(),
        "write_file"
        | "edit_file"
        | "write_to_file"
        | "replace_file_content"
        | "multi_replace_file_content" => {
            field(&["Path", "path", "file_path", "TargetFile", "AbsolutePath"])
                .into_iter()
                .collect()
        }
        "apply_patch" => patch_raw_paths(tool_input).unwrap_or_default(),
        _ => Vec::new(),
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

/// Host read/search tool targets `(raw_paths, reach)` for `Strict` mode.
pub(in crate::cli::hook) fn host_read_targets(
    tool: &str,
    input: &Value,
) -> Option<Result<(Vec<String>, crate::project::AccessReach), String>> {
    use crate::project::AccessReach::{Entry, Tree};
    let first = |keys: &[&str]| keys.iter().find_map(|k| text(input, k));
    let req = |keys: &[&str]| {
        first(keys)
            .map(str::to_owned)
            .into_iter()
            .collect::<Vec<_>>()
    };
    let dot = |keys: &[&str]| vec![first(keys).unwrap_or(".").to_string()];
    Some(Ok(match tool {
        "Read" => (req(&["file_path"]), Entry),
        "NotebookRead" => (req(&["notebook_path"]), Entry),
        "read_file" => (req(&["Path", "file_path", "path", "AbsolutePath"]), Entry),
        "view_file" | "view_file_outline" | "view_code_item" => (
            req(&["AbsolutePath", "Path", "path", "file_path", "File"]),
            Entry,
        ),
        "view_image" => (req(&["path", "Path", "AbsolutePath"]), Entry),
        "LS" => (dot(&["path"]), Entry),
        "LSP" => match first(&["filePath", "file_path"]) {
            Some(p) => (vec![p.to_string()], Entry),
            None => (vec![".".to_string()], Tree),
        },
        "Grep" | "grep_files" => (dot(&["path"]), Tree),
        "grep_search" => (dot(&["SearchPath", "path", "Path"]), Tree),
        "find_by_name" => (dot(&["SearchDirectory", "path", "Path"]), Tree),
        "list_dir" => {
            let flat = input.get("depth").and_then(Value::as_u64) == Some(1);
            (
                dot(&["dir_path", "DirectoryPath", "path", "Path"]),
                if flat { Entry } else { Tree },
            )
        }
        "Glob" => {
            let Some(pattern) = first(&["pattern"]) else {
                return Some(Err(
                    "Smart Explorer Projektschutz (`strict`): `Glob` ohne `pattern` blockiert."
                        .into(),
                ));
            };
            let root = hook_paths::glob_root(pattern, first(&["path"]));
            (vec![root.to_string_lossy().into_owned()], Tree)
        }
        _ => return None,
    }))
}
