//! Port-bound shell session protection & job-scope guards for `se mcp`
//! (plan `docs/plaene/2026-12-14-projektordner-schutz/plan.md`, §2.5(3), R2-D).
//!
//! Extracted from `jobs.rs` and `shell_registry.rs` to keep both files well
//! below 500 lines and bind every check directly to the exact `Arc<Port>` and
//! `JobScope` executing the command.
use crate::cli::shell_session::{CommandOutcome, Dialect, OutcomeStatus};
use crate::project::{
    control_planes, evaluate_shell_in_view, evaluate_shell_with_env, inherited_path_vars,
    se_admin_refusal, ProjectProtection, ProtectionSnapshot, ShellDialect, ShellInput,
};
use crate::share::{ExecCommand, ExecShell};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Immutable origin of a persistent shell `Port`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum PortOrigin {
    /// Opened by this `se mcp` server on this local device.
    LocalOwned {
        generation: u64,
        attachable: bool,
        elevated: bool,
    },
    /// Opened by this `se mcp` server on a verified SSH remote or Share peer.
    RemoteOwned { target_key: String },
    /// Attached to an external process's session (`sessions attach`).
    AttachedExternal,
}

impl PortOrigin {
    pub(super) fn for_opened(key: &str, generation: u64, attachable: bool) -> Self {
        if key == "local" || key.starts_with("local ") {
            Self::LocalOwned {
                generation,
                attachable,
                elevated: key != "local",
            }
        } else {
            Self::RemoteOwned {
                target_key: key.to_string(),
            }
        }
    }
}

/// Mutable execution state protected by `Port::exec_lock` across check,
/// submission, and result capture (plan R2-D, Tor 2 T2-10: tracks verified
/// inherited + opened port environment and marker-verified CWD).
#[derive(Clone, Debug)]
pub(super) struct PortExecState {
    pub(super) dialect: Option<Dialect>,
    pub(super) verified_cwd: Option<String>,
    pub(super) verified_env: Option<BTreeMap<String, String>>,
    pub(super) env_tainted: bool,
}

const MAX_VERIFIED_PORT_ENV: usize = 48;

impl PortExecState {
    pub(super) fn for_opened(
        origin: &PortOrigin,
        dialect: Option<Dialect>,
        initial_cwd: Option<String>,
        open_env: &BTreeMap<String, String>,
    ) -> Self {
        let verified_cwd = initial_cwd.filter(|c| !c.trim().is_empty());
        let is_posix = dialect == Some(Dialect::Posix);
        match origin {
            PortOrigin::LocalOwned {
                elevated: false, ..
            } if verified_cwd.is_some() => {
                let mut env = inherited_path_vars();
                let pwd_override = is_posix
                    && open_env
                        .keys()
                        .any(|k| k.eq_ignore_ascii_case("PWD") || k.eq_ignore_ascii_case("OLDPWD"));
                for (k, v) in open_env {
                    env.insert(k.clone(), v.clone());
                }
                // Only POSIX maintains process `$PWD` from `cd`; PowerShell `Set-Location`
                // updates `$PWD` (modeled in `scan_shell`), NOT `$env:PWD` (R5-05).
                // Invalidate inherited `OLDPWD` on POSIX ports so stale parent history is never trusted (R7-03).
                if is_posix {
                    env.remove("OLDPWD");
                    if let Some(cwd) = &verified_cwd {
                        env.insert("PWD".into(), cwd.clone());
                    }
                }
                if pwd_override || env.len() > MAX_VERIFIED_PORT_ENV {
                    Self {
                        dialect,
                        verified_cwd,
                        verified_env: None,
                        env_tainted: true,
                    }
                } else {
                    Self {
                        dialect,
                        verified_cwd,
                        verified_env: Some(env),
                        env_tainted: false,
                    }
                }
            }
            PortOrigin::LocalOwned { .. } => Self {
                dialect,
                verified_cwd,
                verified_env: None,
                env_tainted: true,
            },
            PortOrigin::RemoteOwned { .. } => Self {
                dialect,
                verified_cwd,
                verified_env: None,
                env_tainted: false,
            },
            PortOrigin::AttachedExternal => Self {
                dialect,
                verified_cwd: None,
                verified_env: None,
                env_tainted: true,
            },
        }
    }
}

/// Verified execution scope of one MCP job, set by the actual starter
/// (`LocalUnverified` by default = fail-closed for `job_input`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum JobScope {
    LocalUnverified,
    LocalPlain,
    Remote,
    GhostSandbox { view_generation: u64 },
    SnapshotView { view_generation: u64 },
}

