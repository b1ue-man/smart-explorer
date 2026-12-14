//! The managed sync setups of a project on the hub (plan C3): one ordinary
//! setup per active work folder and member, ID
//! `prj-<12 chars of the project ID>-<8 hex of sha256(folder\0device)>`,
//! side A the hub's own folder, side B the member's Share location plus the
//! folder, both directions, file-level conflicts, versions 30 days, trigger
//! real time with a poll every 60 s. The project rewrites them on every
//! change through `syncjobs::save_managed`/`remove_managed`.
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use sha2::{Digest, Sha256};

use super::env::Env;
use crate::daemon::StorageRunGuard;
use crate::project::core::rules::ProjectRules;
use crate::project::core::types::{ProjectRecord, Role};
use crate::syncjobs::{SyncJob, Trigger};

/// Prefix of every managed setup ID.
pub const MANAGED_PREFIX: &str = "prj-";
/// Poll of the member side (a Share location; events not proven, N-02).
const POLL_SECS: u64 = 60;

/// The ID of the setup for `folder` with `device_id` in `project_id`.
pub fn managed_id(project_id: &str, folder: &str, device_id: &str) -> String {
    let digest = Sha256::digest(format!("{folder}\0{device_id}").as_bytes());
    let short: String = digest[..4]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!(
        "{MANAGED_PREFIX}{}-{short}",
        &project_id[..12.min(project_id.len())]
    )
}

/// The ID of a member's freeze reason: `member-<16 hex of sha256(device)>`.
pub fn member_reason(device_id: &str) -> String {
    let digest = Sha256::digest(device_id.as_bytes());
    let short: String = digest[..8]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("member-{short}")
}

/// Freeze reason of the hub's own order.
pub const HUB_REASON: &str = "hub";

/// `base` with the work folder `folder` appended (`.` = `base`).
pub fn folder_location(base: &str, folder: &str) -> String {
    if folder == "." || folder.is_empty() {
        return base.to_owned();
    }
    let separator = if base.contains('\\') && !base.contains("://") {
        '\\'
    } else {
        '/'
    };
    let folder = if separator == '\\' {
        folder.replace('/', "\\")
    } else {
        folder.to_owned()
    };
    format!("{}{separator}{folder}", base.trim_end_matches(['/', '\\']))
}

/// One managed setup as the project wants it.
#[derive(Clone, Debug)]
pub struct WantedSetup {
    pub job: SyncJob,
    pub device_id: String,
    pub folder: String,
}

/// The setups a hub project wants: one per work folder and member.
pub fn wanted(record: &ProjectRecord, host_settings: &[&str]) -> Result<Vec<WantedSetup>, String> {
    if record.role != Role::Hub {
        return Ok(Vec::new());
    }
    let Some(shared) = &record.shared else {
        return Err("Projekt ohne gemeinsame Festlegung".into());
    };
    // Each setup decides paths relative to its work folder (R1-B-01), a
    // folder named `src` compared without letter case (R13-N-02).
    let rules = shared
        .work_folders
        .iter()
        .map(|folder| ProjectRules::compile_in(&shared.rules, host_settings, folder))
        .collect::<Result<Vec<_>, _>>()?;
    let mut setups = Vec::new();
    for member in &record.members {
        for (folder, rules) in shared.work_folders.iter().zip(&rules) {
            let mut job = SyncJob::new(
                format!("{} · {} · {}", shared.name, member.label, folder),
                folder_location(&record.root, folder),
                folder_location(&member.location, folder),
            );
            job.id = managed_id(&record.id, folder, &member.device_id);
            job.trigger = Trigger::RealTime;
            job.rt_poll_secs = POLL_SECS;
            job.include_hidden = true;
            job.ignore = rules.setup.ignore.clone();
            job.keep = rules.setup.keep.clone();
            job.fixed = rules.setup.fixed.clone();
            job.project = Some(record.id.clone());
            job.validate()?;
            setups.push(WantedSetup {
                job,
                device_id: member.device_id.clone(),
                folder: folder.clone(),
            });
        }
    }
    Ok(setups)
}

/// The stored managed setups of `project_id`.
pub fn stored(project_id: &str) -> Result<Vec<SyncJob>, String> {
    let jobs = crate::syncjobs::load().map_err(|error| format!("Sync-Setups: {error}"))?;
    Ok(jobs
        .into_iter()
        .filter(|job| job.project.as_deref() == Some(project_id))
        .collect())
}

