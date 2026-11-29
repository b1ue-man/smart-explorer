//! Path decision of `se hook` while the mask rules are known (plan
//! 2026-11-29 D4, C5): a tool call is refused only when it reaches a file in
//! a protected folder. File tools are checked by their path fields, relative
//! to the hook input's `cwd`, `..` removed lexically and links resolved as far
//! as the path exists (both forms are checked); recursive tools (Glob, Grep,
//! Codex `grep_files` and `list_dir`) also when a protected folder lies below
//! their root. Codex `apply_patch` is checked by the files its patch headers
//! name. Every other tool (foreign MCP tools included) runs unless one of its
//! text arguments is a local path in a protected folder. Shells stay refused
//! as a whole (`hook_policy::shell_reason`): a shell can open any file
//! without naming it, and the user rejects a hook that searches commands
//! (plan 2026-11-29 S2). The se app data stay closed to reading and writing,
//! the se installation to writing.
#[path = "hook_paths_resolve.rs"]
mod resolve;

use super::hook_policy::{self, Decision, HookHost};
use resolve::{host_setting, is_rooted, local_path, locate, plain, strings, under};
use serde_json::Value;
use std::path::{Component, Path, PathBuf};

/// The protection rules as the decision needs them; the mask store provides
/// them (`crate::masks::LockRules`), the tests a stand-in.
pub(super) trait Locks {
    /// Whether `path` lies in a protected folder.
    fn locks(&self, path: &Path) -> bool;
    /// Whether `path` or a folder below it is protected.
    fn locks_within(&self, path: &Path) -> bool;
}

impl Locks for crate::masks::LockRules {
    fn locks(&self, path: &Path) -> bool {
        crate::masks::LockRules::locks(self, path)
    }
    fn locks_within(&self, path: &Path) -> bool {
        crate::masks::LockRules::locks_within(self, path)
    }
}

/// Rules plus the areas closed while the lockdown is on.
pub(super) struct Areas<'a> {
    rules: &'a dyn Locks,
    /// se app data (mask store, plugin files, allowed servers): no access.
    app_data: Vec<PathBuf>,
    /// se installation and program: no writes.
    install: Vec<PathBuf>,
    /// Agent host configuration (hooks, permissions, plugins): no writes,
    /// so no agent turns the hook off. Project settings are matched by name
    /// (`resolve::host_setting`).
    config: Vec<PathBuf>,
}

impl<'a> Areas<'a> {
    pub(super) fn new(rules: &'a dyn Locks, app_data: Vec<PathBuf>, install: Vec<PathBuf>) -> Self {
        Self {
            rules,
            app_data,
            install,
            config: Vec::new(),
        }
    }

    /// The same areas with the agent host configuration `config`.
    pub(super) fn with_config(mut self, config: Vec<PathBuf>) -> Self {
        self.config = config;
        self
    }

    /// Areas of this device: `<app data>`, the managed installation root
    /// (`Installation::current`) and the running se program.
    pub(super) fn current(rules: &'a dyn Locks) -> Self {
        let mut app_data = Vec::new();
        with_canonical(&mut app_data, crate::support_dirs::app_data_dir());
        let mut install = Vec::new();
        if let Ok(Some(installation)) = crate::mcp_launcher::Installation::current() {
            with_canonical(&mut install, installation.root.clone());
        }
        if let Ok(exe) = std::env::current_exe() {
            with_canonical(&mut install, exe);
        }
        Self::new(rules, app_data, install).with_config(host_configuration())
    }

    fn refusal(&self, path: &Path, reach: Reach, access: Access) -> Option<Why> {
        if self
            .app_data
            .iter()
            .any(|area| under(path, area) || (reach == Reach::Within && under(area, path)))
        {
            return Some(Why::AppData);
        }
        if access == Access::Write && self.install.iter().any(|area| under(path, area)) {
            return Some(Why::Install);
        }
        if access == Access::Write
            && (host_setting(path) || self.config.iter().any(|area| under(path, area)))
        {
            return Some(Why::HostConfig);
        }
        if self.rules.locks(path) {
            return Some(Why::Locked);
        }
        if reach == Reach::Within && self.rules.locks_within(path) {
            return Some(Why::ContainsLocked);
        }
        None
    }
}

/// Configuration of Claude Code and Codex on this device: `~/.claude/`
/// (and `CLAUDE_CONFIG_DIR`), `~/.claude.json`, the managed settings folder
/// and the Codex `requirements.toml`, `$CODEX_HOME` and `~/.codex/`.
fn host_configuration() -> Vec<PathBuf> {
    let mut config = Vec::new();
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .filter(|home| !home.is_empty())
        .map(PathBuf::from);
    if let Some(home) = &home {
        for path in [".claude", ".claude.json", ".codex"] {
            with_canonical(&mut config, home.join(path));
        }
    }
    for variable in ["CLAUDE_CONFIG_DIR", "CODEX_HOME"] {
        if let Some(dir) = std::env::var_os(variable).filter(|dir| !dir.is_empty()) {
            with_canonical(&mut config, PathBuf::from(dir));
        }
    }
    // `<ClaudeCode>/managed-settings.d/<file>`: the whole `<ClaudeCode>`
    // folder, which also holds `managed-settings.json`.
    let dropin = super::hook_managed::claude_dropin();
    match dropin.parent().and_then(Path::parent) {
        Some(folder) => with_canonical(&mut config, folder.to_path_buf()),
        None => with_canonical(&mut config, dropin),
    }
    with_canonical(&mut config, super::hook_managed::codex_requirements());
    config
}

