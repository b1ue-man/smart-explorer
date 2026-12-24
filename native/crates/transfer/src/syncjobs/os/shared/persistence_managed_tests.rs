//! Project Sync fields in the job store (plan
//! docs/plaene/2026-12-08-project-sync C3, M4, M5): `project=`, `keep=` and
//! `fixed=` round-trip, older files read as before, and a setup managed by a
//! project of this device is changed only by the project.
use super::*;

const PROJECT: &str = "0123456789abcdef0123456789abcdef";

fn managed() -> SyncJob {
    let mut job = SyncJob::new("Projekt".into(), "/work/app".into(), "/peer/app".into());
    job.id = format!("prj-{}-0123abcd", &PROJECT[..12]);
    job.project = Some(PROJECT.into());
    job.ignore = vec!["**/node_modules".into(), "**/.claude/settings.json".into()];
    job.keep = vec!["!node_modules/pkg".into(), "!**/src/**/build".into()];
    job.fixed = vec!["**/.claude/settings.json".into()];
    job
}

#[test]
fn project_sync_task_codec_roundtrips_project_keep_and_fixed() {
    let job = managed();
    let saved = serialize_kv(&job);
    assert!(saved.contains(&format!("project={PROJECT}\n")));
    assert!(saved.contains("keep=!node_modules/pkg\nkeep=!**/src/**/build\n"));
    assert!(saved.contains("fixed=**/.claude/settings.json\n"));
    let back = parse_kv_checked(&saved).unwrap();
    assert_eq!(back.project, job.project);
    assert_eq!(back.ignore, job.ignore);
    assert_eq!(back.keep, job.keep);
    assert_eq!(back.fixed, job.fixed);
    // The `fixed` patterns also stand in `ignore` for an older reader.
    assert!(job
        .fixed
        .iter()
        .all(|pattern| back.ignore.contains(pattern)));

    // A job without the fields writes none of the keys and reads as before.
    let plain = SyncJob::new("Docs".into(), "/a".into(), "/b".into());
    let text = serialize_kv(&plain);
    for key in ["project=", "keep=", "fixed="] {
        assert!(!text.contains(key), "{key}");
    }
    let old = parse_kv_checked("id=abc\nname=X\nsource=s\ntarget=t\nignore=*.tmp\n").unwrap();
    assert_eq!((old.project, old.keep.len(), old.fixed.len()), (None, 0, 0));
    // A malformed value invalidates the whole job.
    let prefix = "id=abc\nname=X\nsource=s\ntarget=t\n";
    for setting in ["project=XYZ", "keep=!", "fixed=["] {
        assert!(
            parse_kv_checked(&format!("{prefix}{setting}\n")).is_err(),
            "{setting}"
        );
    }
}

#[test]
fn project_sync_task_managed_setups_change_only_through_the_project() {
    let jobs = tempfile::tempdir().unwrap();
    let projects = tempfile::tempdir().unwrap();
    let job = managed();
    write_job(jobs.path(), &job).unwrap();
    std::fs::write(projects.path().join(format!("{PROJECT}.conf")), b"{}").unwrap();

    // Edit, switch on/off, and removal of the stored managed setup.
    let mut edited = job.clone();
    edited.name = "Umbenannt".into();
    let mut off = job.clone();
    off.enabled = false;
    let mut released = job.clone();
    released.project = None;
    for change in [Some(&edited), Some(&off), Some(&released), None] {
        let error = refuse_managed(jobs.path(), projects.path(), change, &job.id).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(
            error.to_string(),
            format!("vom Projekt {PROJECT} verwaltet – über `project` ändern")
        );
    }
    // A new setup that names the project is refused as well.
    let mut fresh = managed();
    fresh.id = "prj-new".into();
    assert!(refuse_managed(jobs.path(), projects.path(), Some(&fresh), &fresh.id).is_err());

    // An ordinary setup is unchanged.
    let plain = SyncJob::new("Docs".into(), "/a".into(), "/b".into());
    let allowed = refuse_managed(jobs.path(), projects.path(), Some(&plain), &plain.id);
    assert_eq!(allowed.unwrap(), None);

    // Without the project file the setup is orphaned: saved and removed,
    // with the project ID as the note.
    std::fs::remove_file(projects.path().join(format!("{PROJECT}.conf"))).unwrap();
    for change in [Some(&edited), None] {
        let orphan = refuse_managed(jobs.path(), projects.path(), change, &job.id).unwrap();
        assert_eq!(orphan.as_deref(), Some(PROJECT));
    }
}

#[test]
fn syncjobs_remove_acquires_setup_guard_without_self_deadlock() {
    let id = format!("rm-guard-{}", std::process::id());
    let mut job = SyncJob::new("GuardRemove".into(), "/tmp/a".into(), "/tmp/b".into());
    job.id = id.clone();
    upsert(&job).unwrap();
    assert!(job_file(&jobs_dir(), &id).exists());
    remove(&id).unwrap();
    assert!(!job_file(&jobs_dir(), &id).exists());
    // Idempotent removal of an already absent setup succeeds cleanly.
    remove(&id).unwrap();
}
