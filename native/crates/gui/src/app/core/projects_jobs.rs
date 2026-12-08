//! Actions of the window „Projekte“ (Project Sync M9, plan C7 „Desktop“):
//! each on its own worker thread, its engine call, and taking its result
//! over. Split from `projects_ui.rs` to keep it under 500 lines. The exit
//! gate takes results over too and waits for every running action,
//! cancelling start, submit and resolve (Tor 2 R4-B-07, R42-N-04).
use super::*;
use crate::app::projects_state::{JobOutcome, JobResult, ProjectJob, Running};
use crate::project::{self, members, Env, ShareCheck, WorkState};
use crate::syncjobs::Runner;
use crossbeam_channel::TryRecvError;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

const NO_RESULT: &str = "Vorgang ohne Ergebnis beendet.";
const STARTED: &str = "Auftrag gestartet.";
const JOINED: &str = "Dem laufenden Auftrag beigetreten.";
const RESULT_PENDING: &str = "Ergebnis des Hauptgeräts steht aus – der Status zeigt es.";
const RELOAD_SETUPS: &str = "Sync-Setups nach Projektaktion neu laden";

impl App {
    /// Runs `job` of `project` (empty for create and join) on its own
    /// thread; one action per project at a time.
    pub(super) fn start_project_job(
        &mut self,
        ctx: &egui::Context,
        project: String,
        name: &str,
        job: ProjectJob,
    ) {
        if self.projects.busy(&project) {
            return;
        }
        let label = match name {
            "" => job.label().to_owned(),
            name => format!("{name} – {}", job.label()),
        };
        let cancel = job.cancellable().then(|| Arc::new(AtomicBool::new(false)));
        let flag = cancel.clone().unwrap_or_default();
        let (id, work) = (project.clone(), job.clone());
        match spawn_worker(ctx, "project-action", move || run_job(&id, work, &flag)) {
            Ok(rx) => self.projects.running.push(Running {
                project,
                label,
                job,
                cancel,
                rx,
            }),
            Err(error) => {
                self.projects.notice = Some((format!("{label}: nicht gestartet: {error}"), true));
            }
        }
    }

    /// Takes the finished actions over: the window every frame, the exit
    /// gate (`drain_desktop_sync_workers`) also while it holds the frames.
    /// Then the list of the window „Sync-Setups“ is read again, as after its
    /// own runs (Tor 2 R4-B-04): create, members, leave, settings, start,
    /// submit and resolve can change the managed setups or their run state;
    /// a join reloads too (one local read, also after a failed action).
    pub(in crate::app) fn take_project_runs(&mut self, now: Instant) {
        let mut finished = Vec::new();
        for run in std::mem::take(&mut self.projects.running) {
            match run.rx.try_recv() {
                Ok(result) => finished.push((run, result)),
                Err(TryRecvError::Empty) => self.projects.running.push(run),
                Err(TryRecvError::Disconnected) => finished.push((run, Err(NO_RESULT.to_owned()))),
            }
        }
        if finished.is_empty() {
            return;
        }
        self.reload_sync_jobs(RELOAD_SETUPS);
        for (run, result) in finished {
            let (text, error) = self.projects.finish(&run, result);
            // A closed window still reports through the main window.
            if self.projects.open {
                continue;
            }
            if error {
                self.error_msg = Some(text);
            } else {
                self.notice = Some((text, now));
            }
        }
    }
}