fn with_canonical(list: &mut Vec<PathBuf>, path: PathBuf) {
    if let Ok(canonical) = std::fs::canonicalize(&path) {
        let canonical = plain(canonical);
        if canonical != path {
            list.push(canonical);
        }
    }
    list.push(path);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Reach {
    /// The path itself.
    Exact,
    /// The path and everything below it.
    Within,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Access {
    Read,
    Write,
}

enum Why {
    Locked,
    ContainsLocked,
    AppData,
    Install,
    HostConfig,
}

/// One path a tool call reaches, before resolution.
struct Target {
    path: PathBuf,
    reach: Reach,
    access: Access,
}

impl Target {
    fn new(path: impl Into<PathBuf>, reach: Reach, access: Access) -> Self {
        Self {
            path: path.into(),
            reach,
            access,
        }
    }
}

/// Decides one `PreToolUse` input of `host` against `areas`.
pub(super) fn decide(
    host: HookHost,
    input: &Value,
    areas: &Areas<'_>,
    allowed_servers: &[String],
) -> Decision {
    let Some(tool) = input.get("tool_name").and_then(Value::as_str) else {
        return Decision::Deny(
            "Smart Explorer agent lockdown: the tool call names no tool; it is blocked.".into(),
        );
    };
    let tool_input = input.get("tool_input").unwrap_or(&Value::Null);
    let cwd = input
        .get("cwd")
        .and_then(Value::as_str)
        .filter(|cwd| !cwd.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::current_dir().ok());
    let check = Check {
        host,
        tool,
        areas,
        cwd: cwd.as_deref(),
    };
    if tool.starts_with("mcp__") {
        if hook_policy::mcp_trusted(host, tool, input, allowed_servers) {
            return Decision::Allow;
        }
        return check.arguments(tool_input);
    }
    if hook_policy::is_safe(host, tool) {
        return Decision::Allow;
    }
    if tool == "WebFetch" {
        return hook_policy::web_fetch(tool_input);
    }
    if hook_policy::is_shell(tool) {
        return Decision::Deny(hook_policy::shell_reason(host, tool));
    }
    match targets(tool, tool_input) {
        Some(Ok(targets)) => check.targets(&targets),
        Some(Err(reason)) => Decision::Deny(format!(
            "Smart Explorer agent lockdown: `{tool}` {reason}, so its paths cannot be checked; it is blocked."
        )),
        None => check.arguments(tool_input),
    }
}

fn text<'v>(input: &'v Value, fields: &[&str]) -> Option<&'v str> {
    fields
        .iter()
        .find_map(|field| input.get(*field).and_then(Value::as_str))
        .filter(|text| !text.trim().is_empty())
}

/// Paths of the file tools of both hosts; `None` for every other tool.
fn targets(tool: &str, input: &Value) -> Option<Result<Vec<Target>, String>> {
    use Access::{Read, Write};
    use Reach::{Exact, Within};
    let required = |fields: &[&str], access| {
        text(input, fields)
            .map(|path| vec![Target::new(path, Exact, access)])
            .ok_or_else(|| format!("names no `{}`", fields.first().copied().unwrap_or("path")))
    };
    let root =
        |fields: &[&str], reach| vec![Target::new(text(input, fields).unwrap_or("."), reach, Read)];
    Some(match tool {
        "Read" => required(&["file_path"], Read),
        "NotebookRead" => required(&["notebook_path"], Read),
        "Write" | "Edit" | "MultiEdit" => required(&["file_path"], Write),
        "NotebookEdit" => required(&["notebook_path"], Write),
        "read_file" => required(&["file_path", "path"], Read),
        "view_image" => required(&["path"], Read),
        "LS" => Ok(root(&["path"], Exact)),
        // Without a file an LSP query covers the workspace.
        "LSP" => Ok(match text(input, &["filePath", "file_path"]) {
            Some(path) => vec![Target::new(path, Exact, Read)],
            None => root(&[], Within),
        }),
        "Grep" | "grep_files" => Ok(root(&["path"], Within)),
        "list_dir" => {
            let flat = input.get("depth").and_then(Value::as_u64) == Some(1);
            Ok(root(
                &["dir_path", "path"],
                if flat { Exact } else { Within },
            ))
        }
        "Glob" => text(input, &["pattern"])
            .map(|pattern| {
                let base = text(input, &["path"]);
                vec![Target::new(glob_root(pattern, base), Within, Read)]
            })
            .ok_or_else(|| "names no `pattern`".to_string()),
        "apply_patch" => patch_targets(input),
        _ => return None,
    })
}