/// Checks one local `shell` command (one-shot or pre-open fast-fail) against
/// `snapshot`.
#[allow(clippy::too_many_arguments)]
pub(super) fn check_local_command(
    snapshot: &ProtectionSnapshot,
    command: &ExecCommand,
    shell: Option<ExecShell>,
    cwd: Option<&str>,
    env: &BTreeMap<String, String>,
    stdin: Option<&str>,
    exempt_ghost_root: Option<&str>,
    exempt_view_work_dir: Option<&Path>,
) -> Result<bool, String> {
    let base_dirs: Vec<PathBuf> = match cwd {
        Some(dir) if !dir.trim().is_empty() => vec![PathBuf::from(dir)],
        _ => std::env::current_dir().into_iter().collect(),
    };
    let dialect = shell_dialect_of(shell);
    let input = exec_to_shell_input(command, dialect);
    let (refusal, taints) = evaluate_shell_in_view(
        snapshot,
        input,
        &base_dirs,
        env,
        ProjectProtection::GhostOnly,
        true,
        exempt_ghost_root,
        exempt_view_work_dir,
    );
    if let Some(reason) = refusal {
        return Err(reason);
    }
    if let Some(text) = stdin.filter(|s| !s.is_empty()) {
        check_local_stdin(snapshot, text, exempt_ghost_root, exempt_view_work_dir)?;
    }
    Ok(taints)
}

/// Checks one command immediately before `port.client.submit(...)` while the
/// caller holds `port.exec_lock` on the exact selected `Arc<Port>` (plan R2-D).
#[allow(clippy::too_many_arguments)]
pub(super) fn check_port_command_locked(
    snapshot: &ProtectionSnapshot,
    origin: &PortOrigin,
    state: &PortExecState,
    dialect: Dialect,
    command: &ExecCommand,
    request_cwd: Option<&str>,
    env: &BTreeMap<String, String>,
    stdin: Option<&str>,
) -> Result<bool, String> {
    match origin {
        PortOrigin::RemoteOwned { .. } => Ok(false),
        PortOrigin::AttachedExternal => {
            if let Some(reason) = snapshot.unreadable_reason() {
                return Err(format!(
                    "Smart Explorer Projektschutz (fail-closed): {reason} – angehängte fremde Shell-Sitzung verweigert."
                ));
            }
            if snapshot.is_enforcing() {
                return Err(
                    "Smart Explorer Projektschutz: Befehle in einer fremden angehängten Shell-Sitzung (`sessions attach`) sind bei aktivem Projektschutz verweigert. Nutze einen prüfbaren Einzelaufruf (`shell`) oder ein explizites Remote-Ziel (`exec`)."
                        .into(),
                );
            }
            Ok(false)
        }
        PortOrigin::LocalOwned { attachable, .. } => {
            let sd = match dialect {
                Dialect::Posix => ShellDialect::Posix,
                Dialect::PowerShell => ShellDialect::PowerShell,
            };
            let input = exec_to_shell_input(command, sd);
            let strict_local = snapshot.unreadable_reason().is_some()
                || snapshot.max_effective_level() >= ProjectProtection::GhostOnly;
            if let Some(reason) = snapshot.unreadable_reason() {
                return Err(format!(
                    "Smart Explorer Projektschutz (fail-closed): {reason} – persistente lokale Shell-Sitzung verweigert."
                ));
            }
            if strict_local || snapshot.is_enforcing() {
                if *attachable {
                    return Err(
                        "Smart Explorer Projektschutz: teilbare lokale Shell-Sitzungen (`attachable: true`) sind bei aktivem Projektschutz verweigert. Nutze `shell` ohne `session` oder öffne eine private Sitzung (`attachable: false`)."
                            .into(),
                    );
                }
                if state.env_tainted || state.verified_env.is_none() {
                    return Err(
                        "Smart Explorer Projektschutz: diese lokale Shell-Sitzung enthält ungeprüfte Umgebung/Aliase/Funktionen oder einen vorherigen Fehler (`env_tainted`). Starte für freie Ordner einen neuen prüfbaren `shell`-Einmalaufruf."
                            .into(),
                    );
                }
                if state.verified_cwd.is_none() {
                    return Err(
                        "Smart Explorer Projektschutz: Arbeitsverzeichnis dieser lokalen Shell-Sitzung ist nicht belegt – nutze einen prüfbaren `shell`-Einmalaufruf (auch ein absolutes `cwd` ersetzt keinen belegten Sitzungsstand)."
                            .into(),
                    );
                }
                if dialect == Dialect::Posix
                    && env
                        .keys()
                        .any(|k| k.eq_ignore_ascii_case("PWD") || k.eq_ignore_ascii_case("OLDPWD"))
                {
                    return Err(
                        "Smart Explorer Projektschutz: explizites Überschreiben von `PWD`/`OLDPWD` in einer persistenten lokalen Shell-Sitzung ist bei aktivem Projektschutz verweigert."
                            .into(),
                    );
                }
            }
            let base_dirs = match (&state.verified_cwd, request_cwd) {
                (Some(_), Some(req)) if Path::new(req).is_absolute() => vec![PathBuf::from(req)],
                (Some(verified), Some(req)) => vec![PathBuf::from(verified).join(req)],
                (Some(verified), None) => vec![PathBuf::from(verified)],
                (None, Some(req)) if Path::new(req).is_absolute() => vec![PathBuf::from(req)],
                (None, _) => Vec::new(),
            };
            let mut call_base_env = state.verified_env.clone().unwrap_or_default();
            if dialect == Dialect::Posix {
                call_base_env.remove("OLDPWD");
                if let Some(eff_cwd) = base_dirs.first() {
                    call_base_env.insert(
                        "PWD".into(),
                        crate::project::path_id::plain_path(eff_cwd)
                            .to_string_lossy()
                            .into_owned(),
                    );
                }
            }
            let (refusal, taints) = evaluate_shell_with_env(
                snapshot,
                input,
                &base_dirs,
                Some(&call_base_env),
                env,
                ProjectProtection::GhostOnly,
                true,
                None,
                None,
            );
            if let Some(reason) = refusal {
                return Err(reason);
            }
            if let Some(text) = stdin.filter(|s| !s.is_empty()) {
                check_local_stdin(snapshot, text, None, None)?;
            }
            Ok(taints)
        }
    }
}

