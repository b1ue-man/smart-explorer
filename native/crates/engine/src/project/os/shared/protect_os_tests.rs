//! Engine-OS tests for registry mutation locks, binding conflicts, view
//! authorization, control-plane protection, and view work-dir exemption
//! (plan M6, T1-01, T1-02, T1-06, T1-08, R2-A, R2-B, R2-F, Tor 2 T2-04..11, T2-15).
use std::path::Path;
use std::sync::atomic::AtomicBool;

use crate::project::agent::{self, View};
use crate::project::core::protect::{AccessReach, ProtectedProjectEntry};
use crate::project::core::types::{ProjectProtection, ProjectRecord, ProjectShared, Role};
use crate::project::os::path_id;
use crate::project::os::platform::current_os_account;
use crate::project::os::protect::{
    check_control_plane, check_control_plane_for, check_control_plane_glob,
    check_view_authorization, load_snapshot_with, SystemProtection,
};
use crate::project::os::protect_registry::{set_local_protection, WeakeningAuth};
use crate::project::os::store::{new_project_id, ProjectStore};

const ID_1: &str = "0123456789abcdef0123456789abc001";
const ID_2: &str = "0123456789abcdef0123456789abc002";
const ID_3: &str = "0123456789abcdef0123456789abc003";

fn record_at(id: &str, name: &str, root: &Path, protection: ProjectProtection) -> ProjectRecord {
    let mut shared = ProjectShared::new(id.into(), name.into(), "dev-1".into(), "Dev".into());
    shared.work_folders = vec![".".into()];
    ProjectRecord {
        id: id.into(),
        name: name.into(),
        role: Role::Hub,
        root: path_id::plain_path(root).to_string_lossy().into_owned(),
        hub_device_id: "dev-1".into(),
        members: Vec::new(),
        shared: Some(shared),
        protection,
    }
}

struct DefaultStoreCleanup {
    store: ProjectStore,
    record: ProjectRecord,
    view_id: Option<String>,
}

impl Drop for DefaultStoreCleanup {
    fn drop(&mut self) {
        if let Some(vid) = self.view_id.as_deref() {
            let _ = agent::discard(&self.record, vid, &AtomicBool::new(false));
        }
        let _ = self.store.remove(&self.record.id);
    }
}