/// Writes the wanted setups and removes stored ones the project no longer
/// wants; keeps the state of unchanged setups (same ID). Returns the
/// wanted setups.
pub fn apply(record: &ProjectRecord) -> Result<Vec<WantedSetup>, String> {
    let wanted = wanted(record, crate::masks::host_setting_tails())?;
    let stored = stored(&record.id)?;
    for setup in &wanted {
        let current = stored.iter().find(|job| job.id == setup.job.id);
        let mut job = setup.job.clone();
        if let Some(current) = current {
            // Keep what the user may set on any setup (enabled state).
            job.enabled = current.enabled;
            job.last_run = current.last_run;
        }
        crate::syncjobs::save_managed(&job)
            .map_err(|error| format!("Setup {}: {error}", job.id))?;
    }
    for job in &stored {
        if !wanted.iter().any(|setup| setup.job.id == job.id) {
            crate::syncjobs::remove_managed(&job.id)
                .map_err(|error| format!("Setup {}: {error}", job.id))?;
        }
    }
    Ok(wanted)
}

/// Removes every managed setup of `project_id` (their state and versions
/// stay like after `se sync remove`).
pub fn remove_all(project_id: &str) -> Result<usize, String> {
    let stored = stored(project_id)?;
    for job in &stored {
        crate::syncjobs::remove_managed(&job.id)
            .map_err(|error| format!("Setup {}: {error}", job.id))?;
    }
    Ok(stored.len())
}

/// The pair lock ID of a setup, both sides resolved like the run
/// (`connect::resolve_endpoint`, C4 „Kennung der Marke“).
pub fn lock_id(job: &SyncJob) -> Result<String, String> {
    let (a, root_a) =
        crate::connect::resolve_endpoint(&job.source).map_err(|e| format!("Quelle: {e}"))?;
    let (b, root_b) =
        crate::connect::resolve_endpoint(&job.target).map_err(|e| format!("Ziel: {e}"))?;
    Ok(crate::bisync::pair_lock_id(&*a, &root_a, &*b, &root_b))
}

/// The managed setup a job ID names: (project ID, member device ID, folder)
/// from the wanted setups of `record`.
pub fn pair_of<'a>(setups: &'a [WantedSetup], job_id: &str) -> Option<&'a WantedSetup> {
    setups.iter().find(|setup| setup.job.id == job_id)
}

/// The refusal of [`hold_storage`] without shared-storage access.
pub const STORAGE_MISSING: &str = "Dateizugriff fehlt: Zugriff auf alle Dateien erlauben.";

/// Registers every managed setup of `project` as a shared-storage run with
/// `cancel` (Android: revoking „Zugriff auf alle Dateien“ cancels the
/// action), for a submit or resolve that runs pairs outside the service's
/// supervisor (Tor 2 R4-B-03); a member has none. Keep the guards for the
/// whole action. [`STORAGE_MISSING`] when the access is missing.
pub fn hold_storage(
    env: &Env,
    project: &str,
    cancel: &Arc<AtomicBool>,
) -> Result<Vec<StorageRunGuard>, String> {
    let guards = storage_guards(&env.find(project)?, cancel)?;
    if guards.iter().any(StorageRunGuard::access_missing) {
        return Err(STORAGE_MISSING.into());
    }
    Ok(guards)
}

