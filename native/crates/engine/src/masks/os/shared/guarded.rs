//! Guarded paths (plan S1, K3): the se app data (with the mask store and
//! the secret store), the configuration of the agent hosts that carries
//! the lockdown hooks (Claude Code settings, plugins and managed settings,
//! Codex `config.toml`, `requirements.toml` and hooks) and se's own
//! installation (plan part E, gap 3: the programs the hooks and the MCP
//! start run). se tools refuse them for agents; the se shell refuses
//! commands that name them. `refers_to_guarded` reads command text: it is a
//! best-effort word check (quotes removed, separators unified), the
//! integrity guard stays the enforcement for the mask store.
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use super::platform;

/// Environment variables whose value may prefix a guarded path in a
/// command (`$HOME/.claude`, `%APPDATA%\smart_explorer`, …).
const PATH_VARIABLES: &[&str] = &[
    "HOME",
    "USERPROFILE",
    "APPDATA",
    "LOCALAPPDATA",
    "XDG_DATA_HOME",
    "CLAUDE_CONFIG_DIR",
    "CODEX_HOME",
    "PROGRAMDATA",
    "PROGRAMFILES",
];

/// Project-level host settings that can switch hooks off or change them
/// (`disableAllHooks`, Codex hooks); matched wherever they appear.
const HOST_SETTING_TAILS: &[&str] = &[
    ".claude/settings.json",
    ".claude/settings.local.json",
    ".claude.json",
    ".codex/config.toml",
    ".codex/hooks.json",
    ".codex/requirements.toml",
];

/// The project-level host settings the mask lock guards wherever they
/// appear (relative paths with `/`); Project Sync never transfers them
/// (plan docs/plaene/2026-12-08-project-sync C3, `fixed`).
pub fn host_setting_tails() -> &'static [&'static str] {
    HOST_SETTING_TAILS
}

/// Every guarded path of this user and host.
pub fn guarded_paths() -> Vec<PathBuf> {
    let mut paths = vec![crate::support_dirs::app_data_dir()];
    let home = crate::support_dirs::home_dir();
    match env_path("CLAUDE_CONFIG_DIR") {
        Some(dir) => {
            paths.push(dir.join(".claude.json"));
            paths.push(dir);
        }
        None => {
            if let Some(home) = &home {
                paths.push(home.join(".claude"));
            }
        }
    }
    if let Some(home) = &home {
        paths.push(home.join(".claude.json"));
    }
    match env_path("CODEX_HOME") {
        Some(dir) => paths.push(dir),
        None => {
            if let Some(home) = &home {
                paths.push(home.join(".codex"));
            }
        }
    }
    paths.extend(platform::system_agent_config_dirs());
    paths.extend(installation_places());
    paths.sort();
    paths.dedup();
    paths
}

/// The guarded paths closed to reading as well: se's app data (mask store,
/// secret store, sessions) and its installation. The agent hosts'
/// configuration is only closed to changes: reading it (masked, through
/// the se tools) cannot weaken the hooks, and the hosts keep their own tool
/// results, plans and skills there (user 2026-11-30: the se tools must work
/// like the agent's own tools; Claude Code moves a large tool result into a
/// file under `~/.claude` that the agent could not open).
pub fn read_guarded_paths() -> Vec<PathBuf> {
    let mut paths = vec![crate::support_dirs::app_data_dir()];
    paths.extend(installation_places());
    paths.sort();
    paths.dedup();
    paths
}

/// Smart Explorer's own installation and launcher paths (reused by both the
/// mask lockdown and project folder protection; plan R2-B, T1-15).
pub fn installation_paths() -> Vec<PathBuf> {
    installation_places()
}

/// System-wide agent host managed-configuration directories on this platform
/// (reused by both the mask lockdown and project folder protection; plan R2-B).
pub fn host_managed_dirs() -> Vec<PathBuf> {
    platform::system_agent_config_dirs()
}

/// se's own installation as seen from the running program, decided once
/// per process (the image of a process does not move).
fn installation_places() -> Vec<PathBuf> {
    static PLACES: OnceLock<Vec<PathBuf>> = OnceLock::new();
    PLACES
        .get_or_init(|| match std::env::current_exe() {
            Ok(image) => installation_places_for(&image),
            Err(_) => Vec::new(),
        })
        .clone()
}

