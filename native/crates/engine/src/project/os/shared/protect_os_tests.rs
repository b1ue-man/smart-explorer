//! Engine-OS tests for binding conflicts, view authorization, control-plane
//! protection, view work-dir exemption, and Linux/Windows OS trust chains
//! (plan M6, T1-01, T1-02, T1-06, T1-08, R2-A, R2-B, R2-F, R2-J).
use std::path::Path;
use std::sync::atomic::AtomicBool;

use crate::project::agent::View;
use crate::project::core::protect::{AccessReach, ProtectedProjectEntry, PROTECTED_MAX_BYTES};
use crate::project::core::types::{ProjectProtection, ProjectRecord, Role};
use crate::project::os::path_id;
use crate::project::os::platform::current_os_account;
use crate::project::os::protect::{
    check_control_plane, check_control_plane_for, check_view_authorization, load_snapshot_with,
    SystemProtection,
};
use crate::project::os::protect_registry::{set_local_protection, WeakeningAuth};
use crate::project::os::store::ProjectStore;

fn record_at(id: &str, name: &str, root: &Path, protection: ProjectProtection) -> ProjectRecord {
    ProjectRecord {
        id: id.into(),
        name: name.into(),
        role: Role::Hub,
        root: path_id::plain_path(root).to_string_lossy().into_owned(),
        hub_device_id: "dev-1".into(),
        members: Vec::new(),
        shared: None,
        protection,
    }
}

#[test]
fn project_protect_task_binding_conflict_and_view_authorization() {
    let dir = tempfile::tempdir().unwrap();
    let store = ProjectStore::at(dir.path().join("projects"));
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("a.txt"), "v1\n").unwrap();

    let rec = record_at("proj-good", "Demo", &root, ProjectProtection::GhostOnly);
    store.save(&rec).unwrap();
    let canon = path_id::plain_path(&path_id::resolve_best_effort(&root))
        .to_string_lossy()
        .into_owned();
    let my_account = current_os_account().unwrap();

    // 1. Valid matching project_id + owner_account -> authorized!
    let valid_sys = SystemProtection::Active(vec![ProtectedProjectEntry {
        root: rec.root.clone(),
        canonical_root: Some(canon.clone()),
        mode: ProjectProtection::GhostOnly,
        name: Some("Demo".into()),
        project_id: Some("proj-good".into()),
        owner_account: Some(my_account.clone()),
    }]);
    let snap_ok = load_snapshot_with(&store, valid_sys);
    assert!(snap_ok.areas.iter().all(|a| a.binding_conflict.is_none()));
    assert!(
        check_view_authorization(&snap_ok, "proj-good", &root, &root.join("a.txt"), true).is_ok()
    );

    // 2. Same root + foreign project_id -> conflict & refused!
    let wrong_id = SystemProtection::Active(vec![ProtectedProjectEntry {
        root: rec.root.clone(),
        canonical_root: Some(canon.clone()),
        mode: ProjectProtection::GhostOnly,
        name: Some("Demo".into()),
        project_id: Some("proj-foreign".into()),
        owner_account: Some(my_account.clone()),
    }]);
    let snap_wrong_id = load_snapshot_with(&store, wrong_id);
    assert!(snap_wrong_id
        .areas
        .iter()
        .any(|a| a.binding_conflict.is_some()));
    assert!(check_view_authorization(
        &snap_wrong_id,
        "proj-good",
        &root,
        &root.join("a.txt"),
        true
    )
    .is_err());

    // 3. Same root + foreign owner_account -> conflict & refused!
    let foreign_acct = if my_account == "uid:0" {
        "uid:65534".to_string()
    } else {
        "uid:0".to_string()
    };
    let wrong_owner = SystemProtection::Active(vec![ProtectedProjectEntry {
        root: rec.root.clone(),
        canonical_root: Some(canon.clone()),
        mode: ProjectProtection::GhostOnly,
        name: Some("Demo".into()),
        project_id: Some("proj-good".into()),
        owner_account: Some(foreign_acct),
    }]);
    let snap_wrong_owner = load_snapshot_with(&store, wrong_owner);
    assert!(check_view_authorization(
        &snap_wrong_owner,
        "proj-good",
        &root,
        &root.join("a.txt"),
        true
    )
    .is_err());

    // 4. Unbound pure-blocking system entry (project_id: None, owner_account: None) -> NEVER grants merge!
    let unbound = SystemProtection::Active(vec![ProtectedProjectEntry {
        root: rec.root.clone(),
        canonical_root: Some(canon),
        mode: ProjectProtection::GhostOnly,
        name: Some("Locked".into()),
        project_id: None,
        owner_account: None,
    }]);
    let snap_unbound = load_snapshot_with(&store, unbound);
    assert!(
        check_view_authorization(&snap_unbound, "proj-good", &root, &root.join("a.txt"), true)
            .is_err()
    );

    // 5. Classic `Off` merge preserved AND mode transitions Off <-> GhostOnly <-> Strict
    //    preserve open/detached snapshot view + resume + view_merge!
    let cancel = AtomicBool::new(false);
    let mut off_rec = record_at("proj-off", "OffProj", &root, ProjectProtection::Off);
    store.save(&off_rec).unwrap();
    let snap_off = load_snapshot_with(&store, SystemProtection::Absent);
    assert!(
        check_view_authorization(&snap_off, "proj-off", &root, &root.join("a.txt"), true).is_ok()
    );

    let view = View::create(off_rec.clone(), &cancel).unwrap();
    let vid = view.id().to_string();
    std::fs::write(view.path().join("a.txt"), "v2-from-view\n").unwrap();
    drop(view); // detach

    // Strengthen Off -> GhostOnly -> Strict while view is detached!
    (_, off_rec) = set_local_protection(
        &store,
        "proj-off",
        ProjectProtection::GhostOnly,
        &WeakeningAuth::default(),
    )
    .unwrap();
    (_, off_rec) = set_local_protection(
        &store,
        "proj-off",
        ProjectProtection::Strict,
        &WeakeningAuth::default(),
    )
    .unwrap();
    let resumed = View::resume(&off_rec, &vid).unwrap();
    let report = resumed
        .reconcile(Default::default(), None, true, |_| Ok(()), &cancel)
        .unwrap();
    assert!(report.merged);
    assert_eq!(
        std::fs::read_to_string(root.join("a.txt")).unwrap(),
        "v2-from-view\n"
    );
}

