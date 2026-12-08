//! `cleanup` (plan C3 „Aufräumen“, B3-16; C4 „Reihenfolge Zustand →
//! Marken“, N6-02 Nr. 3): removes the managed setups whose project is
//! missing or unreadable on this device, the job states of managed setup
//! IDs without a setup (Tor 2 R22-N-02, `cleanup_setups.rs`), and the
//! freeze marks without a reason: marks of a project this device no longer
//! has, marks under a lock ID that is no pair of the project, marks of a
//! member that is no member or not frozen by its last valid state, and the
//! hub's own marks without an order (`freeze::clear_stale_hub_marks_locked`).
//! Marks change only under the store lock; the lock IDs of the wanted
//! setups are resolved before it. Marks of a project whose entry is
//! unreadable stay (a mark that stays only blocks writes). `orphans` runs
//! the same judgement without removing anything, without the store lock and
//! with the lock IDs the work file noted; `status` names its findings (C3:
//! „`status` nennt beides“) and every unreadable project entry with its
//! unprotected work folders first (A-44, Tor 2 R12-N-03).
use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use super::env::Env;
use super::freeze;
use super::jobs::{self, WantedSetup, HUB_REASON};
use crate::bisync::freeze_marks::{self, FreezeMark};
use crate::project::core::types::ProjectRecord;
use crate::project::core::work::WorkFile;

#[path = "cleanup_setups.rs"]
mod setups;

/// Prefix of a member's freeze reason (`jobs::member_reason`).
const MEMBER_REASON_PREFIX: &str = "member-";

/// What `cleanup` removed and what it left with a reason.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct CleanupReport {
    /// „<Name> (<Setup-ID>, Projekt <ID>)“.
    pub removed_setups: Vec<String>,
    /// „<Projekt> (<Grund>): Marke `<Grund>` unter Paar <ID>…“.
    pub removed_marks: Vec<String>,
    /// What stayed or failed, each with the next step; also the removed
    /// job states without a setup.
    pub notes: Vec<String>,
}

/// One pass of [`cleanup`] or of [`orphans`].
struct Pass {
    /// `Mode::Report`: `removed_*` name what would go.
    report: CleanupReport,
    /// The notes on unreadable project entries (also in `report.notes`).
    unreadable: Vec<String>,
    /// „<Setup-ID> (<Projekt>)“ of each job state without a setup that went
    /// (`Mode::Report`: that would go).
    states: Vec<String>,
}

/// The pairs of one hub project as far as its marks are concerned.
#[derive(Default)]
struct Pairs {
    /// Every lock ID of the project's pairs (resolved now, kept by the
    /// tick, of the running order, of a relocation not finished yet).
    all: BTreeSet<String>,
    /// Per member reason the lock IDs of that member's pairs.
    member: BTreeMap<String, BTreeSet<String>>,
    /// Member reasons whose member is a member and frozen by its last valid
    /// state.
    frozen: BTreeSet<String>,
    /// Setup ID → member device of the wanted setups.
    devices: BTreeMap<String, String>,
}

impl Pairs {
    fn add(&mut self, device_id: &str, lock_id: &str) {
        if lock_id.is_empty() {
            return;
        }
        let lock_id = lock_id.to_ascii_lowercase();
        self.all.insert(lock_id.clone());
        if !device_id.is_empty() {
            self.member
                .entry(jobs::member_reason(device_id))
                .or_default()
                .insert(lock_id);
        }
    }

    /// What the work file of the hub adds (read under the store lock).
    fn add_work(&mut self, record: &ProjectRecord, work: &WorkFile) {
        for (job_id, lock_id) in &work.lock_ids {
            let device = self.devices.get(job_id).cloned().unwrap_or_default();
            self.add(&device, lock_id);
        }
        for pair in &work.pairs {
            self.add(&pair.device_id, &pair.lock_id);
            if let Some(previous) = &pair.previous_lock_id {
                self.add(&pair.device_id, previous);
            }
        }
        for seen in &work.members {
            let member = record
                .members
                .iter()
                .any(|member| member.device_id == seen.device_id);
            if seen.frozen && member {
                self.frozen.insert(jobs::member_reason(&seen.device_id));
            }
        }
    }
}

/// What happens to one mark.
enum Verdict {
    Keep,
    /// Stays; the text says why and what to do.
    Note(String),
    /// Goes; the text names the project and why.
    Remove(String),
}

/// Whether a pass removes or only reports.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// `cleanup`: removes, under the store lock.
    Remove,
    /// `status`: names what `cleanup` would remove; removes nothing and
    /// takes no lock (C3 „Aufräumen“: „`status` nennt beides“).
    Report,
}

