use std::sync::{Mutex, OnceLock};

use eframe::egui;

use super::{copy_question, OpenCopy, COPY_TITLE};
use crate::app::vault_modules::vault_feed::guard;

pub(super) enum PromptKind {
    RootTrust {
        question: String,
        reason: String,
        binding: crate::vault::RootBinding,
    },
    CleartextCopy {
        reason: String,
        site: Option<String>,
        remember_always: bool,
    },
}

pub(super) struct VaultPrompt {
    pub(super) location: String,
    pub(super) mode: crate::app::OpenMode,
    pub(super) copy: OpenCopy,
    pub(super) kind: PromptKind,
}

fn prompts() -> &'static Mutex<Vec<VaultPrompt>> {
    static PROMPTS: OnceLock<Mutex<Vec<VaultPrompt>>> = OnceLock::new();
    PROMPTS.get_or_init(Mutex::default)
}

pub(super) fn enqueue(prompt: VaultPrompt) {
    guard(prompts()).push(prompt);
}

pub(in crate::app) fn drop_prompts_for_site(site: &str) {
    let prefix = crate::vault::vault_location(site, "")
        .trim_end_matches('/')
        .to_string();
    guard(prompts()).retain(|p| {
        !(p.location == prefix || p.location.starts_with(&format!("{prefix}/")))
    });
}

enum Decision {
    None,
    Accept,
    Decline,
}

impl crate::app::App {
    pub(in crate::app) fn ui_vault_open_prompts(&mut self, ctx: &egui::Context) {
        let mut decision = Decision::None;
        let mut remember = false;
        {
            let mut list = guard(prompts());
            let Some(front) = list.first_mut() else {
                return;
            };
            match &mut front.kind {
                PromptKind::RootTrust { question, .. } => {
                    crate::app::dialog_geometry::transient(
                        ctx,
                        egui::Id::new("vault_open.trust"),
                        "Diesem Tresorspeicher vertrauen?",
                    )
                    .vscroll(true)
                    .collapsible(false)
                    .resizable(true)
                    .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        ui.add(egui::Label::new(question.as_str()).wrap());
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if ui.button("Vertrauen").clicked() {
                                decision = Decision::Accept;
                            }
                            if ui.button("Abbrechen").clicked() {
                                decision = Decision::Decline;
                            }
                        });
                    });
                }
                PromptKind::CleartextCopy {
                    reason,
                    site,
                    remember_always,
                } => {
                    let body = copy_question(reason);
                    crate::app::dialog_geometry::transient(
                        ctx,
                        egui::Id::new("vault_open.copy"),
                        COPY_TITLE,
                    )
                    .vscroll(true)
                        .collapsible(false)
                        .resizable(true)
                        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                        .show(ctx, |ui| {
                            ui.add(egui::Label::new(body).wrap());
                            if site.is_some() {
                                ui.add_space(6.0);
                                ui.checkbox(
                                    remember_always,
                                    "Immer für diesen Tresor (separate Klartextkopie-Freigabe speichern, am Tresor widerrufbar)",
                                );
                            }
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                if ui.button("Öffnen").clicked() {
                                    decision = Decision::Accept;
                                }
                                if ui.button("Abbrechen").clicked() {
                                    decision = Decision::Decline;
                                }
                            });
                        });
                    remember = *remember_always;
                }
            }
        }
        if matches!(decision, Decision::None) {
            return;
        }
        let finished = {
            let mut list = guard(prompts());
            if list.is_empty() {
                return;
            }
            list.remove(0)
        };
        match (decision, finished.kind) {
            (Decision::Accept, PromptKind::RootTrust { binding, .. }) => {
                let _ = self.start_vault_open_worker(
                    &finished.location,
                    finished.mode,
                    &finished.copy,
                    true,
                    Some(binding),
                );
            }
            (Decision::Decline, PromptKind::RootTrust { reason, .. }) => {
                self.error_msg = Some(format!("Tresordatei nicht geöffnet: {reason}"));
            }
            (Decision::Accept, PromptKind::CleartextCopy { site, .. }) => {
                if remember {
                    if let Some(site) = site {
                        if let Err(error) = crate::vault::set_cleartext_copy_policy(&site, true) {
                            self.error_msg = Some(format!(
                                "Klartextkopie-Freigabe nicht gespeichert: {error}"
                            ));
                            return;
                        }
                    }
                }
                self.continue_vault_copy(finished.copy, finished.mode);
            }
            (Decision::Decline, PromptKind::CleartextCopy { .. }) => {
                self.notice = Some((
                    "Keine Klartextkopie angelegt".into(),
                    std::time::Instant::now(),
                ));
            }
            (Decision::None, _) => {}
        }
    }
}
