//! Linux and Android facts of the mask lists: system configuration of the
//! agent hosts (Claude Code managed settings under `/etc/claude-code`,
//! Codex system configuration under `/etc/codex`; reference
//! docs/refs/agenten-sperre-elevation-2026-11-28.md §1.7 and §2.1), the
//! program names of an installation. Paths are case-sensitive.
use std::path::PathBuf;

pub(super) const CASE_INSENSITIVE_PATHS: bool = false;

/// The programs of an installation (`install-linux.sh`, the updater's
/// payload names `updater/os/linux_os.rs`, the MCP launcher
/// `mcp_launcher/os/linux_os`): `se`, the MCP launcher, the desktop app and
/// the updater, each under its file name and the name of older packages.
pub(super) const INSTALLED_PROGRAMS: &[&str] = &[
    "se",
    "se-mcp-launcher",
    "smart_explorer",
    "Smart Explorer",
    "smart_explorer_updater",
    "Smart Explorer Updater",
];

/// Paths are written as the kernel resolves them.
pub(super) fn plain_path(path: PathBuf) -> PathBuf {
    path
}

pub(super) fn system_agent_config_dirs() -> Vec<PathBuf> {
    vec![
        PathBuf::from("/etc/claude-code"),
        PathBuf::from("/etc/codex"),
    ]
}

/// Text markers without a file path (none on Linux).
pub(super) fn text_markers() -> Vec<(&'static str, PathBuf)> {
    Vec::new()
}