/// Removes orphaned setups and marks without a reason on this device.
pub fn cleanup(env: &Env) -> Result<CleanupReport, String> {
    cleanup_in(env, &|_| true)
}

/// What [`cleanup`] would remove for the project `project_id` and for no
/// project of this device (orphaned setups, job states without a setup,
/// marks of unknown projects), after the unreadable project entries, each
/// text with the next step; nothing is removed.
pub fn orphans(env: &Env, project_id: &str) -> Result<Vec<String>, String> {
    let load = env
        .store
        .load()
        .map_err(|error| format!("Projektliste: {error}"))?;
    let known: BTreeSet<&str> = load.projects.iter().map(|r| r.id.as_str()).collect();
    orphans_in(env, &|id: &str| id == project_id || !known.contains(id))
}

/// [`cleanup`] for the projects `scope` accepts (by project ID; marks whose
/// project is unknown are asked with an empty ID). Tests run beside the
/// setups and marks of other tests in the same data folder.
fn cleanup_in(env: &Env, scope: &dyn Fn(&str) -> bool) -> Result<CleanupReport, String> {
    let pass = sweep(env, scope, Mode::Remove)?;
    let mut report = pass.report;
    report.notes.extend(pass.states.into_iter().map(|state| {
        format!("Job-Zustand ohne Setup entfernt: {state} – ein neues Setup mit dieser ID beginnt ohne alten Zustand.")
    }));
    Ok(report)
}

/// [`orphans`] for the projects `scope` accepts.
fn orphans_in(env: &Env, scope: &dyn Fn(&str) -> bool) -> Result<Vec<String>, String> {
    let pass = sweep(env, scope, Mode::Report)?;
    let setups = pass
        .report
        .removed_setups
        .into_iter()
        .map(|setup| format!("Verwaistes Setup {setup} – `project cleanup` entfernt es."));
    let states = pass.states.into_iter().map(|state| {
        format!("Job-Zustand ohne Setup {state} – `project cleanup` entfernt ihn, damit ein neues Setup mit dieser ID ihn nicht übernimmt.")
    });
    let marks = pass
        .report
        .removed_marks
        .into_iter()
        .map(|mark| format!("Marke ohne Grund: {mark} – `project cleanup` entfernt sie."));
    let mut named = pass.unreadable;
    named.extend(setups.chain(states).chain(marks));
    Ok(named)
}

/// The note on an unreadable project entry (A-44, Tor 2 R12-N-03): its
/// project folder is unknown, so no work folder of it is guarded.
fn unreadable_entry(file: &str, reason: &str) -> String {
    format!(
        "Projekteintrag {file} unlesbar: {reason} – seine Arbeitsordner sind ungeschützt (Schreibanfragen anderer Geräte werden dort nicht geprüft), seine Setups gelten als verwaist, seine Marken bleiben. Soll das Projekt bleiben, den Eintrag vor `project cleanup` reparieren, sonst entfernen."
    )
}