/// Updates `PortExecState` after `sink.wait()` while STILL holding
/// `port.exec_lock`, recording permanently exported `applied_env` entries
/// (`shell_session/dialect.rs` exports `request.env` into the session).
pub(super) fn update_port_after_command(
    state: &mut PortExecState,
    outcome: &CommandOutcome,
    env_taints: bool,
    applied_env: &BTreeMap<String, String>,
) {
    if env_taints {
        state.env_tainted = true;
        state.verified_env = None;
    }
    if outcome.status == OutcomeStatus::Completed && !outcome.session_ended {
        match &outcome.cwd {
            Some(cwd) if !cwd.trim().is_empty() => {
                state.verified_cwd = Some(cwd.clone());
                let is_posix = state.dialect == Some(Dialect::Posix);
                if is_posix
                    && applied_env
                        .keys()
                        .any(|k| k.eq_ignore_ascii_case("PWD") || k.eq_ignore_ascii_case("OLDPWD"))
                {
                    state.env_tainted = true;
                    state.verified_env = None;
                } else if !applied_env.is_empty() {
                    if outcome.exit_code != Some(0) {
                        state.env_tainted = true;
                        state.verified_env = None;
                    } else if let Some(verified) = state.verified_env.as_mut() {
                        for (k, v) in applied_env {
                            verified.insert(k.clone(), v.clone());
                        }
                        if is_posix {
                            verified.insert("PWD".into(), cwd.clone());
                            verified.remove("OLDPWD");
                        }
                        if verified.len() > MAX_VERIFIED_PORT_ENV {
                            state.env_tainted = true;
                            state.verified_env = None;
                        }
                    }
                } else if is_posix {
                    if let Some(verified) = state.verified_env.as_mut() {
                        verified.insert("PWD".into(), cwd.clone());
                        verified.remove("OLDPWD");
                    }
                }
            }
            _ => {
                state.verified_cwd = None;
                state.verified_env = None;
                state.env_tainted = true;
            }
        }
    } else {
        state.verified_cwd = None;
        state.verified_env = None;
        state.env_tainted = true;
    }
}

