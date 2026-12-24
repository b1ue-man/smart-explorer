//! `se update`: feed check, installation layout, and the in-place
//! replacement of a terminal-only `se`.
use std::path::{Path, PathBuf};

use crate::daemon::WorkerHandoff;
use crate::mcp_launcher::Resumed;
use serde::Serialize;

use super::cli_swap::{
    arm_interrupt_undo, install_cli_in_place, remove_orphans, ReplacedCli, UpdateLock,
};
use super::config::update_source_str;
use super::feed::classify_feed;
use super::feed_trust::{admitted_trust, UnsignedConsent};
use super::os;
use super::staging::{remove_staged_path, stage_from_feed};
use super::types::StagedUpdate;

const NO_SOURCE: &str = "no update source is configured";

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Installation {
    /// Only `se`: it replaces its own installed file.
    TerminalOnly { cli: PathBuf },
    /// `se` beside the desktop app: the hash-bound helper replaces app,
    /// helper and `se` together, as the app's own update does.
    Desktop { cli: PathBuf, app: PathBuf },
}

impl Installation {
    pub fn cli(&self) -> &Path {
        match self {
            Self::TerminalOnly { cli } | Self::Desktop { cli, .. } => cli,
        }
    }
}

pub fn detect_installation() -> Result<Installation, String> {
    let cli = os::running_cli_path()?;
    let dir = cli
        .parent()
        .ok_or_else(|| format!("{} has no installation folder", cli.display()))?
        .to_path_buf();
    Ok(installation_in(&dir, cli))
}

fn installation_in(dir: &Path, cli: PathBuf) -> Installation {
    let app = os::installed_app_names()
        .iter()
        .map(|name| dir.join(name))
        .find(|app| app.is_file());
    match app {
        Some(app) => Installation::Desktop { cli, app },
        None => Installation::TerminalOnly { cli },
    }
}

/// Keep a read-only image lease while generating legacy user profiles. The
/// installation namespace is never written by this guard.
pub struct LegacyIntegrationGuard {
    image: std::fs::File,
    cli: PathBuf,
}
pub fn lock_cli_for_integration(cli: &Path) -> Result<LegacyIntegrationGuard, String> {
    super::cli_swap::check_cli_update_idle(cli)?;
    let image = crate::mcp_launcher::legacy_profile_image(cli)?;
    let guard = LegacyIntegrationGuard {
        image,
        cli: cli.into(),
    };
    guard.verify_current()?;
    Ok(guard)
}
impl LegacyIntegrationGuard {
    pub fn verify_current(&self) -> Result<(), String> {
        super::cli_swap::check_cli_update_idle(&self.cli)?;
        if !crate::mcp_launcher::same_image_file(&self.image, &self.cli)? {
            return Err("integration_generator_replaced: retry with the installed CLI".into());
        }
        Ok(())
    }
}

/// Reports whether a graphical session is available to reopen Smart Explorer's
/// main window after an update (`se update` falls back to background mode when
/// this returns `Err`).
pub fn desktop_update_possible() -> Result<(), String> {
    os::desktop_session()
}

/// Downloads and verifies app, helper and `se` for the desktop helper, the
/// same staging the app's update check produces. An unsigned release that
/// needs consent (E12) is refused unless `consent` names `version`.
pub fn stage_update(version: &str, consent: &UnsignedConsent) -> Result<StagedUpdate, String> {
    let source = update_source_str().ok_or(NO_SOURCE)?;
    stage_from_feed(&classify_feed(&source), version, consent)
}