#[test]
fn project_protect_task_control_planes_and_view_work_dir_exemption() {
    let app_data = crate::support_dirs::app_data_dir();
    let projects_dir = app_data.join("projects");
    let views_dir = app_data.join("agent-views");
    let my_work = views_dir.join("proj-1").join("v-mine").join("work");
    let sibling_work = views_dir.join("proj-1").join("v-other").join("work");

    // Control planes blocked directly (masks = Off).
    assert!(check_control_plane(&projects_dir.join("p1.json"), AccessReach::Entry).is_err());
    assert!(check_control_plane(&my_work.join("src/a.rs"), AccessReach::Entry).is_err());
    assert!(check_control_plane(
        Path::new("/tmp/repo/.agents/hooks.json"),
        AccessReach::Entry
    )
    .is_err());
    assert!(check_control_plane(
        Path::new("/tmp/repo/.claude/settings.json"),
        AccessReach::Entry
    )
    .is_err());

    // Own bound view work dir exempts ONLY `<AD>/agent-views` inside that view!
    assert!(check_control_plane_for(
        &my_work.join("src/a.rs"),
        AccessReach::Entry,
        Some(&my_work)
    )
    .is_ok());
    // Sibling view, `<AD>/projects`, and workspace `.agents/hooks.json` inside the view STAY LOCKED!
    assert!(check_control_plane_for(
        &sibling_work.join("src/a.rs"),
        AccessReach::Entry,
        Some(&my_work)
    )
    .is_err());
    assert!(check_control_plane_for(
        &projects_dir.join("p1.json"),
        AccessReach::Entry,
        Some(&my_work)
    )
    .is_err());
    assert!(check_control_plane_for(
        &my_work.join(".agents/hooks.json"),
        AccessReach::Entry,
        Some(&my_work)
    )
    .is_err());

    // Normal user files (skills, AGY brain/, free temp files) remain allowed!
    assert!(check_control_plane(Path::new("/tmp/free-work/notes.md"), AccessReach::Entry).is_ok());
    if let Some(home) = crate::support_dirs::home_dir() {
        assert!(
            check_control_plane(&home.join(".gemini/config/hooks.json"), AccessReach::Entry)
                .is_err()
        );
        assert!(check_control_plane(&home.join(".claude.json"), AccessReach::Entry).is_err());
        assert!(check_control_plane(
            &home.join(".gemini/antigravity/brain/conv/notes.md"),
            AccessReach::Entry
        )
        .is_ok());
        assert!(check_control_plane(
            &home.join(".agents/skills/my-skill/SKILL.md"),
            AccessReach::Entry
        )
        .is_ok());
    }
}

