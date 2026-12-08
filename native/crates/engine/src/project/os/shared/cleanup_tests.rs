//! Task test of `cleanup` and of what `status` names from it (plan C3
//! „Aufräumen“, B3-16, M4). Setups and marks live in the real app data
//! folder beside those of other tests, so the test cleans only its own
//! projects (`cleanup_in` with a scope).
use super::*;
use crate::bisync::freeze_marks::FreezeInfo;
use crate::project::os::members::tests::{connected, Sweep};
use crate::project::os::store::new_project_id;
use crate::project::os::test_pair;
use crate::syncjobs::{JobResult, SyncJob};

fn info(project_id: &str, name: &str) -> FreezeInfo {
    FreezeInfo {
        project_id: project_id.into(),
        project_name: name.into(),
        device_name: "PC".into(),
        goal: "Ziel".into(),
        since_ms: 1,
    }
}

/// A lock ID no pair has: 64 random hex digits.
fn random_lock_id() -> String {
    format!("{}{}", new_project_id().unwrap(), new_project_id().unwrap())
}

#[test]
fn project_sync_task_cleanup_removes_orphaned_setup_and_mark() {
    let mut sweep = Sweep::default();
    let (hub, _member, record) = connected(&mut sweep);
    let orphan = new_project_id().unwrap();
    sweep.0.push(orphan.clone());

    // A setup and a mark of a project this device does not have.
    let dir = tempfile::tempdir().unwrap();
    let (a, b) = (dir.path().join("a"), dir.path().join("b"));
    std::fs::create_dir_all(&a).unwrap();
    std::fs::create_dir_all(&b).unwrap();
    let mut job = SyncJob::new(
        "Waise".to_string(),
        a.to_string_lossy().into_owned(),
        b.to_string_lossy().into_owned(),
    );
    job.id = jobs::managed_id(&orphan, ".", "dev-x");
    job.project = Some(orphan.clone());
    crate::syncjobs::save_managed(&job).unwrap();
    let orphan_lock = random_lock_id();
    freeze_marks::set(&orphan_lock, HUB_REASON, &info(&orphan, "Waise")).unwrap();
    // A member mark of the registered project under a lock ID that is no
    // pair of it.
    let stray_lock = random_lock_id();
    freeze_marks::set(
        &stray_lock,
        &jobs::member_reason("dev-x"),
        &info(&record.id, "Demo"),
    )
    .unwrap();

    let scope = |id: &str| id == orphan || id == record.id;
    // `status` names both with the next step and removes nothing (C3
    // „Aufräumen“: „`status` nennt beides“).
    let named = orphans_in(&hub.env, &scope).unwrap();
    assert!(
        named
            .iter()
            .any(|text| text.starts_with("Verwaistes Setup") && text.contains(&job.id)),
        "{named:?}"
    );
    assert!(
        named
            .iter()
            .any(|text| text.starts_with("Marke ohne Grund") && text.contains("Waise")),
        "{named:?}"
    );
    assert!(named.iter().all(|text| text.contains("`project cleanup`")));
    assert_eq!(jobs::stored(&orphan).unwrap().len(), 1);
    assert_eq!(freeze_marks::reasons(&orphan_lock).unwrap().len(), 1);
    assert_eq!(freeze_marks::reasons(&stray_lock).unwrap().len(), 1);

    let report = cleanup_in(&hub.env, &scope).unwrap();

    assert!(
        report
            .removed_setups
            .iter()
            .any(|text| text.contains(&job.id)),
        "{report:?}"
    );
    assert!(jobs::stored(&orphan).unwrap().is_empty());
    assert!(freeze_marks::reasons(&orphan_lock).unwrap().is_empty());
    assert!(freeze_marks::reasons(&stray_lock).unwrap().is_empty());
    assert_eq!(report.removed_marks.len(), 2, "{report:?}");
    assert!(
        report
            .removed_marks
            .iter()
            .any(|text| text.contains("Waise")),
        "{report:?}"
    );
    // The registered project keeps its setup; nothing is left to name.
    assert_eq!(jobs::stored(&record.id).unwrap().len(), 1);
    let named = orphans_in(&hub.env, &scope).unwrap();
    assert!(named.is_empty(), "{named:?}");
}

