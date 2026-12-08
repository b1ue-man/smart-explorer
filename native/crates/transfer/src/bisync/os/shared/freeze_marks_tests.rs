use super::*;

fn unique_id() -> String {
    let mut bytes = [0u8; 8];
    getrandom::getrandom(&mut bytes).expect("random lock id");
    format!("{:016x}", u64::from_be_bytes(bytes))
}

fn info(goal: &str) -> FreezeInfo {
    FreezeInfo {
        project_id: "p-1".into(),
        project_name: "Alpha".into(),
        device_name: "Laptop".into(),
        goal: goal.into(),
        since_ms: 1_750_000_000_000,
    }
}

#[test]
fn project_sync_task_freeze_marks_set_clear_and_list() {
    let id = unique_id();
    let member = "member-0123456789abcdef";
    assert!(reasons(&id).unwrap().is_empty());
    set(&id, "hub", &info("erstes Ziel")).unwrap();
    // A second set of the same reason is already set: Ok, content unchanged.
    set(&id, "hub", &info("zweites Ziel")).unwrap();
    set(&id, member, &info("Mitglied")).unwrap();
    let marks = reasons(&id.to_ascii_uppercase()).unwrap();
    assert_eq!(
        marks
            .iter()
            .map(|mark| mark.reason.as_str())
            .collect::<Vec<_>>(),
        vec!["hub", member]
    );
    assert_eq!(marks[0].info.as_ref().unwrap().goal, "erstes Ziel");
    assert!(marks[0].modified.is_some());
    assert!(marks[0]
        .refusal()
        .to_string()
        .starts_with("Eingefroren: Projekt Alpha"));
    let listed: Vec<_> = all()
        .unwrap()
        .into_iter()
        .filter(|(mark_id, _)| *mark_id == id)
        .map(|(_, mark)| mark.reason)
        .collect();
    assert_eq!(listed, vec!["hub".to_string(), member.to_string()]);
    clear(&id, "hub").unwrap();
    // Clearing an absent mark is Ok.
    clear(&id, "hub").unwrap();
    assert_eq!(reasons(&id).unwrap().len(), 1);
    clear(&id, member).unwrap();
    assert!(reasons(&id).unwrap().is_empty());
}

#[test]
fn project_sync_task_freeze_marks_unreadable_content_still_freezes() {
    let id = unique_id();
    let path = mark_path(&id, "hub").unwrap();
    let mut file = crate::support_dirs::create_private_file(&path).unwrap();
    file.write_all(b"{ not json").unwrap();
    drop(file);
    let marks = reasons(&id).unwrap();
    assert_eq!(marks.len(), 1);
    assert!(marks[0].info.is_none());
    assert!(marks[0].refusal().to_string().starts_with("Eingefroren"));
    clear(&id, "hub").unwrap();
    assert!(reasons(&id).unwrap().is_empty());
}

#[test]
fn project_sync_task_freeze_marks_reject_path_syntax() {
    let id = unique_id();
    for reason in ["", "../x", "a/b", "a\\b", "..", "hub.x", "Hub", "c:x"] {
        assert_eq!(
            set(&id, reason, &info("x")).unwrap_err().kind(),
            io::ErrorKind::InvalidInput,
            "{reason:?}"
        );
        assert_eq!(
            clear(&id, reason).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
    }
    let long = "0".repeat(65);
    for lock_id in ["", "../00", "00/11", "zz", long.as_str()] {
        assert_eq!(
            set(lock_id, "hub", &info("x")).unwrap_err().kind(),
            io::ErrorKind::InvalidInput,
            "{lock_id:?}"
        );
        assert_eq!(
            reasons(lock_id).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
    }
}