/// The folder a glob pattern can reach: its literal leading components below
/// `base`, raised by every `..` after the first wildcard.
fn glob_root(pattern: &str, base: Option<&str>) -> PathBuf {
    let pattern = Path::new(pattern);
    let mut root = if is_rooted(pattern) {
        PathBuf::new()
    } else {
        PathBuf::from(base.unwrap_or("."))
    };
    let mut wild = false;
    let mut climb = 0;
    for component in pattern.components() {
        if wild {
            climb += usize::from(component == Component::ParentDir);
            continue;
        }
        if let Component::Normal(name) = component {
            if name.to_string_lossy().contains(['*', '?', '[', '{']) {
                wild = true;
                continue;
            }
        }
        root.push(component.as_os_str());
    }
    for _ in 0..climb {
        root.push("..");
    }
    root
}

const PATCH_HEADERS: [&str; 4] = [
    "*** Add File:",
    "*** Update File:",
    "*** Delete File:",
    "*** Move to:",
];

/// Files a Codex `apply_patch` names (`{"command": <patch>}`).
fn patch_targets(input: &Value) -> Result<Vec<Target>, String> {
    let patch = match ["command", "input", "patch"]
        .iter()
        .find_map(|field| input.get(*field))
    {
        Some(Value::String(patch)) => patch.clone(),
        Some(Value::Array(parts)) => parts
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join("\n"),
        _ => return Err("carries no patch".into()),
    };
    let targets: Vec<Target> = patch
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            PATCH_HEADERS
                .iter()
                .find_map(|header| line.strip_prefix(header))
                .map(str::trim)
                .filter(|path| !path.is_empty())
        })
        .map(|path| Target::new(path, Reach::Exact, Access::Write))
        .collect();
    if targets.is_empty() {
        return Err("names no file in its patch headers".into());
    }
    Ok(targets)
}

struct Check<'c> {
    host: HookHost,
    tool: &'c str,
    areas: &'c Areas<'c>,
    cwd: Option<&'c Path>,
}

impl Check<'_> {
    fn targets(&self, targets: &[Target]) -> Decision {
        for target in targets {
            let Some(located) = locate(&target.path, self.cwd) else {
                return Decision::Deny(format!(
                    "Smart Explorer agent lockdown: `{}` names the relative path `{}` without a working directory; it is blocked.",
                    self.tool,
                    target.path.display()
                ));
            };
            if let Some(reason) = self.refuse(&located, target.reach, target.access) {
                return Decision::Deny(reason);
            }
        }
        Decision::Allow
    }

    /// Every text argument that is a local path, read access to it.
    fn arguments(&self, input: &Value) -> Decision {
        let mut texts = Vec::new();
        strings(input, &mut texts);
        for text in texts {
            let Some(path) = local_path(text) else {
                continue;
            };
            let Some(located) = locate(&path, self.cwd) else {
                continue;
            };
            if let Some(reason) = self.refuse(&located, Reach::Exact, Access::Read) {
                return Decision::Deny(reason);
            }
        }
        Decision::Allow
    }

    fn refuse(&self, located: &[PathBuf], reach: Reach, access: Access) -> Option<String> {
        located.iter().find_map(|path| {
            let why = self.areas.refusal(path, reach, access)?;
            Some(self.reason(&why, path))
        })
    }

    fn reason(&self, why: &Why, path: &Path) -> String {
        let (tool, path) = (self.tool, path.display());
        let instead = hook_policy::instead(self.host, self.tool);
        match why {
            Why::Locked => format!(
                "Smart Explorer agent lockdown: `{tool}` would access `{path}`, which lies in a folder a mask list protects. Use the Smart Explorer tools instead ({instead}); they mask protected values in every answer."
            ),
            Why::ContainsLocked => format!(
                "Smart Explorer agent lockdown: `{tool}` would search `{path}`, below which lies a folder a mask list protects. Narrow it to a folder outside the protected ones, or use the Smart Explorer tools instead ({instead}); they mask protected values in every answer."
            ),
            Why::AppData => format!(
                "Smart Explorer agent lockdown: `{tool}` would access `{path}` in the Smart Explorer app data (mask store, plugin and lockdown settings), which agents cannot read or change while a mask list protects folders."
            ),
            Why::HostConfig => format!(
                "Smart Explorer agent lockdown: `{tool}` would change `{path}`, a configuration file of the agent host (hooks, permissions, plugins), which agents cannot change while a mask list protects folders; reading it stays possible."
            ),
            Why::Install => format!(
                "Smart Explorer agent lockdown: `{tool}` would change `{path}` in the Smart Explorer installation, which agents cannot change while a mask list protects folders."
            ),
        }
    }
}
