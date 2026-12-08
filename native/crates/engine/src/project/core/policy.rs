//! Who may write where inside a project (plan C4 „Schreibregeln“, T6, T7):
//! with a running work order only inside the active work folders (user:
//! „Darf er in anderen Dateien in dem Projektordner Erst mal nichts
//! schreiben“) and there only once the freeze holds; without one, inside a
//! work folder with the interruption hint (user: „Kann er auch, ohne dass
//! ein Arbeitsauftrag aktiv ist im Skriptordner arbeiten? muss er ja können
//! zum Konflikte lösen.“ and „Unterbrechungskrypt mit dem Hinweis“), without
//! the hint while conflicts are open. `.se-project` changes only through
//! the project actions. Paths are relative to the project folder with `/`.
use super::types::PROJECT_DIR;
use super::work::WorkState;

/// The refusal while the running service has no host gate (N7-01), with the
/// limit of N6-03: processes of an older version (desktop window, `se mcp`,
/// Android app) know no freeze marks and are not detectable.
pub const STALE_GATE: &str = "Hintergrunddienst neu starten – die laufende Fassung schützt die Arbeitsordner nicht. Nach einem Update alle se-Prozesse dieses Geräts neu starten (Hintergrunddienst, Desktop-Fenster, `se mcp` der Agenten, Android-App) – ältere Fassungen kennen die Einfrier-Marken nicht.";

/// What a write touches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// One file or folder entry (write, edit, mkdir, the target of a copy).
    Entry,
    /// The entry and everything below it (remove, move, replace a folder).
    Tree,
}

/// Where a path lies relative to a project's work folders.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PathFacts {
    /// Inside `.se-project` (or, for a tree, containing it).
    pub project_data: bool,
    /// The work folder the path lies in.
    pub work_folder: Option<String>,
    /// A tree operation on the path reaches into a work folder below it.
    pub reaches_work_folder: bool,
    /// A tree operation on the path reaches parts outside every work folder.
    pub reaches_outside: bool,
}

/// The facts the decision needs besides the path (all local, C4).
#[derive(Clone, Debug, Default)]
pub struct WriteFacts<'a> {
    pub is_hub: bool,
    /// The share host is quiet for the current order (C4
    /// „Nebenläufigkeit im Share-Host“).
    pub host_quiet: bool,
    /// Hub: work folders whose pairs are not confirmed, with the cause.
    pub unconfirmed: &'a [(String, String)],
    /// The running background service has no host gate (N7-01).
    pub stale_gate: bool,
}

/// The decision for one write (D: `WriteDecision { allowed, hint }`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WriteDecision {
    pub allowed: bool,
    /// The refusal text, or the hint shown with an allowed write.
    pub hint: Option<String>,
}

impl WriteDecision {
    fn allow() -> Self {
        Self {
            allowed: true,
            hint: None,
        }
    }

    fn allow_with(hint: String) -> Self {
        Self {
            allowed: true,
            hint: Some(hint),
        }
    }

    fn refuse(text: String) -> Self {
        Self {
            allowed: false,
            hint: Some(text),
        }
    }
}

/// `path` without `./`, empty, duplicate or trailing separators, with `/`.
/// `None` when it climbs above the project folder.
pub fn normalize(path: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    Some(parts.join("/"))
}

/// A work folder in its comparable form (`.` = whole folder = empty).
fn folder_key(folder: &str) -> String {
    normalize(folder).unwrap_or_default()
}

fn fold_text(text: &str, fold: bool) -> String {
    if fold {
        text.to_lowercase()
    } else {
        text.to_owned()
    }
}

/// Whether `path` lies in `folder` or is `folder` itself (both normalized;
/// the empty folder is the whole project). `fold` compares without letter
/// case (Windows rule).
pub fn within(path: &str, folder: &str, fold: bool) -> bool {
    let (path, folder) = (fold_text(path, fold), fold_text(folder, fold));
    folder.is_empty()
        || path == folder
        || (path.len() > folder.len()
            && path.starts_with(&folder)
            && path.as_bytes()[folder.len()] == b'/')
}

/// The facts of `path` (relative to the project folder) for `change`.
pub fn path_facts(path: &str, work_folders: &[String], change: Change, fold: bool) -> PathFacts {
    let Some(path) = normalize(path) else {
        return PathFacts {
            project_data: true,
            ..PathFacts::default()
        };
    };
    let keys: Vec<(String, &String)> = work_folders.iter().map(|f| (folder_key(f), f)).collect();
    let work_folder = keys
        .iter()
        .filter(|(key, _)| within(&path, key, fold))
        .max_by_key(|(key, _)| key.len())
        .map(|(_, folder)| (*folder).clone());
    let mut facts = PathFacts {
        project_data: within(&path, PROJECT_DIR, fold),
        work_folder,
        ..PathFacts::default()
    };
    if change == Change::Tree && facts.work_folder.is_none() {
        facts.project_data |= path.is_empty() || within(PROJECT_DIR, &path, fold);
        facts.reaches_work_folder = keys.iter().any(|(key, _)| within(key, &path, fold));
        facts.reaches_outside = true;
    }
    facts
}