/// [`hold_storage`] of `record` without the refusal: a registration
/// without access sets `cancel` itself (the service's request runs wait
/// until the access is back).
pub fn storage_guards(
    record: &ProjectRecord,
    cancel: &Arc<AtomicBool>,
) -> Result<Vec<StorageRunGuard>, String> {
    Ok(wanted(record, crate::masks::host_setting_tails())?
        .iter()
        .map(|setup| {
            crate::daemon::register_storage_run(&setup.job.source, &setup.job.target, cancel)
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::core::rules::SetupRules;
    use crate::project::core::types::{Member, ProjectShared};

    #[test]
    fn project_sync_task_storage_guards_cover_every_managed_setup() {
        let id = "0123456789abcdef0123456789abcdef";
        let mut shared =
            ProjectShared::new(id.into(), "Demo".into(), "dev-hub".into(), "PC".into());
        shared.work_folders = vec!["src".into(), "docs".into()];
        let record = ProjectRecord {
            id: id.into(),
            name: "Demo".into(),
            root: "/home/a/demo".into(),
            role: Role::Hub,
            hub_device_id: "dev-hub".into(),
            members: vec![Member {
                device_id: "dev-x".into(),
                label: "Laptop".into(),
                location: "share://direct/c1/proj".into(),
            }],
            shared: Some(shared),
            protection: Default::default(),
        };
        // R4-B-03: one registration per managed setup; desktop paths need
        // no shared-storage access, so none is missing and nothing cancels.
        let cancel = Arc::new(AtomicBool::new(false));
        let guards = storage_guards(&record, &cancel).unwrap();
        assert_eq!(guards.len(), 2);
        assert!(!guards.iter().any(StorageRunGuard::access_missing));
        assert!(!cancel.load(std::sync::atomic::Ordering::Acquire));
        // A member runs no pairs and registers nothing.
        let mut member = record.clone();
        member.role = Role::Member;
        assert!(storage_guards(&member, &cancel).unwrap().is_empty());
    }

    #[test]
    fn project_managed_setups_follow_work_folders_members_and_rules() {
        let id = "0123456789abcdef0123456789abcdef";
        let mut shared =
            ProjectShared::new(id.into(), "Demo".into(), "dev-hub".into(), "PC".into());
        shared.work_folders = vec!["src".into(), "docs".into()];
        shared.rules = vec!["!node_modules/pkg".into()];
        let record = ProjectRecord {
            id: id.into(),
            name: "Demo".into(),
            root: "/home/a/demo".into(),
            role: Role::Hub,
            hub_device_id: "dev-hub".into(),
            members: vec![Member {
                device_id: "dev-x".into(),
                label: "Laptop".into(),
                location: "share://direct/c1/proj".into(),
            }],
            shared: Some(shared),
            protection: Default::default(),
        };
        let setups = wanted(&record, &[".claude/settings.json"]).unwrap();
        assert_eq!(setups.len(), 2);
        let job = &setups[0].job;
        assert_eq!(job.id, managed_id(id, "src", "dev-x"));
        assert!(job.id.starts_with("prj-0123456789ab-") && job.id.len() == 4 + 12 + 1 + 8);
        assert_eq!(job.source, "/home/a/demo/src");
        assert_eq!(job.target, "share://direct/c1/proj/src");
        assert_eq!(job.trigger, Trigger::RealTime);
        assert_eq!(job.rt_poll_secs, 60);
        assert_eq!(job.project.as_deref(), Some(id));
        assert!(job.keep.contains(&"!node_modules/pkg".to_string()));
        assert!(job.fixed.contains(&"**/.claude/settings.json".to_string()));
        // C3: both directions, the strict conflict mode, versions 30 days
        // (the defaults of `SyncJob::new`, which `wanted` keeps).
        assert_eq!(job.direction, crate::bisync::Direction::Both);
        assert_eq!(job.conflict, crate::bisync::ConflictMode::FileLevel);
        assert_eq!(job.versioning_scheme, crate::bisync::VersioningScheme::Days);
        assert_eq!(job.retain_days, 30);
        assert_ne!(setups[1].job.id, job.id);
        // Each setup carries the rules of its work folder (R1-B-01, Tor 2
        // R12-N-06): below `src` the build names are synced, below `docs`
        // they stay out.
        let decides = |job: &SyncJob, path: &str| {
            let lists = SetupRules {
                ignore: job.ignore.clone(),
                keep: job.keep.clone(),
                fixed: job.fixed.clone(),
            };
            ProjectRules::from_setup(lists)
                .unwrap()
                .excludes(path, true)
        };
        assert_eq!(setups[1].folder, "docs");
        assert!(!decides(job, "bin"));
        assert!(!decides(job, "tools/target"));
        assert!(decides(&setups[1].job, "bin"));
        assert!(decides(job, "web/node_modules"));
        // A member device has no setups.
        let mut member = record.clone();
        member.role = Role::Member;
        assert!(wanted(&member, &[]).unwrap().is_empty());
        assert_eq!(
            folder_location("C:\\Users\\a\\demo", "src/app"),
            "C:\\Users\\a\\demo\\src\\app"
        );
        assert_eq!(folder_location("/x/", "."), "/x/");
        assert_eq!(member_reason("dev-x").len(), "member-".len() + 16);
    }
}
