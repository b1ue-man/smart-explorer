//! Window „Projekte“ (Project Sync M9, plan C7 „Desktop“; opened from the
//! sync menu next to „Sync-Setups…“): the projects of this device, the
//! status of the selected one and the actions of `se project` but `wait`
//! and `cleanup`. No engine call runs on the UI thread: one query at a time
//! (list, contacts, status), again 5 s after its answer while the window is
//! open, and every action on its own thread; results come over channels.
use super::prelude::*;
use super::projects_state::{
    folder_lines, Gates, JobOutcome, JobResult, NewMode, NewProject, PollResult, ProjectJob,
    Running, UiAsk, POLL_EVERY,
};
use super::projects_ui_detail::{self as detail, DetailInput};
use super::*;
use crate::app::theme;
use crate::project::{self, members, Env, ProjectSummary, ShareCheck, WorkState};
use crossbeam_channel::TryRecvError;
use std::sync::atomic::AtomicBool;

const NO_RESULT: &str = "Vorgang ohne Ergebnis beendet.";
const NO_PROJECTS: &str = "Noch keine Projekte – „＋ Projekt anlegen“ auf dem Hauptgerät, \
„Beitreten“ auf jedem weiteren Gerät.";
const LOADING: &str = "Projekte werden gelesen …";
const CREATE_TITLE: &str = "Neues Projekt – dieses Gerät wird Hauptgerät";
const CREATE_FOLDER: &str = "Projektordner (absoluter Pfad; wird angelegt, wenn er fehlt)";
const JOIN_TITLE: &str = "Einem Projekt beitreten – dieses Gerät wird Mitglied";
const HUB_FOLDER: &str =
    "Projektordner des Hauptgeräts: share://direct/<Kontakt>/<Freigabe>/<Pfad>";
const JOIN_FOLDER: &str = "Eigener Projektordner (absoluter Pfad)";
const JOIN_HINT: &str = "Danach nimmt das Hauptgerät dieses Gerät mit „Mitglied hinzufügen“ auf.";
const STARTED: &str = "Auftrag gestartet.";
const JOINED: &str = "Dem laufenden Auftrag beigetreten.";
const RESULT_PENDING: &str = "Ergebnis des Hauptgeräts steht aus – der Status zeigt es.";

/// Project ID, project name and what the window asked for.
type Asked = (String, String, UiAsk);

impl App {
    /// Every frame: takes finished work over and, while the window is open,
    /// starts the next query and draws the window.
    pub(in crate::app) fn ui_projects(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        self.take_project_results(now);
        if !self.projects.open {
            return;
        }
        if self.projects.poll_due(now) {
            self.start_project_poll(ctx);
        }
        if let Some(at) = self.projects.next_poll {
            ctx.request_repaint_after(at.saturating_duration_since(now));
        }
        let mut open = true;
        let mut asks = Vec::new();
        super::dialog_geometry::window(ctx, "projects_ui.0", "Projekte")
            .open(&mut open)
            .collapsible(false)
            .default_size([720.0, 560.0])
            .show(ctx, |ui| self.projects_body(ui, &mut asks));
        self.projects.open = open;
        for (project, name, ask) in asks {
            self.project_ask(ctx, project, &name, ask);
        }
    }