/// The decision for writing a path with `facts` in project `project`.
pub fn decide(
    project: &str,
    facts: &PathFacts,
    state: &WorkState,
    write: &WriteFacts,
) -> WriteDecision {
    if facts.project_data {
        return WriteDecision::refuse(format!(
            "Project Sync: `{PROJECT_DIR}` enthält die gemeinsamen Daten von Projekt `{project}` – Arbeitsordner, Regeln und Mitglieder über das Werkzeug `project` ändern."
        ));
    }
    let touches_work = facts.work_folder.is_some() || facts.reaches_work_folder;
    match state {
        WorkState::Active { .. } | WorkState::Submitting { .. }
            if facts.reaches_outside || facts.work_folder.is_none() =>
        {
            WriteDecision::refuse(format!(
                "Project Sync: In Projekt `{project}` läuft ein Arbeitsauftrag{}; währenddessen wird nur in den aktiven Arbeitsordnern geschrieben. In einen Arbeitsordner schreiben oder den Auftrag zuerst mit `project submit` abgeben.",
                goal_suffix(state)
            ))
        }
        WorkState::Submitting { .. } => WriteDecision::refuse(format!(
            "Project Sync: Abgabe läuft in Projekt `{project}` – Ergebnis abwarten (`project status`)."
        )),
        WorkState::Active { .. } => {
            if write.stale_gate {
                return WriteDecision::refuse(format!("Project Sync: {STALE_GATE}"));
            }
            if write.is_hub {
                if let Some(folder) = &facts.work_folder {
                    if let Some((_, cause)) = write.unconfirmed.iter().find(|(f, _)| f == folder) {
                        return WriteDecision::refuse(format!(
                            "Project Sync: Einfrieren noch nicht bestätigt ({cause}) – `project status` abwarten, danach betroffene Dateien neu lesen."
                        ));
                    }
                }
            }
            if !write.host_quiet {
                return WriteDecision::refuse(
                    "Project Sync: Eine Übertragung eines anderen Geräts in einen Arbeitsordner läuft noch – Schreiben dort bis zu ihrem Ende gesperrt (`project status` zeigt, wann es frei ist)."
                        .into(),
                );
            }
            WriteDecision::allow()
        }
        WorkState::Conflicts { .. } => WriteDecision::allow(),
        WorkState::Idle | WorkState::Submitted { .. } if touches_work => WriteDecision::allow_with(format!(
            "Project Sync: Kein Arbeitsauftrag aktiv in Projekt `{project}` – im Normalfall zuerst `project start` mit Ziel und Grund; ohne Auftrag nur zum Lösen von Konflikten."
        )),
        WorkState::Idle | WorkState::Submitted { .. } => WriteDecision::allow(),
    }
}

fn goal_suffix(state: &WorkState) -> String {
    match state.goal() {
        Some(goal) if !goal.is_empty() => format!(" („{goal}“)"),
        _ => String::new(),
    }
}

/// Whether `start` may run in `state` (C4 „Arbeitszustände“): a second
/// `start` joins a running order (T9); `Submitted` and `Submitting` wait
/// for their result.
pub fn check_start(state: &WorkState) -> Result<(), String> {
    match state {
        WorkState::Submitted { .. } | WorkState::Submitting { .. } => {
            Err("Abgabe läuft noch – Ergebnis abwarten (`project status`).".into())
        }
        WorkState::Idle | WorkState::Active { .. } | WorkState::Conflicts { .. } => Ok(()),
    }
}

/// Whether `resolve` may run in `state` (C4: a resolve needs a fresh run of
/// the pair, which the freeze holds back).
pub fn check_resolve(state: &WorkState) -> Result<(), String> {
    match state {
        WorkState::Active { .. } | WorkState::Submitting { .. } => {
            Err("Erst `project submit` – Konflikte danach lösen.".into())
        }
        WorkState::Submitted { .. } => {
            Err("Abgabe läuft noch – Ergebnis abwarten (`project status`).".into())
        }
        WorkState::Idle | WorkState::Conflicts { .. } => Ok(()),
    }
}

/// Checks and normalizes the work folders of a project (C3): relative,
/// no `..`, not `.se-project` or inside it, none inside another (B4-13),
/// no duplicates. `.` is the whole folder. `fold` compares without letter
/// case (Windows rule).
pub fn validate_work_folders(folders: &[String], fold: bool) -> Result<Vec<String>, String> {
    let mut checked: Vec<String> = Vec::new();
    for folder in folders {
        let trimmed = folder.trim();
        if trimmed.is_empty() {
            return Err(
                "Ein Arbeitsordner ist ein relativer Pfad (`.` = ganzer Projektordner).".into(),
            );
        }
        if trimmed.starts_with('/') || trimmed.starts_with('\\') || trimmed.contains(':') {
            return Err(format!(
                "Arbeitsordner `{folder}` ist kein relativer Pfad im Projektordner."
            ));
        }
        if trimmed.split(['/', '\\']).any(|part| part == "..") {
            return Err(format!("Arbeitsordner `{folder}` enthält `..`."));
        }
        let key = normalize(trimmed).unwrap_or_default();
        if !key.is_empty() && within(&key, PROJECT_DIR, fold) {
            return Err(format!("`{PROJECT_DIR}` ist nie ein Arbeitsordner."));
        }
        let shown = if key.is_empty() {
            ".".to_string()
        } else {
            key.clone()
        };
        for earlier in &checked {
            let earlier_key = folder_key(earlier);
            if within(&key, &earlier_key, fold) || within(&earlier_key, &key, fold) {
                let (inner, outer) = if within(&key, &earlier_key, fold) {
                    (shown.as_str(), earlier.as_str())
                } else {
                    (earlier.as_str(), shown.as_str())
                };
                return Err(format!(
                    "`{inner}` liegt in `{outer}` – nur einen davon angeben."
                ));
            }
        }
        checked.push(shown);
    }
    Ok(checked)
}

#[cfg(test)]
#[path = "policy_tests.rs"]
mod tests;