/// The places of the installation `image` belongs to:
///
/// - a managed installation (`mcp_launcher::Installation`, made by the
///   Windows installer, `install-linux.sh` and the updater): its whole
///   root, which holds `se`, the desktop app, the updater, the MCP
///   launchers and runtimes and the installation's state under `mcp/`; the
///   root is also taken when the manifest cannot be read (an installation
///   being removed or repaired), from the layout alone;
/// - otherwise (a copy of `se` beside the app, a build folder): the image
///   itself and the program names of an installation beside it, existing or
///   not, because the updater decides from these names what it replaces.
///   The folder itself stays usable (it may be `/usr/local/bin`).
pub(crate) fn installation_places_for(image: &Path) -> Vec<PathBuf> {
    let image = std::fs::canonicalize(image).unwrap_or_else(|_| image.to_path_buf());
    if let Some(root) = managed_root(&image) {
        return vec![platform::plain_path(root)];
    }
    let mut places = vec![platform::plain_path(image.clone())];
    if let Some(dir) = image.parent() {
        places.extend(
            platform::INSTALLED_PROGRAMS
                .iter()
                .map(|name| platform::plain_path(dir.join(name))),
        );
    }
    places.sort();
    places.dedup();
    places
}

/// The root of the managed installation `image` lies in.
fn managed_root(image: &Path) -> Option<PathBuf> {
    if let Ok(Some(installation)) = crate::mcp_launcher::Installation::for_image(image) {
        return Some(installation.root);
    }
    let parent = image.parent()?;
    // A generation's image: `<root>/mcp/{runtimes,launchers}/<sha256>/<program>`.
    let category = parent.parent();
    let mcp = category.and_then(Path::parent);
    if named(category, &["runtimes", "launchers"]) && named(mcp, &["mcp"]) {
        return mcp.and_then(Path::parent).map(Path::to_path_buf);
    }
    // The installed `se` (or app, updater) beside the installation's `mcp/`.
    parent.join("mcp").is_dir().then(|| parent.to_path_buf())
}

/// Whether the last component of `path` is one of `names`.
fn named(path: Option<&Path>, names: &[&str]) -> bool {
    path.and_then(Path::file_name)
        .and_then(|name| name.to_str())
        .is_some_and(|name| names.contains(&name))
}

/// Whether `text` names any path in `paths` in absolute form, behind `~`, or
/// behind known environment variables, with quotes stripped and word boundaries
/// respected (shared by the mask lockdown and project folder protection).
pub fn refers_to_any_path(text: &str, paths: &[PathBuf]) -> Option<PathBuf> {
    let variants = [normalize(text), normalize(&strip_quotes(text))];
    for path in paths {
        for form in forms(path) {
            if variants.iter().any(|v| contains_bounded(v, &form, false)) {
                return Some(path.clone());
            }
        }
    }
    None
}

/// The guarded path a command line or path text names, if any: absolute
/// forms, forms behind `~` and environment variables, the names `.claude`,
/// `.claude.json`, `.codex` as a path component anywhere (project settings
/// too), `smart_explorer` next to a separator, and per-OS markers (the
/// Claude Code policy key in the Windows registry).
pub fn refers_to_guarded(text: &str) -> Option<PathBuf> {
    let guarded = guarded_paths();
    if let Some(found) = refers_to_any_path(text, &guarded) {
        return Some(found);
    }
    let variants = [normalize(text), normalize(&strip_quotes(text))];
    for tail in HOST_SETTING_TAILS {
        if variants
            .iter()
            .any(|v| contains_bounded(v, &fold_case(tail), false))
        {
            return Some(PathBuf::from(tail));
        }
    }
    let app = fold_case("smart_explorer");
    if variants.iter().any(|v| contains_bounded(v, &app, true)) {
        return Some(crate::support_dirs::app_data_dir());
    }
    for (marker, path) in platform::text_markers() {
        if variants.iter().any(|v| v.contains(&fold_case(marker))) {
            return Some(path);
        }
    }
    None
}

/// A guarded path that `path` lies in, or that lies in `path` (a walk of a
/// parent folder would reach it). Lexical and, where the path exists,
/// after resolving links.
pub fn guarded_overlap(path: &Path) -> Option<PathBuf> {
    let candidates = [Some(path.to_path_buf()), resolve_existing(path)];
    for guarded in guarded_paths() {
        let guarded_forms = [Some(guarded.clone()), resolve_existing(&guarded)];
        for candidate in candidates.iter().flatten() {
            for form in guarded_forms.iter().flatten() {
                let a = normalize(&candidate.to_string_lossy());
                let b = normalize(&form.to_string_lossy());
                if is_within(&a, &b) || is_within(&b, &a) {
                    return Some(guarded.clone());
                }
            }
        }
    }
    None
}