    fn take_project_results(&mut self, now: Instant) {
        let polled = self.projects.poll.as_ref().map(|rx| rx.try_recv());
        match polled {
            Some(Ok(result)) => self.projects.apply_poll(result, now),
            Some(Err(TryRecvError::Disconnected)) => self.projects.poll_failed(now),
            Some(Err(TryRecvError::Empty)) | None => {}
        }
        for run in std::mem::take(&mut self.projects.running) {
            let result = match run.rx.try_recv() {
                Ok(result) => result,
                Err(TryRecvError::Empty) => {
                    self.projects.running.push(run);
                    continue;
                }
                Err(TryRecvError::Disconnected) => Err(NO_RESULT.to_owned()),
            };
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

    fn start_project_poll(&mut self, ctx: &egui::Context) {
        let query = self.projects.next_gen();
        let selected = self.projects.selected.clone();
        match spawn_worker(ctx, "project-status", move || poll(query, selected)) {
            Ok(rx) => self.projects.poll = Some(rx),
            Err(error) => {
                self.projects.list_error = Some(format!("Abfrage nicht gestartet: {error}"));
                self.projects.next_poll = Some(Instant::now() + POLL_EVERY);
            }
        }
    }

    fn project_ask(&mut self, ctx: &egui::Context, project: String, name: &str, ask: UiAsk) {
        match ask {
            UiAsk::Run(job) => self.start_project_job(ctx, project, name, job),
            UiAsk::Open(folder) => {
                // Like „Neuer Tab“: a fresh local tab on this device's folder.
                self.tabs.push(TabState::default());
                let index = self.tabs.len() - 1;
                self.switch_tab(index);
                let folder = folder.replace('/', std::path::MAIN_SEPARATOR_STR);
                self.start_scan_navigated(PathBuf::from(folder), false);
            }
            UiAsk::SyncSetups => self.show_sync_jobs = true,
        }
    }

    fn start_project_job(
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

    fn projects_body(&mut self, ui: &mut egui::Ui, asks: &mut Vec<Asked>) {
        self.projects_toolbar(ui);
        if let Some(job) = self.new_project_form(ui) {
            asks.push((String::new(), String::new(), UiAsk::Run(job)));
        }
        ui.separator();
        self.project_list(ui);
        ui.separator();
        if let Some(asked) = self.project_detail(ui) {
            asks.push(asked);
        }
    }

    fn projects_toolbar(&mut self, ui: &mut egui::Ui) {
        let here = self.remote.is_none().then_some(self.root_path.as_str());
        let projects = &mut self.projects;
        ui.horizontal_wrapped(|ui| {
            let mode = projects.new_project.mode;
            let create = ui.selectable_label(mode == NewMode::Create, "＋ Projekt anlegen");
            if create.clicked() {
                toggle(&mut projects.new_project, NewMode::Create, here);
            }
            let join = ui.selectable_label(mode == NewMode::Join, "Beitreten");
            if join.clicked() {
                toggle(&mut projects.new_project, NewMode::Join, here);
            }
            if ui.button("↻ Aktualisieren").clicked() {
                projects.refresh_now();
            }
            if projects.poll.is_some() {
                ui.spinner();
            }
        });
        let mut dismiss = false;
        if let Some((text, error)) = &projects.notice {
            ui.horizontal_wrapped(|ui| {
                let color = match *error {
                    true => theme::danger(ui),
                    false => theme::success(ui),
                };
                ui.colored_label(color, text);
                dismiss = ui.small_button("×").clicked();
            });
        }
        if dismiss {
            projects.notice = None;
        }
    }

    fn new_project_form(&mut self, ui: &mut egui::Ui) -> Option<ProjectJob> {
        let projects = &mut self.projects;
        let busy = projects.running.iter().find(|run| run.project.is_empty());
        let form = &mut projects.new_project;
        let mut job = None;
        match form.mode {
            NewMode::Closed => return None,
            NewMode::Create => {
                ui.label(RichText::new(CREATE_TITLE).strong());
                detail::line_edit(ui, &mut form.name, "Name des Projekts");
                detail::line_edit(ui, &mut form.folder, CREATE_FOLDER);
                ui.label("Arbeitsordner – eine Zeile je Ordner, „.“ = ganzer Projektordner");
                detail::text_area(ui, &mut form.work_folders);
                let ready = busy.is_none()
                    && !form.name.trim().is_empty()
                    && !form.folder.trim().is_empty();
                let create = ui.add_enabled(ready, egui::Button::new("Anlegen"));
                if create.clicked() {
                    job = Some(ProjectJob::Create {
                        name: form.name.trim().to_owned(),
                        folder: form.folder.trim().to_owned(),
                        work_folders: folder_lines(&form.work_folders),
                    });
                }
            }
            NewMode::Join => {
                ui.label(RichText::new(JOIN_TITLE).strong());
                detail::contact_combo(ui, "projects_join", &mut form.contact, &projects.contacts);
                detail::line_edit(ui, &mut form.hub_folder, HUB_FOLDER);
                detail::line_edit(ui, &mut form.folder, JOIN_FOLDER);
                let ready = busy.is_none()
                    && !form.contact.is_empty()
                    && !form.hub_folder.trim().is_empty()
                    && !form.folder.trim().is_empty();
                let join = ui.add_enabled(ready, egui::Button::new("Beitreten"));
                if join.clicked() {
                    job = Some(ProjectJob::Join {
                        contact: form.contact.clone(),
                        hub_folder: form.hub_folder.trim().to_owned(),
                        folder: form.folder.trim().to_owned(),
                    });
                }
                ui.label(RichText::new(JOIN_HINT).small().color(theme::muted(ui)));
            }
        }
        if let Some(run) = busy {
            ui.horizontal_wrapped(|ui| {
                ui.spinner();
                ui.label(format!("{} läuft …", run.label));
            });
        }
        job
    }

    fn project_list(&mut self, ui: &mut egui::Ui) {
        let projects = &mut self.projects;
        if let Some(error) = &projects.list_error {
            ui.colored_label(theme::danger(ui), format!("Projektliste: {error}"));
        }
        if projects.list.is_empty() {
            let text = match projects.loaded {
                true => NO_PROJECTS,
                false => LOADING,
            };
            ui.colored_label(theme::muted(ui), text);
            return;
        }
        let mut pick = None;
        egui::ScrollArea::vertical()
            .id_salt("projects_list")
            .max_height(160.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for summary in &projects.list {
                    let chosen = projects.selected.as_deref() == Some(summary.id.as_str());
                    let mut row = ui.selectable_label(chosen, list_line(summary));
                    if let Some(goal) = &summary.goal {
                        row = row.on_hover_text(format!("Ziel: {goal}"));
                    }
                    if row.clicked() {
                        pick = Some(summary.id.clone());
                    }
                }
            });
        if let Some(id) = pick {
            projects.select(Some(id));
        }
    }

    fn project_detail(&mut self, ui: &mut egui::Ui) -> Option<Asked> {
        let projects = &mut self.projects;
        let id = projects.selected.clone()?;
        let locked = projects.lock_reason(&id);
        let stale = projects.stale();
        if let Some(error) = &projects.status_error {
            ui.colored_label(theme::danger(ui), format!("Status: {error}"));
        }
        let Some(status) = &projects.status else {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Status wird gelesen …");
            });
            return None;
        };
        let input = DetailInput {
            status,
            gates: Gates::new(status.role, &status.state, locked),
            contacts: &projects.contacts,
            running: projects.running.iter().find(|run| run.project == id),
            stale,
        };
        let ask = detail::detail(ui, &input, &mut projects.drafts)?;
        Some((status.id.clone(), status.name.clone(), ask))
    }
}

