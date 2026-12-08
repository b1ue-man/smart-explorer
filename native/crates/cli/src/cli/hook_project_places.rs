//! Which project places a tool call names (split from `hook_project.rs`):
//! the files a host write tool changes, the targets an se write tool names
//! and whether a project path lies in a work folder (plan 2026-12-08 C4
//! „Stellen Host-Hooks“, C6 (b), (c)).
use crate::project::{self, Change, ProjectRecord, ProjectStore};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// Header lines of an `apply_patch` patch that name a file it changes.
const PATCH_HEADERS: [&str; 4] = [
    "*** Add File:",
    "*** Update File:",
    "*** Delete File:",
    "*** Move to:",
];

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

/// The projects and project paths of the files a host write tool changes;
/// relative paths are taken from the input's `cwd` (else this process's).
pub(super) fn host_places(
    store: &ProjectStore,
    input: &Value,
    tool: &str,
) -> Vec<(ProjectRecord, String)> {
    let tool_input = &input["tool_input"];
    let field = |key: &str| text(tool_input, key).map(str::to_owned);
    let targets: Vec<String> = match tool {
        "Write" | "Edit" | "MultiEdit" => field("file_path").into_iter().collect(),
        "NotebookEdit" => field("notebook_path").into_iter().collect(),
        "apply_patch" => patch_paths(tool_input),
        _ => Vec::new(),
    };
    let cwd = input["cwd"]
        .as_str()
        .filter(|cwd| !cwd.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::current_dir().ok());
    let mut places = Vec::new();
    for target in targets {
        let path = Path::new(&target);
        let path = if path.is_absolute() {
            path.to_path_buf()
        } else if let Some(cwd) = &cwd {
            cwd.join(path)
        } else {
            continue;
        };
        places.extend(store.containing_all(&path));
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
            patch_paths(tool_input)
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

/// A patch path with its own target spelling (absolute, a drive, a saved
/// connection, a Share peer or a URL such as `project://…`), as the se
/// `apply_patch` reads it.
fn own_spelling(path: &str) -> bool {
    path.starts_with('/') || path.starts_with('\\') || path.contains(':')
}

fn text<'v>(value: &'v Value, key: &str) -> Option<&'v str> {
    value[key].as_str().filter(|text| !text.trim().is_empty())
}

/// The files an `apply_patch` patch names (`command`, `input` or `patch`, a
/// text or a list of texts).
fn patch_paths(tool_input: &Value) -> Vec<String> {
    let patch = match ["command", "input", "patch"]
        .iter()
        .find_map(|field| tool_input.get(*field))
    {
        Some(Value::String(patch)) => patch.clone(),
        Some(Value::Array(parts)) => parts
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join("\n"),
        _ => return Vec::new(),
    };
    patch
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            PATCH_HEADERS
                .iter()
                .find_map(|header| line.strip_prefix(header))
                .map(str::trim)
                .filter(|path| !path.is_empty())
                .map(str::to_owned)
        })
        .collect()
}
