use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use crossbeam_channel::Receiver;

use crate::app::vault_modules::vault_feed::{guard, poll, spawn, Poll};
use crate::app::vault_modules::vault_ui_settings;

#[path = "vault_open_prompt_ui.rs"]
pub(in crate::app) mod vault_open_prompt_ui;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VaultOpenStep {
    InDrive(PathBuf),
    AskForCopy(String),
    Blocked(String),
}

pub fn open_step(
    location: &str,
    mount_on_open: bool,
    mount_path_for: &dyn Fn(&str) -> Result<Option<PathBuf>, String>,
    ensure_mounted_for: &dyn Fn(&str) -> Result<PathBuf, String>,
) -> VaultOpenStep {
    match mount_path_for(location) {
        Ok(Some(path)) => VaultOpenStep::InDrive(path),
        Ok(None) if mount_on_open => match ensure_mounted_for(location) {
            Ok(path) => VaultOpenStep::InDrive(path),
            Err(error) => failed_step(error),
        },
        Ok(None) => VaultOpenStep::Blocked(
            "Der Tresor ist nicht als Laufwerk eingehängt; ‚Beim Öffnen einhängen‘ ist ausgeschaltet"
                .into(),
        ),
        Err(error) => failed_step(error),
    }
}

fn failed_step(error: String) -> VaultOpenStep {
    if error.starts_with(crate::vault::MOUNT_RUNTIME_MISSING) {
        VaultOpenStep::AskForCopy(error)
    } else {
        VaultOpenStep::Blocked(error)
    }
}

fn missing_runtime_for(location: &str) -> bool {
    let Some((site, _)) = crate::vault::split_place(location) else {
        return false;
    };
    let Ok(record) = crate::vault::RegistryStore::open_default().resolve(&site) else {
        return false;
    };
    crate::daemon::list_mounts().is_ok_and(|mounts| {
        mounts.iter().any(|mount| {
            matches!(&mount.config.source, crate::mount::MountSource::Vault { site_id } if *site_id == record.id)
                && matches!(mount.status, crate::mount::MountStatus::RuntimeUnavailable { .. })
        })
    })
}

pub const COPY_TITLE: &str = "Klartextkopie öffnen?";