/// Checks `job_input` against the job's verified [`JobScope`] and current view
/// generation (plan R2-D).
pub(super) fn check_job_input(
    snapshot: &ProtectionSnapshot,
    scope: JobScope,
    current_view_generation: u64,
    data: &str,
    _eof: bool,
) -> Result<(), String> {
    // Pure EOF without data is always allowed.
    if data.is_empty() {
        return Ok(());
    }
    match scope {
        JobScope::Remote => Ok(()),
        JobScope::GhostSandbox { view_generation }
            if view_generation == current_view_generation =>
        {
            if let Some(reason) = snapshot.unreadable_reason() {
                return Err(format!(
                    "Smart Explorer Projektschutz (fail-closed): {reason} – `job_input` verweigert."
                ));
            }
            if snapshot.is_enforcing() {
                check_stdin_control_and_admin(snapshot, data)?;
            }
            Ok(())
        }
        JobScope::LocalPlain
        | JobScope::LocalUnverified
        | JobScope::GhostSandbox { .. }
        | JobScope::SnapshotView { .. } => {
            if let Some(reason) = snapshot.unreadable_reason() {
                return Err(format!(
                    "Smart Explorer Projektschutz (fail-closed): {reason} – `job_input` an lokalen Prozess verweigert."
                ));
            }
            if snapshot.max_effective_level() >= ProjectProtection::GhostOnly {
                return Err(
                    "Smart Explorer Projektschutz: `job_input` an einen laufenden lokalen Prozess außerhalb einer gültigen Ghost-Sandbox ist bei aktivem Projektschutz verweigert (`eof: true`, `job_status` und `job_cancel` bleiben frei)."
                        .into(),
                );
            }
            if snapshot.is_enforcing() {
                check_stdin_control_and_admin(snapshot, data)?;
            }
            Ok(())
        }
    }
}

pub(super) fn check_local_stdin(
    snapshot: &ProtectionSnapshot,
    text: &str,
    exempt_ghost_root: Option<&str>,
    exempt_view_work_dir: Option<&Path>,
) -> Result<(), String> {
    if !snapshot.is_enforcing() {
        return Ok(());
    }
    check_stdin_control_and_admin(snapshot, text)?;
    let _ = exempt_view_work_dir;
    if snapshot.max_effective_level() >= ProjectProtection::GhostOnly {
        let prot_paths = snapshot.protected_root_paths();
        if let Some(hit) = crate::masks::refers_to_any_path(text, &prot_paths) {
            let hit_s = crate::project::path_id::plain_path(&hit)
                .to_string_lossy()
                .into_owned();
            let exempt = exempt_ghost_root.is_some_and(|e| {
                if crate::project::fold_case() {
                    hit_s.eq_ignore_ascii_case(e)
                } else {
                    hit_s == e
                }
            });
            if !exempt {
                return Err(format!(
                    "Smart Explorer Projektschutz: `stdin` verweist auf den geschützten Projektordner `{}`.",
                    hit.display()
                ));
            }
        }
    }
    Ok(())
}

fn check_stdin_control_and_admin(snapshot: &ProtectionSnapshot, text: &str) -> Result<(), String> {
    let cp = control_planes();
    if let Some(hit) = crate::masks::refers_to_any_path(text, &cp) {
        return Err(format!(
            "Smart Explorer Projektschutz: Eingabe verweist auf geschützte Steuerdatei `{}`.",
            hit.display()
        ));
    }
    let words: Vec<String> = text
        .split(|c: char| c.is_whitespace() || ";&|()`{}<>".contains(c))
        .map(|w| w.trim_matches(['"', '\'']).to_string())
        .filter(|w| !w.is_empty())
        .collect();
    if let Some(reason) = se_admin_refusal(&words, snapshot.is_enforcing(), true) {
        return Err(reason);
    }
    Ok(())
}

fn shell_dialect_of(shell: Option<ExecShell>) -> ShellDialect {
    match shell {
        Some(ExecShell::PowerShell) => ShellDialect::PowerShell,
        Some(ExecShell::Cmd) => ShellDialect::Cmd,
        Some(ExecShell::Sh) => ShellDialect::Posix,
        None | Some(ExecShell::Standard) => {
            if cfg!(windows) {
                ShellDialect::PowerShell
            } else {
                ShellDialect::Posix
            }
        }
    }
}

fn exec_to_shell_input(command: &ExecCommand, dialect: ShellDialect) -> ShellInput<'_> {
    match command {
        ExecCommand::Shell { command } => ShellInput::Command {
            text: command,
            dialect,
        },
        ExecCommand::Argv { program, args } => ShellInput::Argv { program, args },
        ExecCommand::Login => ShellInput::Command { text: "", dialect },
    }
}
