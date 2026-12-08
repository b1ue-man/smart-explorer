//! State of the window „Projekte“ (Project Sync M9, plan C7 „Desktop“): the
//! cached list and status, the query and actions on worker threads, the
//! drafts, and which action role and work state allow. Pure: the engine
//! runs only on the worker threads of `projects_ui.rs`.
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crossbeam_channel::Receiver;

use crate::project::{Keep, ProjectStatus, ProjectSummary, Role, WorkState};

/// How often the open window asks again (plan C7: „alle 5 s“), counted from
/// the answer of the previous query.
pub(in crate::app) const POLL_EVERY: Duration = Duration::from_secs(5);

pub(in crate::app) const BUSY: &str = "Ein Vorgang dieses Projekts läuft noch – Ergebnis abwarten.";
pub(in crate::app) const STALE: &str = "Der Status wird nach dem letzten Vorgang neu gelesen.";
pub(in crate::app) const HUB_ONLY: &str = "Nur auf dem Hauptgerät.";
pub(in crate::app) const DURING_ORDER: &str = "Nicht während eines Auftrags – erst abgeben.";
pub(in crate::app) const ORDER_RUNS: &str = "Ein Auftrag läuft schon – erst abgeben.";
pub(in crate::app) const SUBMIT_RUNS: &str = "Die Abgabe läuft noch – Ergebnis abwarten.";
pub(in crate::app) const NO_ORDER: &str = "Es läuft kein Auftrag.";
pub(in crate::app) const SUBMIT_FIRST: &str = "Erst abgeben – Konflikte danach lösen.";

/// What a button of the window asks the engine for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum ProjectAction {
    Start,
    Submit,
    Resolve,
    WorkFolders,
    Rules,
    CacheMinutes,
    AddMember,
    RemoveMember,
    Leave,
    Open,
}

/// Whether `action` may run on a device with `role` in `state`. Start only
/// without an order and without open conflicts, submit only while the order
/// runs, resolve only with open conflicts; the project's settings and new
/// members only on the hub and not while an order holds the work folders
/// (the engine refuses those too: `members::refuse_during_order`).
pub(in crate::app) fn allowed(
    role: Role,
    state: &WorkState,
    action: ProjectAction,
) -> Result<(), &'static str> {
    let hub_only = || match role {
        Role::Hub => Ok(()),
        Role::Member => Err(HUB_ONLY),
    };
    match action {
        ProjectAction::Open | ProjectAction::Leave => Ok(()),
        // As the engine (`check_start`) and the Android page: a new order
        // also from open conflicts.
        ProjectAction::Start => match state {
            WorkState::Idle | WorkState::Conflicts { .. } => Ok(()),
            WorkState::Active { .. } => Err(ORDER_RUNS),
            WorkState::Submitting { .. } | WorkState::Submitted { .. } => Err(SUBMIT_RUNS),
        },
        ProjectAction::Submit => match state {
            WorkState::Active { .. } => Ok(()),
            WorkState::Submitting { .. } | WorkState::Submitted { .. } => Err(SUBMIT_RUNS),
            WorkState::Idle | WorkState::Conflicts { .. } => Err(NO_ORDER),
        },
        // As `check_resolve`: conflicts of background runs stay open in
        // `Idle`; the window offers a resolve only per listed conflict.
        ProjectAction::Resolve => match state {
            WorkState::Idle | WorkState::Conflicts { .. } => Ok(()),
            WorkState::Active { .. } | WorkState::Submitting { .. } => Err(SUBMIT_FIRST),
            WorkState::Submitted { .. } => Err(SUBMIT_RUNS),
        },
        ProjectAction::WorkFolders | ProjectAction::Rules | ProjectAction::AddMember => {
            hub_only()?;
            if state.is_frozen() {
                Err(DURING_ORDER)
            } else {
                Ok(())
            }
        }
        ProjectAction::CacheMinutes | ProjectAction::RemoveMember => hub_only(),
    }
}

/// [`allowed`] for one shown status, plus the lock of a running action or
/// of a status older than the last action (every action but `Open`).
#[derive(Clone, Copy)]
pub(in crate::app) struct Gates<'a> {
    role: Role,
    state: &'a WorkState,
    locked: Option<&'static str>,
}