#[cfg(target_os = "linux")]
#[test]
fn project_protect_task_linux_trust_chain_nonroot_and_negative_cases() {
    use crate::project::os::platform::{
        ensure_strict_directory_below, read_strict_trusted_below, write_strict_file_below,
    };
    use std::os::unix::fs::{symlink, PermissionsExt};

    let uid = unsafe { libc::geteuid() };
    let tmp = tempfile::tempdir().unwrap();
    let anchor = tmp.path().join("anchor");
    std::fs::create_dir_all(&anchor).unwrap();
    std::fs::set_permissions(&anchor, std::fs::Permissions::from_mode(0o755)).unwrap();

    let dir = anchor.join("smart-explorer");
    let file = dir.join("protected-projects.json");

    // 1. Missing leaf & dir below clean anchor -> Ok(None) (Absent).
    assert_eq!(
        read_strict_trusted_below(&anchor, &file, uid, PROTECTED_MAX_BYTES).unwrap(),
        None
    );

    // 2. Clean write + read back -> Ok(Some).
    let payload = br#"{"schema":1,"projects":[]}"#;
    write_strict_file_below(&anchor, &file, payload, 0o644, uid).unwrap();
    assert_eq!(
        read_strict_trusted_below(&anchor, &file, uid, PROTECTED_MAX_BYTES)
            .unwrap()
            .as_deref(),
        Some(payload.as_slice())
    );

    // 3. Mode 0o664 (group writable) -> rejected!
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o664)).unwrap();
    assert!(read_strict_trusted_below(&anchor, &file, uid, PROTECTED_MAX_BYTES).is_err());
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();

    // 4. Hardlink (`nlink == 2`) -> rejected!
    let extra_link = anchor.join("hardlink.json");
    std::fs::hard_link(&file, &extra_link).unwrap();
    assert!(read_strict_trusted_below(&anchor, &file, uid, PROTECTED_MAX_BYTES).is_err());
    std::fs::remove_file(&extra_link).unwrap();

    // 5. Foreign UID expectation -> rejected!
    assert!(
        read_strict_trusted_below(&anchor, &file, uid.wrapping_add(1), PROTECTED_MAX_BYTES)
            .is_err()
    );

    // 6. Oversize (> limit) -> rejected!
    assert!(read_strict_trusted_below(&anchor, &file, uid, 4).is_err());

    // 7. Symlink -> rejected!
    std::fs::remove_file(&file).unwrap();
    let real = anchor.join("real.json");
    std::fs::write(&real, payload).unwrap();
    symlink(&real, &file).unwrap();
    assert!(read_strict_trusted_below(&anchor, &file, uid, PROTECTED_MAX_BYTES).is_err());
    std::fs::remove_file(&file).unwrap();

    // 8. FIFO (`mkfifo`) -> O_NONBLOCK never hangs and is rejected!
    let c_fifo = std::ffi::CString::new(file.to_string_lossy().as_bytes()).unwrap();
    let rc = unsafe { libc::mkfifo(c_fifo.as_ptr(), 0o644) };
    assert_eq!(rc, 0, "mkfifo failed");
    assert!(read_strict_trusted_below(&anchor, &file, uid, PROTECTED_MAX_BYTES).is_err());
    std::fs::remove_file(&file).unwrap();

    // 9. Missing leaf inside tampered (0o777) parent dir -> Err (NEVER Absent!), and ensure_strict_directory refuses silent repair!
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o777)).unwrap();
    assert!(read_strict_trusted_below(&anchor, &file, uid, PROTECTED_MAX_BYTES).is_err());
    assert!(ensure_strict_directory_below(&anchor, &dir, uid).is_err());
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires root; Suite project-protect-task"]
fn project_protect_task_linux_root_trust_chain_in_runner_temp() {
    use crate::project::os::platform::{
        lock_strict_file_below, read_strict_trusted_below, write_strict_file_below,
    };
    use std::os::unix::fs::{lchown, symlink, PermissionsExt};

    assert_eq!(unsafe { libc::geteuid() }, 0, "must run as root (uid == 0)");
    let base = std::env::var_os("RUNNER_TEMP")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let tmp = tempfile::tempdir_in(&base).unwrap();
    let anchor = tmp.path().join("root-anchor");
    std::fs::create_dir_all(&anchor).unwrap();
    lchown(&anchor, Some(0), Some(0)).unwrap();
    std::fs::set_permissions(&anchor, std::fs::Permissions::from_mode(0o755)).unwrap();

    let dir = anchor.join("smart-explorer");
    let file = dir.join("protected-projects.json");
    let lock = dir.join(".protected-projects.lock");

    assert_eq!(
        read_strict_trusted_below(&anchor, &file, 0, PROTECTED_MAX_BYTES).unwrap(),
        None
    );
    let _guard = lock_strict_file_below(&anchor, &lock, 0).unwrap();
    let payload = br#"{"schema":1,"projects":[]}"#;
    write_strict_file_below(&anchor, &file, payload, 0o644, 0).unwrap();
    assert_eq!(
        read_strict_trusted_below(&anchor, &file, 0, PROTECTED_MAX_BYTES)
            .unwrap()
            .as_deref(),
        Some(payload.as_slice())
    );

    // Foreign UID (65534) owned file rejected!
    lchown(&file, Some(65534), Some(65534)).unwrap();
    assert!(read_strict_trusted_below(&anchor, &file, 0, PROTECTED_MAX_BYTES).is_err());
    lchown(&file, Some(0), Some(0)).unwrap();

    // Symlink & FIFO rejected under uid == 0!
    std::fs::remove_file(&file).unwrap();
    symlink(&lock, &file).unwrap();
    assert!(read_strict_trusted_below(&anchor, &file, 0, PROTECTED_MAX_BYTES).is_err());
    std::fs::remove_file(&file).unwrap();
    let c_fifo = std::ffi::CString::new(file.to_string_lossy().as_bytes()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(c_fifo.as_ptr(), 0o644) }, 0);
    assert!(read_strict_trusted_below(&anchor, &file, 0, PROTECTED_MAX_BYTES).is_err());
}

