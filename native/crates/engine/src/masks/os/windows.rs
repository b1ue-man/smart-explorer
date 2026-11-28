//! Windows facts of the mask lists: system configuration of the agent
//! hosts (Claude Code managed settings in `%ProgramFiles%\ClaudeCode` and
//! the older `%ProgramData%\ClaudeCode`, the policy key
//! `HKLM\SOFTWARE\Policies\ClaudeCode` and its `HKCU` twin, Codex system
//! configuration in `%ProgramData%\OpenAI\Codex`; reference
//! docs/refs/agenten-sperre-elevation-2026-11-28.md §1.7 and §2.1), the
//! program names of an installation. NTFS names ignore case.
use std::path::{Component, PathBuf, Prefix};

pub(super) const CASE_INSENSITIVE_PATHS: bool = true;

/// The programs of an installation (`installer.nsi`, the updater's payload
/// names `updater/os/windows.rs`, the MCP launcher
/// `mcp_launcher/os/windows`): `se.exe`, the MCP launcher, the desktop app
/// and the updater, each under its file name and the installer's name.
pub(super) const INSTALLED_PROGRAMS: &[&str] = &[
    "se.exe",
    "se-mcp-launcher.exe",
    "smart_explorer.exe",
    "Smart Explorer.exe",
    "smart_explorer_updater.exe",
    "Smart Explorer Updater.exe",
];

/// `path` without the verbatim prefix `canonicalize` adds (`\\?\C:\…` →
/// `C:\…`, `\\?\UNC\server\share\…` → `\\server\share\…`), as commands
/// and tool arguments write it. Other forms stay as they are.
pub(super) fn plain_path(path: PathBuf) -> PathBuf {
    let mut components = path.components();
    let Some(Component::Prefix(prefix)) = components.next() else {
        return path;
    };
    let head = match prefix.kind() {
        Prefix::VerbatimDisk(letter) => format!("{}:", char::from(letter)),
        Prefix::VerbatimUNC(server, share) => format!(
            r"\\{}\{}",
            server.to_string_lossy(),
            share.to_string_lossy()
        ),
        _ => return path,
    };
    let mut plain = PathBuf::from(format!("{head}\\"));
    plain.extend(components.filter(|part| !matches!(part, Component::RootDir)));
    plain
}

pub(super) fn system_agent_config_dirs() -> Vec<PathBuf> {
    let program_files = folder("ProgramFiles", r"C:\Program Files");
    let program_data = folder("ProgramData", r"C:\ProgramData");
    vec![
        program_files.join("ClaudeCode"),
        program_data.join("ClaudeCode"),
        program_data.join("OpenAI").join("Codex"),
    ]
}

/// The Claude Code policy key in the registry (both hives), as written in
/// `reg`/PowerShell commands with `\` unified to `/`.
pub(super) fn text_markers() -> Vec<(&'static str, PathBuf)> {
    vec![(
        "software/policies/claudecode",
        PathBuf::from(r"HKLM\SOFTWARE\Policies\ClaudeCode"),
    )]
}

fn folder(variable: &str, fallback: &str) -> PathBuf {
    std::env::var_os(variable)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(fallback))
}