/// One pass of [`cleanup`] (`Mode::Remove`) or of [`orphans`]
/// (`Mode::Report`, then `removed_*` name what would go).
fn sweep(env: &Env, scope: &dyn Fn(&str) -> bool, mode: Mode) -> Result<Pass, String> {
    let mut report = CleanupReport::default();
    let load = env
        .store
        .load()
        .map_err(|error| format!("Projektliste: {error}"))?;
    let registered: BTreeMap<&str, &ProjectRecord> = load
        .projects
        .iter()
        .map(|record| (record.id.as_str(), record))
        .collect();
    let mut broken = BTreeSet::new();
    let mut unreadable = Vec::new();
    for (file, reason) in &load.broken {
        if let Some(id) = file.strip_suffix(".conf") {
            broken.insert(id.to_owned());
        }
        unreadable.push(unreadable_entry(file, reason));
    }
    report.notes.extend(unreadable.iter().cloned());
    let projects = setups::Projects {
        registered: &registered,
        broken: &broken,
    };
    let states = setups::sweep_setups(&projects, scope, mode, &mut report);
    if mode == Mode::Report && freeze_marks::all().is_ok_and(|marks| marks.is_empty()) {
        // No mark at all: `status` resolves no lock ID.
        return Ok(Pass {
            report,
            unreadable,
            states,
        });
    }
    let mut pairs = wanted_pairs(env, &load.projects, scope, mode, &mut report);

    let _guard = match mode {
        Mode::Remove => Some(env.store.lock()?),
        Mode::Report => None,
    };
    for record in load
        .projects
        .iter()
        .filter(|record| record.is_hub() && scope(record.id.as_str()))
    {
        let work = match env.store.work_file(&record.id) {
            Ok(work) => work,
            Err(error) => {
                pairs.remove(&record.id);
                report.notes.push(format!(
                    "Projekt {}: Arbeitszustand unlesbar ({error}) – seine Marken bleiben.",
                    record.name
                ));
                continue;
            }
        };
        let stale = match mode {
            Mode::Remove => freeze::clear_stale_hub_marks_locked(&work),
            Mode::Report => freeze::stale_hub_marks(&work).map(|ids| ids.len()),
        };
        match stale {
            Ok(0) => {}
            Ok(count) => report.removed_marks.push(format!(
                "{}: {count} Marke(n) `{HUB_REASON}` ohne laufenden Auftrag",
                record.name
            )),
            Err(error) => report.notes.push(format!(
                "Projekt {}: {error} – erneut `project cleanup` aufrufen.",
                record.name
            )),
        }
        if let Some(found) = pairs.get_mut(&record.id) {
            found.add_work(record, &work);
        }
    }
    // A mark without readable content names no project: it is ownerless
    // only when every hub project in scope has all its pairs known.
    let all_known = load
        .projects
        .iter()
        .filter(|record| record.is_hub() && scope(record.id.as_str()))
        .all(|record| pairs.contains_key(&record.id));
    let known = Known {
        registered: &registered,
        broken: &broken,
        pairs: &pairs,
        all_known,
    };
    let marks =
        freeze_marks::all().map_err(|error| format!("Einfrier-Marken nicht lesbar: {error}"))?;
    for (lock_id, mark) in &marks {
        let verdict = judge(lock_id, mark, &known, scope);
        match verdict {
            Verdict::Keep => {}
            Verdict::Note(text) => report.notes.push(text),
            Verdict::Remove(why) if mode == Mode::Report => report.removed_marks.push(format!(
                "{why}: Marke `{}` unter Paar {}",
                mark.reason,
                short(lock_id)
            )),
            Verdict::Remove(why) => match freeze_marks::clear(lock_id, &mark.reason) {
                Ok(()) => report.removed_marks.push(format!(
                    "{why}: Marke `{}` unter Paar {}",
                    mark.reason,
                    short(lock_id)
                )),
                Err(error) => report.notes.push(format!(
                    "Marke `{}` unter Paar {} nicht entfernt: {error} – erneut `project cleanup` aufrufen.",
                    mark.reason,
                    short(lock_id)
                )),
            },
        }
    }
    Ok(Pass {
        report,
        unreadable,
        states,
    })
}

/// The pairs of every hub project in scope from its wanted setups, their
/// lock IDs resolved like the run (`Mode::Report`: as the work file noted
/// them). A project whose setups or lock IDs are not all known is left
/// out: its marks stay.
fn wanted_pairs(
    env: &Env,
    projects: &[ProjectRecord],
    scope: &dyn Fn(&str) -> bool,
    mode: Mode,
    report: &mut CleanupReport,
) -> BTreeMap<String, Pairs> {
    let mut found = BTreeMap::new();
    for record in projects
        .iter()
        .filter(|record| record.is_hub() && scope(record.id.as_str()))
    {
        let setups = match jobs::wanted(record, crate::masks::host_setting_tails()) {
            Ok(setups) => setups,
            Err(error) => {
                report.notes.push(format!(
                    "Projekt {}: Setups nicht bestimmbar ({error}) – seine Marken bleiben.",
                    record.name
                ));
                continue;
            }
        };
        let (lock_ids, failed) = match mode {
            Mode::Remove => freeze::current_lock_ids(&setups),
            Mode::Report => noted_lock_ids(env, record, &setups),
        };
        if !failed.is_empty() {
            let named: Vec<String> = failed
                .iter()
                .map(|(job_id, error)| format!("{job_id}: {error}"))
                .collect();
            report.notes.push(format!(
                "Projekt {}: Paarkennung nicht bestimmbar ({}) – seine Marken bleiben.",
                record.name,
                named.join("; ")
            ));
            continue;
        }
        let mut pairs = Pairs::default();
        for setup in &setups {
            pairs
                .devices
                .insert(setup.job.id.clone(), setup.device_id.clone());
            if let Some(lock_id) = lock_ids.get(&setup.job.id) {
                pairs.add(&setup.device_id, lock_id);
            }
        }
        found.insert(record.id.clone(), pairs);
    }
    found
}

