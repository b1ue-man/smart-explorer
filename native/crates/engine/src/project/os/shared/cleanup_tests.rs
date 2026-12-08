//! Task test of `cleanup` and of what `status` names from it (plan C3
//! „Aufräumen“, B3-16, M4). Setups and marks live in the real app data
//! folder beside those of other tests, so the test cleans only its own
//! projects (`cleanup_in` with a scope).
use super::*;
use crate::bisync::freeze_marks::FreezeInfo;
use crate::project::os::members::tests::{connected, Sweep};
use crate::project::os::store::new_project_id;
use crate::syncjobs::SyncJob;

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