pub fn copy_question(reason: &str) -> String {
    format!(
        "Die Laufwerkslaufzeit fehlt ({reason}).\n\nUnverschlüsselte Kopie unter {} anlegen und öffnen? \
         Offene Bearbeitungen bleiben zur Wiederherstellung auch nach dem App-Ende erhalten; \
         automatische oder sichere Löschung ist dafür nicht zugesagt. Sperren des Tresors verhindert weitere \
         Zugriffe und Rückschreiben in den Tresor; bereits geöffnete Programme können ihre \
         Klartextdaten weiter behalten. Änderungen werden nur bei entsperrtem Tresor gespeichert.",
        crate::transfer::temp_root().display()
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VaultFileOpen {
    Opened,
    Declined,
    CopyAgreed,
    Pending,
}

#[cfg(test)]
pub fn open_vault_file_with(
    location: &str,
    mount_on_open: bool,
    mount_path_for: &dyn Fn(&str) -> Result<Option<PathBuf>, String>,
    ensure_mounted_for: &dyn Fn(&str) -> Result<PathBuf, String>,
    open_local: &dyn Fn(&PathBuf),
    ask: &dyn Fn(&str, &str) -> bool,
) -> VaultFileOpen {
    match open_step(location, mount_on_open, mount_path_for, ensure_mounted_for) {
        VaultOpenStep::InDrive(path) => {
            open_local(&path);
            VaultFileOpen::Opened
        }
        VaultOpenStep::Blocked(_) => VaultFileOpen::Declined,
        VaultOpenStep::AskForCopy(reason) => {
            if ask(COPY_TITLE, &copy_question(&reason)) {
                VaultFileOpen::CopyAgreed
            } else {
                VaultFileOpen::Declined
            }
        }
    }
}

#[derive(Clone)]
pub(in crate::app) enum OpenCopy {
    Ready {
        backend: crate::vfs::BackendHandle,
        path: String,
        name: String,
        id: Option<String>,
    },
    Lazy {
        site: String,
        path: String,
        name: String,
    },
}

type CopyParts = (crate::vfs::BackendHandle, String, String, Option<String>);

impl OpenCopy {
    fn into_parts(self) -> Result<CopyParts, String> {
        match self {
            Self::Ready {
                backend,
                path,
                name,
                id,
            } => {
                check_copy_backend(&backend)?;
                Ok((backend, path, name, id))
            }
            Self::Lazy { site, path, name } => {
                let root = crate::vault::vault_location(&site, "/");
                let (backend, _) = crate::connect::resolve_endpoint(&root)?;
                crate::vault::note_vault_backend(backend.as_ref(), &site);
                check_copy_backend(&backend)?;
                Ok((backend, path, name, None))
            }
        }
    }
}

fn check_copy_backend(backend: &crate::vfs::BackendHandle) -> Result<(), String> {
    let site = crate::vault::vault_site_of(backend.as_ref())
        .flatten()
        .ok_or_else(|| "Tresoridentität der Klartextquelle ist unbekannt".to_string())?;
    let policy = crate::vault::mount_policy(&site)?;
    let expected = format!("vault:{}#{}", policy.binding.account, policy.binding.root);
    let namespace = format!("vault:{}#{}", policy.binding.namespace, policy.binding.root);
    if backend.state_identity() != expected || backend.namespace_identity() != namespace {
        return Err(
            "Konto oder Root des Tresors wurde geändert; den Tresor bitte erneut öffnen".into(),
        );
    }
    Ok(())
}

enum WorkerOutcome {
    InDrive(PathBuf),
    CopyAgreed,
    PromptRootTrust {
        question: String,
        reason: String,
        binding: crate::vault::RootBinding,
    },
    PromptCleartextCopy {
        reason: String,
        site: Option<String>,
    },
    Blocked(String),
}

struct PendingOpen {
    rx: Option<Receiver<WorkerOutcome>>,
    mode: crate::app::OpenMode,
    copy: OpenCopy,
    location: String,
}

fn pending() -> &'static Mutex<Vec<PendingOpen>> {
    static PENDING: OnceLock<Mutex<Vec<PendingOpen>>> = OnceLock::new();
    PENDING.get_or_init(Mutex::default)
}

pub(in crate::app) fn drop_pending_for_site(site: &str) {
    let prefix = crate::vault::vault_location(site, "")
        .trim_end_matches('/')
        .to_string();
    guard(pending()).retain(|p| {
        !(p.location == prefix || p.location.starts_with(&format!("{prefix}/")))
    });
    vault_open_prompt_ui::drop_prompts_for_site(site);
}

fn evaluate_worker_step(location: &str, step: VaultOpenStep) -> WorkerOutcome {
    match step {
        VaultOpenStep::InDrive(path) => WorkerOutcome::InDrive(path),
        VaultOpenStep::AskForCopy(reason) | VaultOpenStep::Blocked(reason) => {
            if reason.contains(crate::vault::ROOT_TRUST_REQUIRED) {
                let record = crate::vault::split_place(location).and_then(|(site, _)| {
                    crate::vault::RegistryStore::open_default()
                        .resolve(&site)
                        .ok()
                });
                if let Some(record) = record {
                    return match crate::vault::mount_policy(&record.id) {
                        Ok(policy) => {
                            let question = format!(
                                "Tresor „{}“\nSpeicherort: {}\nBackend: {}\nKonto/Peer: {}\nRoot: {}\n\nDie technische Rootbegrenzung ist nicht belegt. Diesem Speicherort für das Einhängen vertrauen? \
                                 Die Freigabe gilt nur für diese Identitäten, erlaubt keine Klartextkopie und kann am Tresor widerrufen werden.",
                                record.display_label(),
                                record.location,
                                policy.binding.backend,
                                policy.binding.account,
                                policy.binding.root
                            );
                            WorkerOutcome::PromptRootTrust {
                                question,
                                reason,
                                binding: policy.binding,
                            }
                        }
                        Err(error) => WorkerOutcome::Blocked(format!(
                            "Speicheridentität nicht bestätigt: {error}"
                        )),
                    };
                }
            } else if reason.starts_with(crate::vault::MOUNT_RUNTIME_MISSING)
                && missing_runtime_for(location)
            {
                let site = crate::vault::split_place(location).map(|(site, _)| site);
                let policy = site
                    .as_deref()
                    .and_then(|s| crate::vault::mount_policy(s).ok());
                if policy.as_ref().is_some_and(|p| p.cleartext_copy) {
                    return WorkerOutcome::CopyAgreed;
                }
                return WorkerOutcome::PromptCleartextCopy { reason, site };
            }
            WorkerOutcome::Blocked(reason)
        }
    }
}

impl crate::app::App {
    pub(in crate::app) fn open_vault_location(&mut self, location: &str) {
        if self.connecting || self.connect_rx.is_some() {
            return;
        }
        let location = location.to_string();
        let (tx, rx) = crossbeam_channel::unbounded();
        let spawn = std::thread::Builder::new()
            .name("vault-open".into())
            .spawn(move || {
                let _ = tx.send(open_location_result(&location));
            });
        match spawn {
            Ok(_) => {
                self.connect_rx = Some((self.tab_id, rx));
                self.connecting = true;
                self.notice = Some(("Öffne Tresor…".to_string(), std::time::Instant::now()));
            }
            Err(error) => {
                self.error_msg = Some(format!("Tresor konnte nicht geöffnet werden: {error}"));
            }
        }
    }

    /// Resolves drive mount / runtime check completely off the UI thread so a
    /// slow or hung daemon pipe never freezes `App::update`.
    pub(in crate::app) fn open_vault_file(
        &mut self,
        location: &str,
        mode: crate::app::OpenMode,
        copy: &OpenCopy,
    ) -> VaultFileOpen {
        let mount_on_open = vault_ui_settings::mount_on_open();
        self.start_vault_open_worker(location, mode, copy, mount_on_open, None)
    }

    pub(in crate::app) fn open_vault_path(&mut self, site: &str, path: &str) {
        let location = crate::vault::vault_location(site, path);
        let name = path.rsplit('/').next().unwrap_or(path).to_string();
        let copy = OpenCopy::Lazy {
            site: site.to_string(),
            path: path.to_string(),
            name,
        };
        let mode = crate::app::OpenMode::Default;
        if self.open_vault_file(&location, mode, &copy) == VaultFileOpen::CopyAgreed {
            self.continue_vault_copy(copy, mode);
        }
    }

    pub(super) fn start_vault_open_worker(
        &mut self,
        location: &str,
        mode: crate::app::OpenMode,
        copy: &OpenCopy,
        mount_on_open: bool,
        trust: Option<crate::vault::RootBinding>,
    ) -> VaultFileOpen {
        let target = location.to_string();
        let ctx = crate::app::vault_modules::vault_feed::context();
        let started = spawn(&ctx, "vault-mount", move || {
            if let Some(binding) = trust {
                if let Err(error) = crate::vault::confirm_root_trust(&binding) {
                    return WorkerOutcome::Blocked(error);
                }
            }
            let step = open_step(
                &target,
                mount_on_open,
                &|loc: &str| crate::daemon::mount_path_for(loc),
                &|loc: &str| crate::daemon::ensure_mounted_for(loc),
            );
            evaluate_worker_step(&target, step)
        });
        match started {
            Ok(rx) => {
                guard(pending()).push(PendingOpen {
                    rx: Some(rx),
                    mode,
                    copy: copy.clone(),
                    location: location.to_string(),
                });
                if mount_on_open {
                    self.notice = Some((
                        "Tresordatei wird geöffnet …".to_string(),
                        std::time::Instant::now(),
                    ));
                }
                VaultFileOpen::Pending
            }
            Err(error) => {
                self.error_msg = Some(format!("Tresordatei nicht geöffnet: {error}"));
                VaultFileOpen::Declined
            }
        }
    }

    pub(super) fn continue_vault_copy(&mut self, copy: OpenCopy, mode: crate::app::OpenMode) {
        match copy.into_parts() {
            Ok((backend, path, name, id)) => {
                self.open_remote_file_copy(backend, path, name, id, mode);
            }
            Err(error) => {
                self.error_msg = Some(format!("Klartextkopie nicht möglich: {error}"));
            }
        }
    }

    pub(in crate::app) fn drain_vault_mount(&mut self) {
        let mut answers = Vec::new();
        {
            let mut held = guard(pending());
            let mut index = 0;
            while index < held.len() {
                match poll(&mut held[index].rx) {
                    Poll::Pending => index += 1,
                    Poll::Ready(outcome) => {
                        let done = held.remove(index);
                        answers.push((done, Some(outcome)));
                    }
                    Poll::Gone => {
                        let done = held.remove(index);
                        answers.push((done, None));
                    }
                }
            }
        }
        for (done, outcome) in answers {
            match outcome {
                Some(WorkerOutcome::InDrive(path)) => {
                    crate::app::open_local_path(&path.to_string_lossy(), done.mode);
                }
                Some(WorkerOutcome::CopyAgreed) => {
                    self.continue_vault_copy(done.copy, done.mode);
                }
                Some(WorkerOutcome::PromptRootTrust {
                    question,
                    reason,
                    binding,
                }) => {
                    vault_open_prompt_ui::enqueue(vault_open_prompt_ui::VaultPrompt {
                        location: done.location,
                        mode: done.mode,
                        copy: done.copy,
                        kind: vault_open_prompt_ui::PromptKind::RootTrust {
                            question,
                            reason,
                            binding,
                        },
                    });
                }
                Some(WorkerOutcome::PromptCleartextCopy { reason, site }) => {
                    vault_open_prompt_ui::enqueue(vault_open_prompt_ui::VaultPrompt {
                        location: done.location,
                        mode: done.mode,
                        copy: done.copy,
                        kind: vault_open_prompt_ui::PromptKind::CleartextCopy {
                            reason,
                            site,
                            remember_always: false,
                        },
                    });
                }
                Some(WorkerOutcome::Blocked(reason)) => {
                    self.error_msg = Some(format!("Tresordatei nicht geöffnet: {reason}"));
                }
                None => {
                    self.error_msg =
                        Some("Das Einhängen des Tresors endete ohne Antwort.".to_string());
                }
            }
        }
    }
}

fn open_location_result(location: &str) -> crate::connect::ConnectResult {
    let Some((site, path)) = crate::vault::split_place(location) else {
        return crate::connect::ConnectResult::Err("Kein Tresorort".into());
    };
    let site = crate::vault::canonical_vault_location(location)
        .ok()
        .and_then(|canonical| crate::vault::split_place(&canonical))
        .map(|(id, _)| id)
        .unwrap_or(site);
    match crate::connect::resolve_endpoint(&crate::vault::vault_location(&site, "/")) {
        Ok((backend, _)) => {
            crate::vault::note_vault_backend(backend.as_ref(), &site);
            crate::connect::ConnectResult::Ok(crate::connect::Connected {
                remote: Some(crate::connect::RemoteState {
                    backend,
                    label: format!("Tresor {site}"),
                    agent_version: None,
                    zip_return: None,
                    sftp: None,
                    account: None,
                    endpoint_prefix: Some(format!("{}://{site}", crate::vault::VAULT_SCHEME)),
                }),
                net: None,
                target: path,
                label: "Tresor".to_string(),
            })
        }
        Err(error) => crate::connect::ConnectResult::Err(error),
    }
}

#[cfg(test)]
#[path = "vault_open_tests.rs"]
mod tests;
