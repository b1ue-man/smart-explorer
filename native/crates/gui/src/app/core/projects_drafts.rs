//! Inputs of the window „Projekte“ (Project Sync M9, plan C7 „Desktop“): the
//! drafts of the selected project, the form „Projekt anlegen“/„Beitreten“
//! and how typed lines and minutes are read. Split from `projects_state.rs`
//! to keep it under 500 lines.
use crate::project::ProjectStatus;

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
