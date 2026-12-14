//! Path forms the `se hook` decision checks (`hook_paths.rs`,
//! `hook_project_places.rs`, `hook_project_protect.rs`): text arguments read
//! as local paths, `~`, `cwd`, `..` and link resolution via
//! `crate::project::path_id`, single `apply_patch` header parser, and path
//! comparison (on Windows without case).
use serde_json::Value;
use std::path::{Component, Path, PathBuf};

/// Header lines of an `apply_patch` patch that name a file it changes.
const PATCH_HEADERS: [&str; 4] = [
    "*** Add File:",
    "*** Update File:",
    "*** Delete File:",
    "*** Move to:",
];

pub(super) fn strings<'v>(value: &'v Value, out: &mut Vec<&'v str>) {
    match value {
        Value::String(text) => out.push(text),
        Value::Array(items) => items.iter().for_each(|item| strings(item, out)),
        Value::Object(fields) => fields.values().for_each(|item| strings(item, out)),
        _ => {}
    }
}

/// Single shared `apply_patch` header parser for Claude/Codex/AGY hooks
/// (`command`, `input`, `patch`, `Patch`, as string or string array).
pub(in crate::cli::hook) fn patch_raw_paths(input: &Value) -> Result<Vec<String>, &'static str> {
    let patch = match ["command", "input", "patch", "Patch"]
        .iter()
        .find_map(|field| input.get(*field))
    {
        Some(Value::String(patch)) => patch.clone(),
        Some(Value::Array(parts)) => parts
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join("\n"),
        _ => return Err("carries no patch"),
    };
    let paths: Vec<String> = patch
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
        .collect();
    if paths.is_empty() {
        return Err("names no file in its patch headers");
    }
    Ok(paths)
}

/// A text argument read as a local path: absolute, `~`, drive or UNC path,
/// `file:` URL or a relative path with a separator; one line, no other URL.
pub(super) fn local_path(text: &str) -> Option<PathBuf> {
    let text = text.trim();
    if text.is_empty() || text.len() > 4096 || text.contains(['\n', '\r', '\0']) {
        return None;
    }
    if text
        .get(..5)
        .is_some_and(|scheme| scheme.eq_ignore_ascii_case("file:"))
    {
        return file_url(&text[5..]);
    }
    if text.contains("://") {
        return None;
    }
    let bytes = text.as_bytes();
    let drive = bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'/' | b'\\');
    (drive || text == "~" || text.contains(['/', '\\'])).then(|| PathBuf::from(text))
}

/// The path of a `file:` URL (after the scheme), percent-decoded.
fn file_url(rest: &str) -> Option<PathBuf> {
    let rest = rest.split(['?', '#']).next().unwrap_or_default();
    let path = match rest.strip_prefix("//") {
        Some(after) => match after.strip_prefix("localhost") {
            Some(local) if local.is_empty() || local.starts_with('/') => local.to_string(),
            _ if after.starts_with('/') => after.to_string(),
            _ => format!("//{after}"),
        },
        None => rest.to_string(),
    };
    let decoded = percent_decode(&path);
    let bytes = decoded.as_bytes();
    let drive =
        bytes.len() >= 3 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && bytes[2] == b':';
    let decoded = if drive {
        decoded[1..].to_string()
    } else {
        decoded
    };
    (!decoded.is_empty()).then(|| PathBuf::from(decoded))
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let hex = bytes
            .get(index + 1..index + 3)
            .and_then(|pair| std::str::from_utf8(pair).ok())
            .and_then(|pair| u8::from_str_radix(pair, 16).ok());
        match (bytes[index], hex) {
            (b'%', Some(byte)) => {
                out.push(byte);
                index += 3;
            }
            (byte, _) => {
                out.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub(super) fn is_rooted(path: &Path) -> bool {
    path.has_root()
        || path.is_absolute()
        || matches!(path.components().next(), Some(Component::Normal(name)) if name == "~")
}

/// The checked forms of `path`: lexical (`~` expanded, joined to `cwd`,
/// `.`/`..` removed) and, when it differs, link-resolved via the single
/// Engine `path_id` resolver (`resolve_best_effort`, plan T1-09 / R2-I).
pub(super) fn locate(path: &Path, cwd: Option<&Path>) -> Option<Vec<PathBuf>> {
    let path = expand_home(path);
    let joined = match cwd {
        _ if path.is_absolute() => path,
        Some(cwd) => cwd.join(path),
        None if path.has_root() => path,
        None => return None,
    };
    let lexical = normalize(&joined);
    let mut located = vec![lexical];
    let resolved = plain(crate::project::path_id::resolve_best_effort(&joined));
    if !located.contains(&resolved) {
        located.push(resolved);
    }
    Some(located)
}

pub(super) fn expand_home(path: &Path) -> PathBuf {
    let mut components = path.components();
    match components.next() {
        Some(Component::Normal(first)) if first == "~" => {
            match std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
                Some(home) => PathBuf::from(home).join(components.as_path()),
                None => path.to_path_buf(),
            }
        }
        _ => path.to_path_buf(),
    }
}

/// Removes `.` and resolves `..` without touching the file system.
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !matches!(out.components().next_back(), Some(Component::Normal(_))) {
                    continue;
                }
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// A Windows verbatim path (`\\?\C:\x`, `\\?\UNC\host\share`) in its usual
/// form, as the hosts and the rules write it.
pub(super) fn plain(path: PathBuf) -> PathBuf {
    let Some(text) = path.to_str() else {
        return path;
    };
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{rest}"));
    }
    match text.strip_prefix(r"\\?\") {
        Some(rest) => PathBuf::from(rest),
        None => path,
    }
}

/// Whether `path` is `base` or lies below it; on Windows without case.
pub(super) fn under(path: &Path, base: &Path) -> bool {
    let mut components = path.components();
    base.components().all(|wanted| {
        components
            .next()
            .is_some_and(|component| same(component, wanted))
    })
}

/// Project configuration of the agent hosts found by name: `settings.json`
/// and `settings.local.json` directly in a folder `.claude`, everything in or
/// named `.codex`, and AGY workspace `hooks.json` files.
pub(super) fn host_setting(path: &Path) -> bool {
    let names: Vec<String> = path
        .components()
        .filter_map(|component| match component {
            Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
            _ => None,
        })
        .map(|name| {
            if cfg!(windows) {
                name.to_lowercase()
            } else {
                name
            }
        })
        .collect();
    if names.iter().any(|name| name == ".codex") {
        return true;
    }
    matches!(
        names.as_slice(),
        [.., folder, file]
            if (folder == ".claude"
                && (file == "settings.json" || file == "settings.local.json"))
                || (matches!(
                    folder.as_str(),
                    ".agents" | ".agent" | "_agents" | "_agent"
                ) && file == "hooks.json")
    )
}

fn same(a: Component, b: Component) -> bool {
    if cfg!(windows) {
        a.as_os_str().to_string_lossy().to_lowercase()
            == b.as_os_str().to_string_lossy().to_lowercase()
    } else {
        a == b
    }
}