/// Replaces the installed terminal-only `se` with the feed's `se` payload,
/// behind the release signature like [`stage_update`].
pub fn replace_cli(
    cli: &Path,
    version: &str,
    consent: &UnsignedConsent,
) -> Result<ReplacedCli, String> {
    let version = super::core::normalize_version(version)?;
    os::cli_self_replacement()?;
    let lock = UpdateLock::acquire(cli)?;
    remove_orphans(cli);
    arm_interrupt_undo()?;
    let source = update_source_str().ok_or(NO_SOURCE)?;
    let feed = classify_feed(&source).pinned(&version);
    let trust = admitted_trust(&feed, &version, consent)?;
    let payload = feed.fetch_cli_exe(&version, trust.manifest())?;
    let launcher = feed.fetch_launcher_exe(&version, trust.manifest())?;
    let mcp = McpTerminalUpdate::prepare(cli, &version, &payload, launcher.as_ref())?;
    let replaced =
        install_cli_in_place(payload.path(), payload.sha256(), cli, lock).map(|mut replaced| {
            replaced.mcp = Some(mcp);
            replaced.unsigned = trust.unsigned();
            replaced
        });
    remove_staged_path(payload.path());
    replaced
}

pub(super) struct McpTerminalUpdate {
    root: PathBuf,
    initial: Option<crate::mcp_launcher::InitialGenerationLease>,
    transaction: Option<crate::mcp_launcher::UpdateTransaction>,
    previous_cli: String,
    cli: PathBuf,
    finished: bool,
}
impl McpTerminalUpdate {
    fn prepare(
        cli: &Path,
        version: &str,
        payload: &super::types::VerifiedPayload,
        launcher: Option<&super::types::VerifiedPayload>,
    ) -> Result<Self, String> {
        let root = cli
            .parent()
            .ok_or("MCP installation root missing")?
            .to_path_buf();
        let mut value = Self {
            root: root.clone(),
            initial: None,
            transaction: None,
            previous_cli: super::file_ops::sha256_file(cli)?,
            cli: cli.into(),
            finished: false,
        };
        // As the desktop helper (field failure 2026-11-17): the installed `se`
        // decides whether an unfinished transaction rolls back or completes,
        // and a failed rollback is reported as such.
        if root.join("mcp/current.v1.json").exists() {
            let wait = crate::mcp_launcher::OWNER_EXIT_WAIT;
            match crate::mcp_launcher::resume_interrupted_update(&root, wait)
                .map_err(|error| format!("unfinished earlier update: {error}"))?
            {
                Resumed::Nothing | Resumed::RolledBack => {}
                Resumed::Running => {
                    return Err("update_in_progress: another update holds this installation".into())
                }
                Resumed::CompletionPending => {
                    let sha256 = payload.sha256();
                    // Another release completes by its own runtime's proof.
                    if !crate::mcp_launcher::complete_other_release(&root, sha256)? {
                        crate::mcp_launcher::verify_recovery_targets(&root, true)?;
                        if launcher.is_some() {
                            crate::mcp_launcher::verify_installed_product(
                                &root, cli, sha256, version,
                            )?;
                        } else {
                            crate::mcp_launcher::verify_legacy_product(
                                &root, cli, sha256, version,
                            )?;
                        }
                        crate::mcp_launcher::recover_update(&root, true)?;
                    }
                }
            }
        }
        let Some(launcher) = launcher else {
            if crate::mcp_launcher::staged_runtime_managed(
                payload.path(),
                payload.sha256(),
                version,
            )? {
                return Err("Der Managed-faehige CLI-Payload benoetigt den MCP-Starter derselben Feedversion".into());
            }
            if root.join("mcp/current.v1.json").exists() {
                let proof = crate::mcp_launcher::core::lifecycle::InstallationTarget {
                    file: cli
                        .file_name()
                        .and_then(|s| s.to_str())
                        .ok_or("installed CLI name invalid")?
                        .into(),
                    previous_sha256: Some(value.previous_cli.clone()),
                    target_sha256: payload.sha256().into(),
                };
                let mut transaction = crate::mcp_launcher::UpdateTransaction::prepare_retirement(
                    &root,
                    version,
                    vec![proof],
                )?;
                let marker = crate::support_dirs::sync_data_dir().join("daemon.stop");
                transaction.drain_and_stop(std::time::Duration::from_secs(30), &marker)?;
                value.transaction = Some(transaction);
            }
            return Ok(value);
        };
        let old = if root.join("mcp/current.v1.json").exists() {
            Some(crate::mcp_launcher::Installation::load(&root)?)
        } else {
            None
        };
        let installation_id = match &old {
            Some(old) => old.manifest.installation_id.clone(),
            None => match std::fs::read_to_string(root.join("mcp/installation.id")) {
                Ok(id) => id,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    crate::mcp_launcher::new_installation_id()?
                }
                Err(e) => return Err(e.to_string()),
            },
        };
        let input = crate::mcp_launcher::GenerationInput {
            installation_id,
            product_version: version.into(),
            runtime_path: payload.path().into(),
            runtime_sha256: payload.sha256().into(),
            launcher_path: launcher.path().into(),
            launcher_sha256: launcher.sha256().into(),
        };
        let manifest = crate::mcp_launcher::stage_generation(&root, &input)?;
        if old.is_some() {
            let proof = crate::mcp_launcher::core::lifecycle::InstallationTarget {
                file: cli
                    .file_name()
                    .and_then(|s| s.to_str())
                    .ok_or("installed CLI name invalid")?
                    .into(),
                previous_sha256: Some(value.previous_cli.clone()),
                target_sha256: payload.sha256().into(),
            };
            let mut transaction = crate::mcp_launcher::UpdateTransaction::prepare_with_targets(
                &root,
                manifest.clone(),
                vec![proof],
            )?;
            let marker = crate::support_dirs::sync_data_dir().join("daemon.stop");
            transaction.drain_and_stop(std::time::Duration::from_secs(30), &marker)?;
            value.transaction = Some(transaction);
        }
        if old.is_none() {
            value.initial = Some(crate::mcp_launcher::InitialGenerationLease::prepare(
                &root, &manifest,
            )?);
        }
        Ok(value)
    }
    pub(super) fn commit(&mut self) -> Result<(), String> {
        if let Some(transaction) = self.transaction.as_mut() {
            transaction.commit()?;
        } else if let Some(initial) = &self.initial {
            initial.commit()?;
        } else {
            crate::mcp_launcher::disable_legacy_generation(&self.root)?;
        }
        self.finished = true;
        Ok(())
    }
    pub(super) fn rollback(&mut self) -> Result<(), String> {
        if super::file_ops::sha256_file(&self.cli)? != self.previous_cli {
            return Err("update_recovery_required: previous CLI not restored".into());
        }
        if let Some(transaction) = self.transaction.as_mut() {
            transaction.rollback()?;
        }
        self.finished = true;
        Ok(())
    }
}
impl Drop for McpTerminalUpdate {
    fn drop(&mut self) {
        if !self.finished
            && super::file_ops::sha256_file(&self.cli).is_ok_and(|h| h == self.previous_cli)
        {
            let _ = self.rollback();
        }
    }
}

impl ReplacedCli {
    /// Commits the installed `se`, then runs `start` once when `was_running` (E24).
    /// The outer error is a failed commit. The inner result is the worker after
    /// the commit; its error leaves the new `se` installed, and the caller
    /// reports it like a failed handoff (`worker_error`).
    pub fn commit_restart(
        self,
        was_running: bool,
        start: impl FnOnce(&Path) -> Result<(), String>,
    ) -> Result<Result<Option<WorkerHandoff>, String>, String> {
        let target = self.target().to_path_buf();
        self.commit()?;
        Ok(restart_if_running(was_running, || start(&target)))
    }
}

/// E24: a worker starts only when one ran before the update.
fn restart_if_running(
    was_running: bool,
    start: impl FnOnce() -> Result<(), String>,
) -> Result<Option<WorkerHandoff>, String> {
    if !was_running {
        return Ok(None);
    }
    start().map(|()| Some(WorkerHandoff::Replaced))
}

#[cfg(test)]
#[path = "update_worker_task_terminal_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "update_worker_task_tests.rs"]
mod update_worker_task_tests;