#[cfg(windows)]
#[test]
#[ignore = "requires Windows admin; Suite project-protect-task"]
fn project_protect_task_windows_admin_dacl_junction_and_lock_negatives() {
    use crate::project::os::platform::{
        ensure_strict_dir_at, lock_strict_file_at, read_strict_trusted_at, verify_strict_dir,
    };
    use crate::share::platform_exec::exec_account_files::{write_trusted, CONFIG_SDDL};
    use std::process::Command;

    let base = std::env::var_os("RUNNER_TEMP")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let tmp = tempfile::tempdir_in(&base).unwrap();
    let dir = tmp.path().join("Smart Explorer");
    let file = dir.join("protected-projects.json");
    let lock = dir.join(".protected-projects.lock");

    // 1. Clean missing dir -> Absent.
    assert_eq!(
        read_strict_trusted_at(&file, PROTECTED_MAX_BYTES).unwrap(),
        None
    );

    // 2. Strict dir + CONFIG_SDDL file + lock -> OK!
    ensure_strict_dir_at(&dir).unwrap();
    verify_strict_dir(&dir).unwrap();
    let _lock = lock_strict_file_at(&lock).unwrap();
    drop(_lock);
    let payload = br#"{"schema":1,"projects":[]}"#;
    write_trusted(&file, payload, CONFIG_SDDL).unwrap();
    assert_eq!(
        read_strict_trusted_at(&file, PROTECTED_MAX_BYTES)
            .unwrap()
            .as_deref(),
        Some(payload.as_slice())
    );

    // 3. Writable DACL (`Users:M`) -> Unreadable!
    assert!(Command::new("icacls")
        .args([
            file.to_string_lossy().as_ref(),
            "/grant",
            "*S-1-5-32-545:(M)"
        ])
        .status()
        .unwrap()
        .success());
    assert!(read_strict_trusted_at(&file, PROTECTED_MAX_BYTES).is_err());

    // 4. Inherited/unprotected DACL -> Unreadable!
    assert!(Command::new("icacls")
        .args([file.to_string_lossy().as_ref(), "/inheritance:e"])
        .status()
        .unwrap()
        .success());
    assert!(read_strict_trusted_at(&file, PROTECTED_MAX_BYTES).is_err());

    // 5. Tampered lock file (`Everyone:F`) -> lock_strict_file_at refuses!
    assert!(Command::new("icacls")
        .args([lock.to_string_lossy().as_ref(), "/grant", "*S-1-1-0:(F)"])
        .status()
        .unwrap()
        .success());
    assert!(lock_strict_file_at(&lock).is_err());

    // 6. Tampered parent dir (`Everyone:F`) with missing leaf -> Err (NEVER Absent, no silent repair)!
    let _ = std::fs::remove_file(&file);
    assert!(Command::new("icacls")
        .args([dir.to_string_lossy().as_ref(), "/grant", "*S-1-1-0:(F)"])
        .status()
        .unwrap()
        .success());
    assert!(read_strict_trusted_at(&file, PROTECTED_MAX_BYTES).is_err());
    assert!(ensure_strict_dir_at(&dir).is_err());

    // 7. Directory junction -> rejected!
    let target_dir = tmp.path().join("real-target");
    std::fs::create_dir_all(&target_dir).unwrap();
    let junc = tmp.path().join("junction-dir");
    assert!(Command::new("cmd")
        .args([
            "/C",
            "mklink",
            "/J",
            &junc.to_string_lossy(),
            &target_dir.to_string_lossy()
        ])
        .status()
        .unwrap()
        .success());
    assert!(
        read_strict_trusted_at(&junc.join("protected-projects.json"), PROTECTED_MAX_BYTES).is_err()
    );
}