#[test]
fn project_protect_task_binding_conflict_and_view_authorization() {
    let dir = tempfile::tempdir().unwrap();
    let store = ProjectStore::at(dir.path().join("projects"));
    let root = dir.path().join("repo");
    let nested = root.join("inner");
    std::fs::create_dir_all(&nested).unwrap();
    std::fs::write(root.join("a.txt"), "v1\n").unwrap();

    let rec = record_at(ID_1, "Demo", &root, ProjectProtection::GhostOnly);
    store.save(&rec).unwrap();
    let canon = path_id::plain_path(&path_id::resolve_best_effort(&root))
        .to_string_lossy()
        .into_owned();
    let nested_canon = path_id::plain_path(&path_id::resolve_best_effort(&nested))
        .to_string_lossy()
        .into_owned();
    let my_account = current_os_account().unwrap();

    // 1. Valid matching project_id + owner_account -> authorized!
    let valid_sys = SystemProtection::Active(vec![ProtectedProjectEntry {
        root: rec.root.clone(),
        canonical_root: Some(canon.clone()),
        mode: ProjectProtection::GhostOnly,
        name: Some("Demo".into()),
        project_id: Some(ID_1.into()),
        owner_account: Some(my_account.clone()),
    }]);
    let snap_ok = load_snapshot_with(&store, valid_sys);
    assert!(snap_ok.areas.iter().all(|a| a.binding_conflict.is_none()));
    check_view_authorization(&snap_ok, ID_1, &root, &root.join("a.txt"), true).unwrap();
    #[cfg(unix)]
    {
        let root_alias = dir.path().join("repo-alias");
        let outside = dir.path().join("outside.txt");
        std::fs::write(&outside, "secret\n").unwrap();
        std::os::unix::fs::symlink(&root, &root_alias).unwrap();
        check_view_authorization(&snap_ok, ID_1, &root_alias, &root_alias.join("a.txt"), true)
            .unwrap();
        let escape = root.join("escape-link");
        std::os::unix::fs::symlink(&outside, &escape).unwrap();
        assert!(check_view_authorization(
            &snap_ok,
            ID_1,
            &root_alias,
            &root_alias.join("escape-link"),
            true
        )
        .is_err());
        std::fs::remove_file(&escape).unwrap();
    }

    // 2. Same root + foreign project_id -> conflict & refused!
    let wrong_id = SystemProtection::Active(vec![ProtectedProjectEntry {
        root: rec.root.clone(),
        canonical_root: Some(canon.clone()),
        mode: ProjectProtection::GhostOnly,
        name: Some("Demo".into()),
        project_id: Some(ID_2.into()),
        owner_account: Some(my_account.clone()),
    }]);
    let snap_wrong_id = load_snapshot_with(&store, wrong_id);
    assert!(snap_wrong_id
        .areas
        .iter()
        .any(|a| a.binding_conflict.is_some()));
    assert!(
        check_view_authorization(&snap_wrong_id, ID_1, &root, &root.join("a.txt"), true).is_err()
    );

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
        project_id: Some(ID_1.into()),
        owner_account: Some(foreign_acct),
    }]);
    let snap_wrong_owner = load_snapshot_with(&store, wrong_owner);
    assert!(
        check_view_authorization(&snap_wrong_owner, ID_1, &root, &root.join("a.txt"), true)
            .is_err()
    );

    // 4. Unbound pure-blocking system entry (None/None) -> NEVER grants merge!
    let unbound = SystemProtection::Active(vec![ProtectedProjectEntry {
        root: rec.root.clone(),
        canonical_root: Some(canon.clone()),
        mode: ProjectProtection::GhostOnly,
        name: Some("Locked".into()),
        project_id: None,
        owner_account: None,
    }]);
    let snap_unbound = load_snapshot_with(&store, unbound);
    assert!(
        check_view_authorization(&snap_unbound, ID_1, &root, &root.join("a.txt"), true).is_err()
    );

    // 5. Two colliding system entries on same canonical root -> binding_conflict & refused (T2-11)!
    let sys_collision = SystemProtection::Active(vec![
        ProtectedProjectEntry {
            root: rec.root.clone(),
            canonical_root: Some(canon.clone()),
            mode: ProjectProtection::GhostOnly,
            name: Some("A".into()),
            project_id: Some(ID_1.into()),
            owner_account: Some(my_account.clone()),
        },
        ProtectedProjectEntry {
            root: format!("{}/.", rec.root),
            canonical_root: Some(canon.clone()),
            mode: ProjectProtection::Strict,
            name: Some("B".into()),
            project_id: Some(ID_2.into()),
            owner_account: Some(my_account.clone()),
        },
    ]);
    let snap_coll = load_snapshot_with(&store, sys_collision);
    assert!(snap_coll.areas.iter().any(|a| a.binding_conflict.is_some()));
    assert!(check_view_authorization(&snap_coll, ID_1, &root, &root.join("a.txt"), true).is_err());

    // 6. Nested protected subfolder `/repo/inner` MUST refuse view bound only to `/repo` (T2-11)!
    let sys_nested = SystemProtection::Active(vec![
        ProtectedProjectEntry {
            root: rec.root.clone(),
            canonical_root: Some(canon),
            mode: ProjectProtection::GhostOnly,
            name: Some("Outer".into()),
            project_id: Some(ID_1.into()),
            owner_account: Some(my_account.clone()),
        },
        ProtectedProjectEntry {
            root: path_id::plain_path(&nested).to_string_lossy().into_owned(),
            canonical_root: Some(nested_canon),
            mode: ProjectProtection::Strict,
            name: Some("Inner".into()),
            project_id: Some(ID_3.into()),
            owner_account: Some(my_account),
        },
    ]);
    let snap_nested = load_snapshot_with(&store, sys_nested);
    assert!(
        check_view_authorization(&snap_nested, ID_1, &root, &nested.join("x.txt"), true).is_err()
    );

    // 7. Real `View::create` + `Off -> GhostOnly -> Strict` + `View::resume` + live auth + `reconcile`
    //    using an isolated unique project ID in `ProjectStore::open_default()` with RAII cleanup (T2-15)!
    let cancel = AtomicBool::new(false);
    let view_root = dir.path().join("view-repo");
    std::fs::create_dir_all(&view_root).unwrap();
    std::fs::write(view_root.join("a.txt"), "v1\n").unwrap();
    let default_store = ProjectStore::open_default();
    let unique_id = new_project_id().unwrap();
    let unique_name = format!("PPTest-{}", &unique_id[..8]);
    let mut off_rec = record_at(&unique_id, &unique_name, &view_root, ProjectProtection::Off);
    default_store.save(&off_rec).unwrap();
    let mut cleanup = DefaultStoreCleanup {
        store: default_store.clone(),
        record: off_rec.clone(),
        view_id: None,
    };

    let snap_off = load_snapshot_with(&default_store, SystemProtection::Absent);
    assert!(check_view_authorization(
        &snap_off,
        &unique_id,
        &view_root,
        &view_root.join("a.txt"),
        true
    )
    .is_ok());

    let view = View::create(off_rec.clone(), &cancel).unwrap();
    let vid = view.id().to_string();
    cleanup.view_id = Some(vid.clone());
    std::fs::write(view.path().join("a.txt"), "v2-from-view\n").unwrap();
    drop(view); // detach

    let out1 = set_local_protection(
        &default_store,
        &unique_id,
        ProjectProtection::GhostOnly,
        &WeakeningAuth::for_initial(),
    )
    .unwrap();
    assert!(out1.verified);
    let old_ghost = crate::project::os::protect_registry::entry_for_record(
        &out1.record,
        ProjectProtection::GhostOnly,
    )
    .unwrap();
    let out2 = set_local_protection(
        &default_store,
        &unique_id,
        ProjectProtection::Strict,
        &WeakeningAuth::for_previous(Some(&old_ghost)),
    )
    .unwrap();
    assert!(out2.verified);
    off_rec = out2.record;
    cleanup.record = off_rec.clone();

    // 8. Stored vs live canonical_root mismatch marks `binding_conflict` and blocks
    //    direct writes EVEN when mode is `SeOnly` against `min_mode = GhostOnly` (Tor 2 R2-3)!
    let drifted = dir.path().join("drifted-root");
    let other_real = dir.path().join("other-real");
    std::fs::create_dir_all(&drifted).unwrap();
    std::fs::create_dir_all(&other_real).unwrap();
    let drifted_s = path_id::plain_path(&drifted).to_string_lossy().into_owned();
    let other_canon = path_id::plain_path(&path_id::resolve_best_effort(&other_real))
        .to_string_lossy()
        .into_owned();
    let drift_acct = crate::project::os::platform::current_os_account().unwrap();
    let sys_drift = SystemProtection::Active(vec![ProtectedProjectEntry {
        root: drifted_s,
        canonical_root: Some(other_canon),
        mode: ProjectProtection::SeOnly,
        name: Some("Drifted".into()),
        project_id: Some(ID_2.into()),
        owner_account: Some(drift_acct),
    }]);
    let snap_drift = load_snapshot_with(&store, sys_drift);
    assert!(snap_drift
        .areas
        .iter()
        .any(|a| a.name == "Drifted" && a.binding_conflict.is_some()));
    let drift_err = crate::project::os::protect_control::check_direct_access(
        &snap_drift,
        &drifted.join("file.txt"),
        AccessReach::Entry,
        ProjectProtection::GhostOnly,
        crate::project::core::protect::AccessKind::Write,
    )
    .unwrap_err();
    assert!(drift_err.contains("widersprüchliche"), "{drift_err}");
    // Same drifted `SeOnly` conflict MUST ALSO block ordinary shell candidates at MCP threshold `GhostOnly` (R3-03)!
    let (shell_drift, _) = crate::project::os::protect_shell::evaluate_shell_with_env(
        &snap_drift,
        crate::project::core::shell_scan::ShellInput::Command {
            text: "touch file.txt",
            dialect: crate::project::core::shell_scan::ShellDialect::Posix,
        },
        std::slice::from_ref(&drifted),
        None,
        &std::collections::BTreeMap::new(),
        ProjectProtection::GhostOnly,
        true,
        None,
        None,
    );
    let shell_drift_err = shell_drift.expect("drifted SeOnly conflict must block shell write");
    assert!(
        shell_drift_err.contains("widersprüchliche"),
        "{shell_drift_err}"
    );

    let resumed = View::resume(&off_rec, &vid).unwrap();
    let snap_live = load_snapshot_with(&default_store, SystemProtection::Absent);
    assert!(resumed.verify_live_authorization(&snap_live).is_ok());
    let report = resumed
        .reconcile(Default::default(), None, true, |_| Ok(()), &cancel)
        .unwrap();
    assert!(report.merged);
    assert_eq!(
        std::fs::read_to_string(view_root.join("a.txt")).unwrap(),
        "v2-from-view\n"
    );
    // Crash between publication and directory confirmation. The live
    // bytes match mine; a preview must not acknowledge the receipt.
    let home = agent::views_meta_root().join(&vid);
    let journal = std::fs::read_dir(home.join("journal")).unwrap()
        .next().unwrap().unwrap().path();
    let receipt = || -> serde_json::Value {
        serde_json::from_slice(&std::fs::read(&journal).unwrap()).unwrap()
    };
    let mut pending = receipt();
    pending["done"] = false.into();
    std::fs::remove_file(home.join("merged")).unwrap();
    crate::support_dirs::write_private_atomic(&journal, &serde_json::to_vec(&pending).unwrap()).unwrap();
    resumed.reconcile(Vec::new(), None, false, |_| Ok(()), &cancel).unwrap();
    assert_eq!(receipt()["done"], false);
    assert!(resumed.reconcile(Vec::new(), None, true, |_| Ok(()), &cancel).unwrap().merged);
    assert_eq!(receipt()["done"], true);
    // A previous discard invalidated the index and removed the work tree.
    let work = resumed.path().to_owned();
    drop(resumed);
    std::fs::rename(home.join("index.json"), home.join("discarded.json")).unwrap();
    std::fs::remove_file(work.join("a.txt")).unwrap();
    std::fs::remove_dir(&work).unwrap();
    assert!(View::resume(&off_rec, &vid).is_err());
    agent::discard(&off_rec, &vid, &cancel).unwrap();
    assert!(!home.join("discarded.json").exists());
    assert!(!home.join("base").exists());
    cleanup.view_id = None;
}