impl<'a> Gates<'a> {
    pub(in crate::app) fn new(
        role: Role,
        state: &'a WorkState,
        locked: Option<&'static str>,
    ) -> Self {
        Self {
            role,
            state,
            locked,
        }
    }

    pub(in crate::app) fn check(&self, action: ProjectAction) -> Result<(), &'static str> {
        if action != ProjectAction::Open {
            if let Some(reason) = self.locked {
                return Err(reason);
            }
        }
        allowed(self.role, self.state, action)
    }
}

/// One engine call the user asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) enum ProjectJob {
    Start {
        goal: String,
        reason: String,
    },
    Submit,
    Resolve {
        path: String,
        keep: Keep,
        device: String,
    },
    WorkFolders(Vec<String>),
    Rules(Vec<String>),
    CacheMinutes(u32),
    AddMember {
        contact: String,
        folder: Option<String>,
    },
    RemoveMember {
        device: String,
    },
    Leave,
    Create {
        name: String,
        folder: String,
        work_folders: Vec<String>,
    },
    Join {
        contact: String,
        hub_folder: String,
        folder: String,
    },
}

impl ProjectJob {
    pub(in crate::app) fn label(&self) -> &'static str {
        match self {
            ProjectJob::Start { .. } => "Auftrag starten",
            ProjectJob::Submit => "Abgeben",
            ProjectJob::Resolve { .. } => "Konflikt lösen",
            ProjectJob::WorkFolders(_) => "Arbeitsordner speichern",
            ProjectJob::Rules(_) => "Regeln speichern",
            ProjectJob::CacheMinutes(_) => "Lesecache speichern",
            ProjectJob::AddMember { .. } => "Mitglied hinzufügen",
            ProjectJob::RemoveMember { .. } => "Mitglied entfernen",
            ProjectJob::Leave => "Projekt verlassen",
            ProjectJob::Create { .. } => "Projekt anlegen",
            ProjectJob::Join { .. } => "Beitreten",
        }
    }

    /// Start (up to about 3 min), submit and resolve (up to 600 s) wait
    /// long and take a cancel flag.
    pub(in crate::app) fn cancellable(&self) -> bool {
        matches!(
            self,
            ProjectJob::Start { .. } | ProjectJob::Submit | ProjectJob::Resolve { .. }
        )
    }
}

/// What the window asks of the app after drawing.
pub(in crate::app) enum UiAsk {
    Run(ProjectJob),
    /// A new Explorer tab on the merged view `project://<ID>/` (plan C2, C7).
    OpenView,
    /// A new Explorer tab on this device's project folder.
    OpenFolder(String),
    /// The window „Sync-Setups“, where the user confirms safety stops.
    SyncSetups,
}

/// One answer of the background query.
pub(in crate::app) struct PollResult {
    /// Number of the query ([`ProjectsUi::next_gen`]).
    pub(in crate::app) query: u64,
    pub(in crate::app) list: Result<Vec<ProjectSummary>, String>,
    /// Accepted direct contacts: (contact ID, display name).
    pub(in crate::app) contacts: Vec<(String, String)>,
    /// Project ID and its status, when one was selected.
    pub(in crate::app) status: Option<(String, Result<ProjectStatus, String>)>,
}

/// What a successful action leaves for the notice line.
pub(in crate::app) struct JobOutcome {
    pub(in crate::app) text: String,
    /// Project to select afterwards (created or joined).
    pub(in crate::app) select: Option<String>,
}

pub(in crate::app) type JobResult = Result<JobOutcome, String>;

/// An action on its worker thread.
pub(in crate::app) struct Running {
    /// Project ID; empty for create and join.
    pub(in crate::app) project: String,
    pub(in crate::app) label: String,
    pub(in crate::app) job: ProjectJob,
    /// Set for [`ProjectJob::cancellable`] jobs.
    pub(in crate::app) cancel: Option<Arc<AtomicBool>>,
    pub(in crate::app) rx: Receiver<JobResult>,
}

/// Inputs of the selected project.
#[derive(Default)]
pub(in crate::app) struct Drafts {
    /// The project these drafts belong to.
    pub(in crate::app) project: String,
    pub(in crate::app) goal: String,
    pub(in crate::app) reason: String,
    pub(in crate::app) work_folders: String,
    pub(in crate::app) rules: String,
    pub(in crate::app) cache_minutes: String,
    pub(in crate::app) contact: String,
    pub(in crate::app) member_folder: String,
    pub(in crate::app) confirm_leave: bool,
    pub(in crate::app) confirm_remove: Option<String>,
    /// Take the stored settings again from the next status.
    pub(in crate::app) refill_settings: bool,
}

