//! `status.overlapping` (plan C4 „Grenzen“): a setup without `project`
//! whose local side lies in a work folder or contains one. Only paths are
//! compared; nothing is read or written.
use super::side_touches;

#[test]
fn project_sync_task_status_overlapping_compares_normalized_work_folders() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("p");
    // R1-B-02: the work folder `.` is the whole project folder, so a setup
    // on a subfolder lies in it.
    let whole = vec![".".to_string()];
    assert!(side_touches(&root, &root.join("docs"), &whole, false));
    assert!(side_touches(
        &root,
        &root.join("docs").join("a"),
        &whole,
        false
    ));
    assert!(side_touches(&root, &root, &whole, false));
    // A setup on a folder above the project folder contains every work
    // folder; one beside it touches none.
    assert!(side_touches(&root, dir.path(), &whole, false));
    assert!(!side_touches(&root, &dir.path().join("q"), &whole, false));
    // A named work folder: inside it, or the project folder around it.
    let src = vec!["src".to_string()];
    assert!(side_touches(
        &root,
        &root.join("src").join("bin"),
        &src,
        false
    ));
    assert!(side_touches(&root, &root, &src, false));
    assert!(!side_touches(&root, &root.join("docs"), &src, false));
    let nested = vec!["./native/src/".to_string()];
    assert!(side_touches(&root, &root.join("native"), &nested, false));
    assert!(!side_touches(
        &root,
        &root.join("native").join("target"),
        &nested,
        false
    ));
    // Letter case counts only where the platform folds it.
    let upper = vec!["Src".to_string()];
    assert!(side_touches(&root, &root.join("src"), &upper, true));
    assert!(!side_touches(&root, &root.join("src"), &upper, false));
}

#[test]
#[ignore = "isolated sync data directory for project membership; Suite partner-setups-task"]
fn partner_task_project_status_filters_hub_and_project() {
    use super::{hub_setups, ProjectRecord, Role};
    use crate::partner::{self, AnnounceFacts, DeviceRef, PartnerStore, Update};
    use crate::syncjobs::{JobState, SyncJob};
    let root = std::path::PathBuf::from(std::env::var_os("SE_PARTNER_PROFILE").unwrap());
    let store = PartnerStore::open_default();
    assert!(root.is_absolute() && store.root().starts_with(&root));
    let mut member = ProjectRecord {
        id: "0123456789ab".into(),
        name: "Projekt".into(),
        root: root.display().to_string(),
        role: Role::Member,
        hub_device_id: "hub".into(),
        members: vec![],
        shared: None,
        protection: Default::default(),
    };
    for (device, project, name) in [
        ("other", "0123456789ab", "Falsches Gerät"),
        ("hub", "abcdef012345", "Falsches Projekt"),
        ("hub", "0123456789ab", "Team"),
    ] {
        let mut job = SyncJob::new(
            name.into(),
            "/work".into(),
            "share://direct/contact/Freigabe".into(),
        );
        job.id = format!("prj-{project}-11111111");
        job.project = Some(project.into());
        let side = partner::counterpart_sides(&job).remove(0);
        let announced = partner::announcement(
            &job,
            &side,
            &AnnounceFacts {
                coordinator_label: "Hub",
                other_display: "Work".into(),
                other_device_id: None,
                other_digest: None,
                state: &JobState::default(),
                running: false,
                rights: Default::default(),
            },
        );
        store
            .apply(Update {
                coordinator: &DeviceRef {
                    device_id: device.into(),
                    label: "Hub".into(),
                },
                job_id: &job.id,
                epoch: "0123456789abcdef0123456789abcdef",
                seq: 1,
                announced: Some(announced),
                own_physical: None,
                own_digest: None,
                now_ms: 10,
            })
            .unwrap();
    }
    let lines = hub_setups(&member);
    assert_eq!(lines.len(), 1);
    assert!(lines[0].starts_with("Team · /Freigabe"));
    assert!(lines[0].ends_with("@hub/prj-0123456789ab-11111111"));
    member.role = Role::Hub;
    assert!(hub_setups(&member).is_empty());
}