#[test]
fn project_protect_task_control_planes_and_view_work_dir_exemption() {
    let app_data = crate::support_dirs::app_data_dir();
    let projects_dir = app_data.join("projects");
    let meta_root = agent::views_meta_root();
    let work_root = agent::views_work_root();
    let my_meta = meta_root.join(ID_1).join("index.json");
    let my_work = work_root.join(ID_1);
    let sibling_work = work_root.join(ID_2);

    // Control planes blocked directly (masks = Off).
    assert!(check_control_plane(&projects_dir.join("p1.json"), AccessReach::Entry).is_err());
    assert!(check_control_plane(&my_meta, AccessReach::Entry).is_err());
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

    // Recursive mutations on workspace hook config dirs blocked (Tor 2 T2-07)!
    for ws_dir in [
        "/tmp/repo/.agents",
        "/tmp/repo/.claude",
        "/tmp/repo/.gemini",
    ] {
        assert!(
            check_control_plane(Path::new(ws_dir), AccessReach::Tree).is_err(),
            "Tree access on {ws_dir} must be blocked"
        );
    }

    // Globs against control planes (including dynamic intermediate wildcards) blocked,
    // while free siblings under `.claude/skills` and `.gemini/antigravity-cli/brain` stay allowed (R3-11)!
    assert!(check_control_plane_glob("/tmp/repo/.agents/hook*", AccessReach::Entry, None).is_err());
    assert!(check_control_plane_glob("/tmp/repo/*/hooks.json", AccessReach::Entry, None).is_err());
    assert!(check_control_plane_glob("/tmp/repo/*/.agents/*", AccessReach::Entry, None).is_err());
    assert!(check_control_plane_glob("/tmp/repo/.claude*", AccessReach::Entry, None).is_err());
    assert!(check_control_plane_glob("/tmp/free/*.txt", AccessReach::Entry, None).is_ok());
    assert_eq!(
        crate::project::os::protect_control::glob_static_dir("C:/*.txt", true).as_deref(),
        Some("C:/")
    );
    #[cfg(windows)]
    {
        let drive_root = format!(
            "{}/*.txt",
            std::env::temp_dir()
                .to_string_lossy()
                .replace('\\', "/")
                .split('/')
                .next()
                .unwrap_or("C:")
        );
        let forms = crate::project::os::protect_control::resolve_glob_forms(&drive_root, true)
            .expect("Windows drive-root glob must resolve with C:/ preserved");
        assert!(forms.iter().any(|f| f.ends_with("/*.txt")), "{forms:?}");
        assert!(check_control_plane_glob(&drive_root, AccessReach::Entry, None).is_ok());
    }
    assert!(
        check_control_plane_glob("/tmp/u/.claude/skills/*.md", AccessReach::Entry, None).is_ok()
    );
    assert!(check_control_plane_glob(
        "/tmp/u/.gemini/antigravity-cli/brain/*.md",
        AccessReach::Entry,
        None
    )
    .is_ok());

    // Own bound view work dir exempts ONLY `smart_explorer-views/<id>`, NEVER `<AD>/agent-views` (T2-04)!
    assert!(check_control_plane_for(
        &my_work.join("src/a.rs"),
        AccessReach::Entry,
        Some(&my_work)
    )
    .is_ok());
    assert!(check_control_plane_for(&my_meta, AccessReach::Entry, Some(&my_work)).is_err());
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
        let glob_claude = format!(
            "{}/.claude/sett*",
            home.to_string_lossy().replace('\\', "/")
        );
        assert!(check_control_plane_glob(&glob_claude, AccessReach::Entry, None).is_err());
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