/// One action on its worker thread. Submit and resolve run their pairs as
/// the desktop window (Tor 2 R4-N-05).
fn run_job(id: &str, job: ProjectJob, cancel: &AtomicBool) -> JobResult {
    let text = |text: String| JobOutcome { text, select: None };
    match job {
        ProjectJob::Start { goal, reason } => {
            let report = project::start(id, &goal, &reason, cancel)?;
            Ok(text(start_text(&report)))
        }
        ProjectJob::Submit => {
            let report = project::submit_as(id, Runner::Desktop, cancel)?;
            Ok(text(submit_text(&report)))
        }
        ProjectJob::Resolve { path, keep, device } => {
            let device = Some(device.as_str());
            let report = project::resolve_as(id, &path, keep, device, Runner::Desktop, cancel)?;
            match report.ok {
                true => Ok(text(report.text)),
                false => Err(report.text),
            }
        }
        ProjectJob::WorkFolders(folders) => {
            members::set_work_folders(&Env::load()?, id, folders)?;
            Ok(text("Arbeitsordner gespeichert.".into()))
        }
        ProjectJob::Rules(rules) => {
            members::set_rules(&Env::load()?, id, rules)?;
            Ok(text("Regeln gespeichert.".into()))
        }
        ProjectJob::CacheMinutes(minutes) => {
            members::set_cache_minutes(&Env::load()?, id, minutes)?;
            Ok(text(format!("Lesecache {minutes} min.")))
        }
        ProjectJob::AddMember { contact, folder } => {
            let env = Env::load()?;
            let report = members::add_member(&env, id, &contact, folder.as_deref())?;
            Ok(text(hints_text(
                "Mitglied aufgenommen.",
                &report.hints,
                &report.shares,
            )))
        }
        ProjectJob::RemoveMember { device } => {
            members::remove_member(&Env::load()?, id, &device)?;
            Ok(text("Mitglied entfernt.".into()))
        }
        ProjectJob::Leave => {
            let report = members::leave(&Env::load()?, id)?;
            let done = match report.dissolved {
                true => "Projekt aufgelöst",
                false => "Projekt verlassen",
            };
            let done = format!("{done}, {} Sync-Setup(s) entfernt.", report.removed_setups);
            Ok(text(hints_text(
                &done,
                &report.hints,
                &ShareCheck::default(),
            )))
        }
        ProjectJob::Create {
            name,
            folder,
            work_folders,
        } => {
            let record = members::create(&Env::load()?, &name, &folder, work_folders)?;
            Ok(JobOutcome {
                text: format!("Projekt „{}“ angelegt.", record.name),
                select: Some(record.id),
            })
        }
        ProjectJob::Join {
            contact,
            hub_folder,
            folder,
        } => {
            let env = Env::load()?;
            let report = members::join(&env, &contact, &hub_folder, &folder)?;
            let done = format!("Projekt „{}“ beigetreten.", report.record.name);
            Ok(JobOutcome {
                text: hints_text(&done, &report.hints, &report.shares),
                select: Some(report.record.id),
            })
        }
    }
}

fn start_text(report: &project::StartReport) -> String {
    let first = if report.joined { JOINED } else { STARTED };
    let mut parts = vec![first.to_owned()];
    parts.extend(report.notes.iter().cloned());
    parts.push(report.reread_hint.clone());
    parts.join(" ")
}

fn submit_text(report: &project::SubmitReport) -> String {
    let mut parts = Vec::new();
    if !report.runs.is_empty() {
        parts.push(format!("{} Paar(e) abgeglichen.", report.runs.len()));
    }
    let errors: u64 = report.runs.iter().map(|run| run.errors).sum();
    if errors > 0 {
        parts.push(format!("{errors} Fehler."));
    }
    parts.push(format!("{} offene(r) Konflikt(e).", report.conflicts.len()));
    if let Some(result) = &report.result {
        parts.push(format!("Hauptgerät: {}", result.text));
    } else if matches!(report.state, WorkState::Submitted { .. }) {
        parts.push(RESULT_PENDING.to_owned());
    }
    parts.extend(report.skipped.iter().cloned());
    parts.extend(report.blocked.iter().cloned());
    parts.extend(report.notes.iter().cloned());
    parts.join(" ")
}

/// `done`, the engine's hints and what the shares lack (C8).
fn hints_text(done: &str, hints: &[String], shares: &ShareCheck) -> String {
    let mut parts = vec![done.to_owned()];
    parts.extend(hints.iter().cloned());
    parts.extend(shares.missing.iter().cloned());
    parts.extend(shares.warnings.iter().cloned());
    parts.join(" ")
}