/// The lock IDs of `setups` as the runs and the hub's tick noted them in
/// the work file: `status` resolves no endpoint (a Share target would open
/// a connection). A setup without a noted ID fails like an unresolvable one.
fn noted_lock_ids(env: &Env, record: &ProjectRecord, setups: &[WantedSetup]) -> LockIds {
    let noted = match env.store.work_file(&record.id) {
        Ok(work) => work.lock_ids,
        Err(error) => return (BTreeMap::new(), vec![(record.id.clone(), error)]),
    };
    let mut ids = BTreeMap::new();
    let mut failed = Vec::new();
    for setup in setups {
        match noted.get(&setup.job.id) {
            Some(id) => {
                ids.insert(setup.job.id.clone(), id.clone());
            }
            None => failed.push((setup.job.id.clone(), "noch nicht ermittelt".to_owned())),
        }
    }
    (ids, failed)
}

/// Lock IDs by job ID, and the jobs whose ID is unknown with the reason.
type LockIds = (BTreeMap<String, String>, Vec<(String, String)>);

/// What a pass knows when it judges the marks.
struct Known<'a> {
    registered: &'a BTreeMap<&'a str, &'a ProjectRecord>,
    /// Project IDs whose entry is unreadable.
    broken: &'a BTreeSet<String>,
    pairs: &'a BTreeMap<String, Pairs>,
    /// Every hub project in scope has all its pairs in `pairs`.
    all_known: bool,
}

/// Whether the mark `mark` under `lock_id` still has a reason.
fn judge(
    lock_id: &str,
    mark: &FreezeMark,
    known: &Known<'_>,
    scope: &dyn Fn(&str) -> bool,
) -> Verdict {
    let (registered, broken, pairs) = (known.registered, known.broken, known.pairs);
    let owner = match &mark.info {
        Some(info) => Some(info.project_id.clone()),
        None => pairs
            .iter()
            .find(|(_, found)| found.all.contains(lock_id))
            .map(|(id, _)| id.clone()),
    };
    let Some(project) = owner else {
        if !scope("") {
            return Verdict::Keep;
        }
        if !broken.is_empty() {
            return Verdict::Note(format!(
                "Marke `{}` unter Paar {} unlesbar und keinem Projekt zuzuordnen – bleibt, solange Projekteinträge unlesbar sind.",
                mark.reason,
                short(lock_id)
            ));
        }
        if !known.all_known {
            return Verdict::Note(format!(
                "Marke `{}` unter Paar {} unlesbar und keinem Projekt zuzuordnen – bleibt, solange Paarkennungen nicht bestimmbar sind.",
                mark.reason,
                short(lock_id)
            ));
        }
        return Verdict::Remove("unbekanntes Projekt".into());
    };
    if !scope(project.as_str()) {
        return Verdict::Keep;
    }
    let label = registered
        .get(project.as_str())
        .map(|record| record.name.clone())
        .or_else(|| mark.info.as_ref().map(|info| info.project_name.clone()))
        .unwrap_or_else(|| project.clone());
    if broken.contains(&project) {
        return Verdict::Note(format!(
            "{label}: Marke `{}` unter Paar {} bleibt – Projekteintrag unlesbar.",
            mark.reason,
            short(lock_id)
        ));
    }
    let Some(record) = registered.get(project.as_str()) else {
        return Verdict::Remove(format!("{label} (Projekt fehlt auf diesem Gerät)"));
    };
    if !record.is_hub() {
        return Verdict::Remove(format!("{label} (Mitgliedsgerät, kein Paar)"));
    }
    let Some(found) = pairs.get(&project) else {
        return Verdict::Keep;
    };
    if mark.reason == HUB_REASON {
        return if found.all.contains(lock_id) {
            Verdict::Keep
        } else {
            Verdict::Remove(format!("{label} (kein Paar des Projekts)"))
        };
    }
    if mark.reason.starts_with(MEMBER_REASON_PREFIX) {
        let paired = found
            .member
            .get(&mark.reason)
            .is_some_and(|ids| ids.contains(lock_id));
        return match (paired, found.frozen.contains(&mark.reason)) {
            (true, true) => Verdict::Keep,
            (false, _) => Verdict::Remove(format!("{label} (kein Paar dieses Mitglieds)")),
            (true, false) => Verdict::Remove(format!("{label} (Mitglied nicht eingefroren)")),
        };
    }
    Verdict::Note(format!(
        "{label}: Marke mit unbekanntem Grund `{}` unter Paar {} bleibt – Herkunft prüfen.",
        mark.reason,
        short(lock_id)
    ))
}

/// The first 12 digits of a lock ID.
fn short(lock_id: &str) -> String {
    let head: String = lock_id.chars().take(12).collect();
    format!("{head}…")
}

#[cfg(test)]
#[path = "cleanup_tests.rs"]
mod tests;