fn is_within(inner: &str, outer: &str) -> bool {
    let outer = outer.trim_end_matches('/');
    inner == outer || inner.starts_with(&format!("{outer}/"))
}

/// Delegates to the single Engine-OS `path_id` resolver (plan R2-I).
fn resolve_existing(path: &Path) -> Option<PathBuf> {
    let resolved = crate::project::path_id::resolve_best_effort(path);
    (resolved != path).then_some(resolved)
}

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

/// The written forms of `path`: absolute and behind `~` or a variable.
fn forms(path: &Path) -> Vec<String> {
    let absolute = normalize(&path.to_string_lossy());
    let mut forms = vec![absolute.clone()];
    if let Some(home) = crate::support_dirs::home_dir() {
        let home = normalize(&home.to_string_lossy());
        if let Some(rest) = strip_dir(&absolute, &home) {
            forms.push(format!("~{rest}"));
        }
    }
    for name in PATH_VARIABLES {
        let Some(value) = env_path(name) else {
            continue;
        };
        let value = normalize(&value.to_string_lossy());
        let Some(rest) = strip_dir(&absolute, &value) else {
            continue;
        };
        for prefix in [
            format!("${name}"),
            format!("${{{name}}}"),
            format!("%{name}%"),
            format!("$env:{name}"),
        ] {
            forms.push(format!("{}{rest}", fold_case(&prefix)));
        }
    }
    forms
}

/// `/rest` when `path` is `dir` or below it.
fn strip_dir<'a>(path: &'a str, dir: &str) -> Option<&'a str> {
    let dir = dir.trim_end_matches('/');
    if dir.is_empty() {
        return None;
    }
    let rest = path.strip_prefix(dir)?;
    (rest.is_empty() || rest.starts_with('/')).then_some(rest)
}

fn fold_case(text: &str) -> String {
    if platform::CASE_INSENSITIVE_PATHS {
        text.to_lowercase()
    } else {
        text.to_string()
    }
}

/// Separators unified to `/`, repeated `/` and `/./` collapsed, case folded
/// where the file system ignores case.
pub(crate) fn normalize(text: &str) -> String {
    let unified: String = text
        .chars()
        .map(|c| if c == '\\' { '/' } else { c })
        .collect();
    let mut out = String::with_capacity(unified.len());
    for c in fold_case(&unified).chars() {
        if c == '/' && out.ends_with('/') {
            continue;
        }
        out.push(c);
        if out.ends_with("/./") {
            out.truncate(out.len() - 2);
        }
    }
    out
}

fn strip_quotes(text: &str) -> String {
    text.chars()
        .filter(|c| !matches!(c, '"' | '\'' | '`'))
        .collect()
}

fn is_path_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '-' | '.')
}

/// `needle` occurs in `hay` as a whole path piece: no path character right
/// before it (a `/` before is allowed only for relative names, which start
/// with `.` or are `smart_explorer`), none right after (a `/` after is
/// fine). With `need_separator`, a `/` must touch one side.
fn contains_bounded(hay: &str, needle: &str, need_separator: bool) -> bool {
    if needle.is_empty() {
        return false;
    }
    let absolute = needle.starts_with('/')
        || needle.starts_with('~')
        || needle.starts_with('$')
        || needle.starts_with('%')
        || needle.as_bytes().get(1) == Some(&b':');
    let mut from = 0;
    while let Some(found) = hay[from..].find(needle) {
        let start = from + found;
        let end = start + needle.len();
        let before = hay[..start].chars().next_back();
        let after = hay[end..].chars().next();
        let before_ok = match before {
            None => true,
            Some('/') => !absolute,
            Some(c) => !is_path_char(c),
        };
        let after_ok = after.is_none_or(|c| !is_path_char(c));
        let touches_separator = before == Some('/') || after == Some('/');
        if before_ok && after_ok && (!need_separator || touches_separator) {
            return true;
        }
        from = start + needle.len().max(1);
        while !hay.is_char_boundary(from) {
            from += 1;
        }
    }
    false
}