/// Tor 2 R22-N-02: a job state whose setup is gone (a run that ended after
/// the tick removed its member) is named by `status` and removed by
/// `cleanup`, so a member added again starts without it; the state of a
/// stored setup stays, and so does one of a project outside the scope.
#[test]
fn project_sync_task_cleanup_removes_job_states_without_setup() {
    let dir = tempfile::tempdir().unwrap();
    let pair = test_pair::pair(dir.path());
    let id = pair.hub_record.id.clone();
    let failed = |job: &str| {
        crate::syncjobs::update_job_state(job, |state| {
            state.last_result = Some(JobResult {
                when: 1,
                errors: 1,
                note: "Fehler".into(),
                ..JobResult::default()
            });
        })
        .unwrap();
    };
    let kept = jobs::stored(&id).unwrap()[0].id.clone();
    let left = jobs::managed_id(&id, "src", "dev-left");
    let other = jobs::managed_id(&new_project_id().unwrap(), "src", "dev-x");
    for job in [&kept, &left, &other] {
        failed(job.as_str());
    }
    let scope = |project: &str| project == id;

    let named = orphans_in(&pair.hub, &scope).unwrap();
    assert!(
        named
            .iter()
            .any(|text| text.starts_with("Job-Zustand ohne Setup")
                && text.contains(&left)
                && text.contains("Projekt Demo")),
        "{named:?}"
    );
    assert!(
        !named
            .iter()
            .any(|text| text.contains(&kept) || text.contains(&other)),
        "{named:?}"
    );
    assert!(crate::syncjobs::load_results().contains_key(&left));

    let report = cleanup_in(&pair.hub, &scope).unwrap();
    assert!(
        report.notes.iter().any(|note| note.contains(&left)),
        "{report:?}"
    );
    let states = crate::syncjobs::load_results();
    assert!(!states.contains_key(&left));
    assert!(
        states.contains_key(&kept),
        "the stored setup keeps its state"
    );
    assert!(states.contains_key(&other), "outside the scope");
    let fresh = crate::syncjobs::load_job_state(&left).unwrap();
    assert!(fresh.last_result.is_none());
    let named = orphans_in(&pair.hub, &scope).unwrap();
    assert!(named.is_empty(), "{named:?}");
    crate::syncjobs::remove_job_state(&other).unwrap();
    test_pair::cleanup(&pair);
}

/// Tor 2 R12-N-03 (A-44): `status` names an unreadable project entry first,
/// with its unprotected work folders, and its setups as setups of that
/// entry; `cleanup` keeps the note and removes them as before.
#[test]
fn project_sync_task_status_names_an_unreadable_project_entry_unprotected() {
    let dir = tempfile::tempdir().unwrap();
    let pair = test_pair::pair(dir.path());
    let broken = new_project_id().unwrap();
    let entry_file = pair.hub.store.dir().join(format!("{broken}.conf"));
    std::fs::write(entry_file, b"{").unwrap();
    let (a, b) = (dir.path().join("a"), dir.path().join("b"));
    std::fs::create_dir_all(&a).unwrap();
    std::fs::create_dir_all(&b).unwrap();
    let mut job = SyncJob::new(
        "Kaputt".to_string(),
        a.to_string_lossy().into_owned(),
        b.to_string_lossy().into_owned(),
    );
    job.id = jobs::managed_id(&broken, ".", "dev-x");
    job.project = Some(broken.clone());
    crate::syncjobs::save_managed(&job).unwrap();
    let scope = |project: &str| project == pair.hub_record.id || project == broken;
    let entry = format!("Projekteintrag {broken}.conf unlesbar");

    let named = orphans_in(&pair.hub, &scope).unwrap();
    assert!(
        named[0].starts_with(&entry)
            && named[0].contains("Arbeitsordner sind ungeschützt")
            && named[0].contains("den Eintrag vor `project cleanup` reparieren"),
        "{named:?}"
    );
    let setup_of_entry =
        |text: &String| text.contains(&job.id) && text.contains("Projekteintrag unlesbar");
    assert!(
        named
            .iter()
            .any(|text| text.starts_with("Verwaistes Setup") && setup_of_entry(text)),
        "{named:?}"
    );
    // The status of the readable project names it (the scope of `status`).
    let named = orphans(&pair.hub, &pair.hub_record.id).unwrap();
    assert!(
        named.iter().any(|text| text.starts_with(&entry)),
        "{named:?}"
    );

    // Tor 2 R13-N-03: a run of one of its setups and a project name not
    // found name the entry; neither advises `project cleanup` first.
    let ran = crate::daemon::job_project::run_project_job_in(
        &pair.hub,
        &job,
        crate::daemon::ProjectRunContext {
            runner: crate::syncjobs::Runner::Cli,
            cause: crate::syncjobs::RunCause::Manual,
            started: 0,
            heartbeat: crate::daemon::Heartbeat::Own,
            confirmed: None,
            lock_wait: std::time::Duration::ZERO,
        },
        &std::sync::atomic::AtomicBool::new(false),
        std::sync::Arc::new(std::sync::atomic::AtomicI64::new(0)),
        None,
    );
    assert_eq!(ran.kind, crate::daemon::RunKind::Skipped, "{ran:?}");
    assert!(ran.text.starts_with(&entry), "{ran:?}");
    let unknown = pair.hub.store.find("Unbekannt").unwrap_err();
    assert!(
        unknown.starts_with("Kein Projekt `Unbekannt`") && unknown.contains(&entry),
        "{unknown}"
    );

    let report = cleanup_in(&pair.hub, &scope).unwrap();
    assert!(
        report.notes.iter().any(|note| note.starts_with(&entry)),
        "{report:?}"
    );
    assert!(
        report.removed_setups.iter().any(setup_of_entry),
        "{report:?}"
    );
    assert!(jobs::stored(&broken).unwrap().is_empty());
    test_pair::cleanup(&pair);
}