/// Opens the form `wanted`, or closes it when it is open; an empty folder
/// starts as the local folder shown in the Explorer.
fn toggle(form: &mut NewProject, wanted: NewMode, here: Option<&str>) {
    if form.mode == wanted {
        form.mode = NewMode::Closed;
        return;
    }
    form.mode = wanted;
    if form.folder.is_empty() {
        form.folder = here.unwrap_or_default().to_owned();
    }
}

fn list_line(summary: &ProjectSummary) -> String {
    let name = &summary.name;
    let role = detail::role_text(summary.role);
    let state = detail::state_name_text(&summary.state);
    let devices = summary.devices;
    format!("{name} · {role} · {state} · {devices} Gerät(e)")
}

/// Runs `work` on its own thread; its answer wakes the UI.
fn spawn_worker<T: Send + 'static>(
    ctx: &egui::Context,
    name: &str,
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<Receiver<T>, String> {
    let (tx, rx) = crossbeam_channel::bounded(1);
    let ctx = ctx.clone();
    std::thread::Builder::new()
        .name(name.to_owned())
        .spawn(move || {
            let _ = tx.send(work());
            ctx.request_repaint();
        })
        .map(|_| rx)
        .map_err(|error| error.to_string())
}

/// One query: the list, the accepted direct contacts and the status of the
/// selected project (a member reads it over Share).
fn poll(query: u64, selected: Option<String>) -> PollResult {
    let list = project::list();
    let contacts = match Env::load() {
        Ok(env) => env
            .contacts
            .into_iter()
            .map(|contact| (contact.contact_id, contact.display_name))
            .collect(),
        Err(_) => Vec::new(),
    };
    PollResult {
        query,
        list,
        contacts,
        status: selected.map(|id| {
            let status = project::status(&id);
            (id, status)
        }),
    }
}

/// One action on its worker thread.
fn run_job(id: &str, job: ProjectJob, cancel: &AtomicBool) -> JobResult {
    let text = |text: String| JobOutcome { text, select: None };
    match job {
        ProjectJob::Start { goal, reason } => {
            let report = project::start(id, &goal, &reason, cancel)?;
            Ok(text(start_text(&report)))
        }
        ProjectJob::Submit => {
            let report = project::submit(id, cancel)?;
            Ok(text(submit_text(&report)))
        }
        ProjectJob::Resolve { path, keep, device } => {
            let report = project::resolve(id, &path, keep, Some(device.as_str()), cancel)?;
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