impl Drafts {
    /// Fresh drafts for another project; the settings from `status` when
    /// they are new or were just saved.
    pub(in crate::app) fn sync_from(&mut self, status: &ProjectStatus) {
        if self.project != status.id {
            *self = Drafts {
                project: status.id.clone(),
                refill_settings: true,
                ..Drafts::default()
            };
        }
        if std::mem::take(&mut self.refill_settings) {
            self.work_folders = status.work_folders.join("\n");
            self.rules = status.rules.join("\n");
            self.cache_minutes = status.cache_minutes.to_string();
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) enum NewMode {
    #[default]
    Closed,
    Create,
    Join,
}

/// Inputs of „Projekt anlegen“ and „Beitreten“.
#[derive(Default)]
pub(in crate::app) struct NewProject {
    pub(in crate::app) mode: NewMode,
    pub(in crate::app) name: String,
    /// This device's project folder (create and join).
    pub(in crate::app) folder: String,
    pub(in crate::app) work_folders: String,
    pub(in crate::app) contact: String,
    pub(in crate::app) hub_folder: String,
}

/// Everything the window „Projekte“ keeps (one field of `App`).
#[derive(Default)]
pub(in crate::app) struct ProjectsUi {
    pub(in crate::app) open: bool,
    /// A query answered at least once.
    pub(in crate::app) loaded: bool,
    pub(in crate::app) list: Vec<ProjectSummary>,
    pub(in crate::app) list_error: Option<String>,
    pub(in crate::app) contacts: Vec<(String, String)>,
    pub(in crate::app) selected: Option<String>,
    pub(in crate::app) status: Option<ProjectStatus>,
    pub(in crate::app) status_error: Option<String>,
    /// The single query in flight.
    pub(in crate::app) poll: Option<Receiver<PollResult>>,
    pub(in crate::app) next_poll: Option<Instant>,
    /// Ask again right after the query in flight.
    pub(in crate::app) poll_again: bool,
    /// Number of the last query started.
    pub(in crate::app) poll_gen: u64,
    /// The shown status came from this query.
    pub(in crate::app) status_gen: u64,
    /// Queries before this number started before the last action ended.
    pub(in crate::app) fresh_from: u64,
    pub(in crate::app) running: Vec<Running>,
    /// The merged view being opened on its worker thread („Projekt öffnen“).
    pub(in crate::app) view: Option<Receiver<crate::connect::ConnectResult>>,
    /// Last result or failure of an action: (text, is error).
    pub(in crate::app) notice: Option<(String, bool)>,
    pub(in crate::app) drafts: Drafts,
    pub(in crate::app) new_project: NewProject,
}

impl ProjectsUi {
    pub(in crate::app) fn open_window(&mut self) {
        self.open = true;
        self.refresh_now();
    }

    /// Asks again at once, or right after the query in flight.
    pub(in crate::app) fn refresh_now(&mut self) {
        if self.poll.is_some() {
            self.poll_again = true;
        } else {
            self.next_poll = Some(Instant::now());
        }
    }

    pub(in crate::app) fn poll_due(&self, now: Instant) -> bool {
        let due = match self.next_poll {
            Some(at) => at <= now,
            None => true,
        };
        self.open && self.poll.is_none() && due
    }

    /// The number of the query about to start.
    pub(in crate::app) fn next_gen(&mut self) -> u64 {
        self.poll_gen += 1;
        self.poll_gen
    }

    pub(in crate::app) fn busy(&self, project: &str) -> bool {
        self.running.iter().any(|run| run.project == project)
    }

    /// The shown status started before the last action ended.
    pub(in crate::app) fn stale(&self) -> bool {
        self.status_gen < self.fresh_from
    }

    /// Why the actions of `project` wait, if they do.
    pub(in crate::app) fn lock_reason(&self, project: &str) -> Option<&'static str> {
        if self.busy(project) {
            Some(BUSY)
        } else if self.stale() {
            Some(STALE)
        } else {
            None
        }
    }

    /// Selects `id`; returns whether the selection changed.
    pub(in crate::app) fn select(&mut self, id: Option<String>) -> bool {
        if self.selected == id {
            return false;
        }
        self.selected = id;
        self.status = None;
        self.status_error = None;
        self.refresh_now();
        true
    }

    /// Takes a query's answer over. A status counts only for the selected
    /// project and only from a query started after the last action; a
    /// selection disappears only from such a list.
    pub(in crate::app) fn apply_poll(&mut self, result: PollResult, now: Instant) {
        self.poll = None;
        self.loaded = true;
        let current = result.query >= self.fresh_from;
        match result.list {
            Ok(list) => {
                self.list = list;
                self.list_error = None;
            }
            Err(error) => self.list_error = Some(error),
        }
        self.contacts = result.contacts;
        if let Some((id, status)) = result.status {
            if current && self.selected.as_deref() == Some(id.as_str()) {
                match status {
                    Ok(status) => {
                        self.drafts.sync_from(&status);
                        self.status = Some(status);
                        self.status_gen = result.query;
                        self.status_error = None;
                    }
                    Err(error) => self.status_error = Some(error),
                }
            }
        }
        let listed = |id: &String| self.list.iter().any(|project| project.id == *id);
        let keep = self.selected.clone().filter(|id| !current || listed(id));
        let first = self.list.first().map(|project| project.id.clone());
        let changed = self.select(keep.or(first));
        let again = std::mem::take(&mut self.poll_again) || changed;
        self.next_poll = Some(if again { now } else { now + POLL_EVERY });
    }

    /// The query thread ended without an answer.
    pub(in crate::app) fn poll_failed(&mut self, now: Instant) {
        self.poll = None;
        self.list_error = Some("Abfrage ohne Ergebnis beendet.".into());
        self.next_poll = Some(now + POLL_EVERY);
    }

    /// Takes an action's result over; returns the notice text and whether
    /// it is a failure. The actions of the project stay locked until a
    /// status from a later query arrives.
    pub(in crate::app) fn finish(&mut self, run: &Running, result: JobResult) -> (String, bool) {
        let (project, label) = (run.project.as_str(), run.label.as_str());
        self.fresh_from = self.poll_gen + 1;
        self.refresh_now();
        let own = self.drafts.project == project;
        if run.job == ProjectJob::Leave {
            self.drafts.confirm_leave = false;
        }
        let (text, error) = match result {
            Ok(outcome) => {
                match &run.job {
                    ProjectJob::Start { .. } if own => {
                        self.drafts.goal.clear();
                        self.drafts.reason.clear();
                    }
                    ProjectJob::WorkFolders(_)
                    | ProjectJob::Rules(_)
                    | ProjectJob::CacheMinutes(_)
                        if own =>
                    {
                        self.drafts.refill_settings = true;
                    }
                    ProjectJob::AddMember { .. } if own => {
                        self.drafts.contact.clear();
                        self.drafts.member_folder.clear();
                    }
                    ProjectJob::RemoveMember { .. } if own => self.drafts.confirm_remove = None,
                    ProjectJob::Leave if self.selected.as_deref() == Some(project) => {
                        self.select(None);
                    }
                    ProjectJob::Create { .. } | ProjectJob::Join { .. } => {
                        self.new_project = NewProject::default();
                    }
                    _ => {}
                }
                if let Some(id) = outcome.select {
                    self.select(Some(id));
                }
                (format!("{label}: {}", outcome.text), false)
            }
            Err(error) => (format!("{label}: {error}"), true),
        };
        self.notice = Some((text.clone(), error));
        (text, error)
    }
}

/// Work folders typed one per line.
pub(in crate::app) fn folder_lines(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Rules typed one per line (gitignore form: leading blanks count).
pub(in crate::app) fn rule_lines(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim_end)
        .filter(|line| !line.trim().is_empty())
        .map(str::to_owned)
        .collect()
}

/// The read-cache lifetime typed in minutes (the engine checks the range).
pub(in crate::app) fn parse_minutes(text: &str) -> Result<u32, &'static str> {
    text.trim()
        .parse()
        .map_err(|_| "Minuten als ganze Zahl angeben.")
}

#[cfg(test)]
#[path = "projects_state_tests.rs"]
mod tests;
