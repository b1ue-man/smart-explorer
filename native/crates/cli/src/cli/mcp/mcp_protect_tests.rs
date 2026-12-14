//! Server-side MCP protection tests: `ProjectGuard`, `LocalBinding` parent
//! directory identity, live `MergeAuthority`, MCP `project` vs `se` CLI
//! action parity (clap multi-value, `cp` read/write, `shell` at `SeOnly`),
//! port-bound `verified_cwd`/`verified_env`, `JobSink` timeout finality,
//! and `job_input` scopes (plan M6, Tor 2 T2-01, T2-06, T2-09, T2-10, T2-15).
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use super::agent_route::Binding;
use super::project_action_guard::{check_project_tool_action, check_se_cli_args};
use super::project_guard::{MergeAuthority, ProjectGuard};
use super::project_tool::project_tool_args::Action;
use super::targets::Targets;
use crate::project::agent::{self, View};
use crate::project::{
    current_os_account, load_snapshot_with, path_id, AccessReach, Change, ProjectProtection,
    ProjectRecord, ProjectStore, ProtectedProjectEntry, Role, SystemProtection,
};

const ID_1: &str = "0123456789abcdef0123456789abc001";
const ID_2: &str = "0123456789abcdef0123456789abc002";

fn record(id: &str, name: &str, root: &Path, protection: ProjectProtection) -> ProjectRecord {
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

struct DefaultViewCleanup {
    store: ProjectStore,
    record: ProjectRecord,
    view_id: Option<String>,
}

impl Drop for DefaultViewCleanup {
    fn drop(&mut self) {
        if let Some(vid) = self.view_id.as_deref() {
            let _ = agent::discard(&self.record, vid, &AtomicBool::new(false));
        }
        let _ = self.store.remove(&self.record.id);
    }
}

#[test]
fn project_protect_task_mcp_file_write_patch_replace_transfer_and_local_binding() {
    let dir = tempfile::tempdir().unwrap();
    let store = ProjectStore::at(dir.path().join("projects"));
    let work = dir.path().join("arbeit");
    let proj = work.join("Demo");
    let free = work.join("Frei");
    std::fs::create_dir_all(proj.join("src")).unwrap();
    std::fs::create_dir_all(&free).unwrap();
    std::fs::write(free.join("ok.txt"), "hello").unwrap();

    // 1. `SeOnly`: SE direct local write ALLOWED, control planes BLOCKED!
    store
        .save(&record(ID_1, "Demo", &proj, ProjectProtection::SeOnly))
        .unwrap();
    let g_se = ProjectGuard::in_store_with_system(store.clone(), SystemProtection::Absent, None);
    let targets = Targets::default();
    let r_proj = targets
        .resolve(&proj.join("src/a.rs").to_string_lossy())
        .unwrap();
    assert!(g_se.check(&r_proj, Change::Entry).is_ok());

    let cp_path = crate::support_dirs::app_data_dir().join("projects/p1.json");
    assert!(g_se
        .check_local_reach(&cp_path, Change::Entry, AccessReach::Entry)
        .is_err());

    // 2. `GhostOnly`: direct write into `Demo`, tree ops on parent `/arbeit`,
    //    AND transfer into `Demo` (child `Demo/ok.txt`) ALL BLOCKED!
    store
        .save(&record(ID_1, "Demo", &proj, ProjectProtection::GhostOnly))
        .unwrap();
    let g_ghost = ProjectGuard::in_store_with_system(store.clone(), SystemProtection::Absent, None);
    assert!(g_ghost.check(&r_proj, Change::Entry).is_err());

    let r_parent = targets.resolve(&work.to_string_lossy()).unwrap();
    assert!(g_ghost.check(&r_parent, Change::Tree).is_err());
    let r_free = targets
        .resolve(&free.join("ok.txt").to_string_lossy())
        .unwrap();
    assert!(g_ghost.check(&r_free, Change::Entry).is_ok());

    let r_proj_dir = targets.resolve(&proj.to_string_lossy()).unwrap();
    assert!(g_ghost.check_transfer(&r_free, &r_proj_dir, false).is_err());
    assert!(g_ghost.check_transfer(&r_proj, &r_free, true).is_err());

    // 3. `LocalBinding` (`ConfinedDirectory` parent identity) detects directory swap!
    let swappable = work.join("swap_dir");
    let decoy = work.join("swap_dir_old");
    std::fs::create_dir_all(&swappable).unwrap();
    let target_file = swappable.join("item.txt");
    let binding = g_ghost
        .bind_local_path(&target_file, Change::Entry, AccessReach::Entry)
        .unwrap();
    assert!(binding.reverify(&g_ghost.fresh()).is_ok());

    std::fs::rename(&swappable, &decoy).unwrap();
    std::fs::create_dir_all(&swappable).unwrap();
    assert!(binding.reverify(&g_ghost.fresh()).is_err());

    // 4. `Unreadable` system registry fails closed even on free paths!
    let g_bad = ProjectGuard::in_store_with_system(
        store,
        SystemProtection::Unreadable("bad dacl".into()),
        None,
    );
    assert!(g_bad.check(&r_free, Change::Entry).is_err());

    // 5. Real `Binding` + `MergeAuthority`: checks `view_id`, `is_ghost`, `original_identity`,
    //    AND `project_id` live (Tor 2 T2-06)!
    let default_store = ProjectStore::open_default();
    let unique_id = format!(
        "{:016x}{:016x}",
        std::process::id() as u64,
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.as_nanos() as u64)
    );
    let merge_root = dir.path().join("merge-demo");
    std::fs::create_dir_all(&merge_root).unwrap();
    std::fs::write(merge_root.join("a.txt"), "base\n").unwrap();
    let rec = record(
        &unique_id,
        &format!("Merge-{}", &unique_id[..8]),
        &merge_root,
        ProjectProtection::GhostOnly,
    );
    default_store.save(&rec).unwrap();
    let mut cleanup = DefaultViewCleanup {
        store: default_store.clone(),
        record: rec.clone(),
        view_id: None,
    };
    let view = View::create(rec, &AtomicBool::new(false)).unwrap();
    let vid = view.id().to_string();
    let orig_id = view.original_identity().to_string();
    cleanup.view_id = Some(vid.clone());
    let bound = Arc::new(Binding::new(view).unwrap());

    let my_acct = current_os_account().unwrap();
    let canon = path_id::plain_path(&path_id::resolve_best_effort(&merge_root))
        .to_string_lossy()
        .into_owned();
    let sys_bound = SystemProtection::Active(vec![ProtectedProjectEntry {
        root: path_id::plain_path(&merge_root)
            .to_string_lossy()
            .into_owned(),
        canonical_root: Some(canon),
        mode: ProjectProtection::GhostOnly,
        name: Some("MergeDemo".into()),
        project_id: Some(unique_id.clone()),
        owner_account: Some(my_acct),
    }]);
    let g_bound = ProjectGuard::in_store_with_system(default_store, sys_bound, None);
    let good_auth = MergeAuthority {
        project_id: unique_id,
        project_root: merge_root.clone(),
        view_id: vid,
        is_ghost: false,
        original_identity: orig_id,
        view_generation: 1,
        binding: bound.clone(),
    };
    assert!(g_bound
        .check_local_for_merge(&merge_root.join("a.txt"), &good_auth, 1)
        .is_ok());

    // Tampered `view_generation`, `view_id`, `is_ghost`, `original_identity`, OR `project_id` MUST be refused!
    assert!(g_bound
        .check_local_for_merge(&merge_root.join("a.txt"), &good_auth, 2)
        .is_err());

    let mut bad_vid = good_auth.clone();
    bad_vid.view_id = "deadbeef".into();
    assert!(g_bound
        .check_local_for_merge(&merge_root.join("a.txt"), &bad_vid, 1)
        .is_err());

    let mut bad_ghost = good_auth.clone();
    bad_ghost.is_ghost = true;
    assert!(g_bound
        .check_local_for_merge(&merge_root.join("a.txt"), &bad_ghost, 1)
        .is_err());

    let mut bad_orig = good_auth.clone();
    bad_orig.original_identity = "tampered-inode".into();
    assert!(g_bound
        .check_local_for_merge(&merge_root.join("a.txt"), &bad_orig, 1)
        .is_err());

    let mut bad_pid = good_auth;
    bad_pid.project_id = ID_2.into();
    assert!(g_bound
        .check_local_for_merge(&merge_root.join("a.txt"), &bad_pid, 1)
        .is_err());
    drop(bound);
}

#[test]
fn project_protect_task_mcp_project_and_se_cli_action_parity() {
    let dir = tempfile::tempdir().unwrap();
    let store = ProjectStore::at(dir.path().join("projects"));
    let work = dir.path().join("arbeit");
    let proj = work.join("Demo");
    let strict_proj = work.join("StrictDemo");
    let se_proj = work.join("SeDemo");
    let free = work.join("Frei");
    std::fs::create_dir_all(&proj).unwrap();
    std::fs::create_dir_all(&strict_proj).unwrap();
    std::fs::create_dir_all(&se_proj).unwrap();
    std::fs::create_dir_all(&free).unwrap();

    store
        .save(&record(ID_1, "Demo", &proj, ProjectProtection::GhostOnly))
        .unwrap();
    store
        .save(&record(ID_2, "Frei", &free, ProjectProtection::Off))
        .unwrap();
    let snap = load_snapshot_with(&store, SystemProtection::Absent);
    let args = |xs: &[&str]| xs.iter().map(|s| s.to_string()).collect::<Vec<_>>();

    // Parity: `leave`, `folders`, `rules`, `remove_member` BLOCKED on `Demo`, ALLOWED on `Frei`!
    assert!(check_project_tool_action(
        &store,
        &snap,
        &Action::Leave {
            project: "Demo".into()
        }
    )
    .is_err());
    assert!(check_se_cli_args(&store, &snap, &args(&["project", "leave", "Demo"]), None).is_err());
    assert!(check_project_tool_action(
        &store,
        &snap,
        &Action::Leave {
            project: "Frei".into()
        }
    )
    .is_ok());
    assert!(check_se_cli_args(&store, &snap, &args(&["project", "leave", "Frei"]), None).is_ok());

    assert!(check_project_tool_action(
        &store,
        &snap,
        &Action::Folders {
            project: "Demo".into(),
            work_folders: vec![".".into()]
        }
    )
    .is_err());
    assert!(check_se_cli_args(
        &store,
        &snap,
        &args(&["project", "folders", "Demo", "."]),
        None
    )
    .is_err());
    assert!(check_project_tool_action(
        &store,
        &snap,
        &Action::Rules {
            project: "Demo".into(),
            rules: vec![]
        }
    )
    .is_err());
    assert!(check_se_cli_args(
        &store,
        &snap,
        &args(&["project", "rules", "Demo", "--clear"]),
        None
    )
    .is_err());
    assert!(check_project_tool_action(
        &store,
        &snap,
        &Action::RemoveMember {
            project: "Demo".into(),
            device: "d2".into()
        }
    )
    .is_err());
    assert!(check_se_cli_args(
        &store,
        &snap,
        &args(&["project", "remove-member", "Demo", "d2"]),
        None
    )
    .is_err());

    // Clap multi-value parsing: `se project create Ok /free/sub --work a b` allowed without misparsing `b`!
    let free_sub = free.join("sub").to_string_lossy().into_owned();
    assert!(check_se_cli_args(
        &store,
        &snap,
        &args(&["project", "create", "Ok", &free_sub, "--work", "a", "b"]),
        None
    )
    .is_ok());
    // `create` overlapping protected `Demo` OR passing `--protect` refused!
    assert!(check_se_cli_args(
        &store,
        &snap,
        &args(&["project", "create", "Shadow", &proj.to_string_lossy()]),
        None
    )
    .is_err());
    assert!(check_se_cli_args(
        &store,
        &snap,
        &args(&["project", "create", "Ok", &free_sub, "--protect", "strict"]),
        None
    )
    .is_err());

    // `se cp`: source is `Read` (allowed at GhostOnly, blocked at Strict!), dst is `Write` (blocked at GhostOnly!) (Tor 2 T2-09)!
    let proj_file = proj.join("a.txt").to_string_lossy().into_owned();
    let free_file = free.join("b.txt").to_string_lossy().into_owned();
    assert!(check_se_cli_args(&store, &snap, &args(&["cp", &proj_file, &free_file]), None).is_ok());
    assert!(
        check_se_cli_args(&store, &snap, &args(&["cp", &free_file, &proj_file]), None).is_err()
    );
    assert!(
        check_se_cli_args(&store, &snap, &args(&["mv", &proj_file, &free_file]), None).is_err()
    );

    let strict_store = ProjectStore::at(dir.path().join("projects-strict"));
    strict_store
        .save(&record(
            ID_1,
            "StrictDemo",
            &strict_proj,
            ProjectProtection::Strict,
        ))
        .unwrap();
    let strict_snap = load_snapshot_with(&strict_store, SystemProtection::Absent);
    let strict_file = strict_proj.join("a.txt").to_string_lossy().into_owned();
    assert!(check_se_cli_args(
        &strict_store,
        &strict_snap,
        &args(&["cp", &strict_file, &free_file]),
        None
    )
    .is_err());

    // `se shell` at `SeOnly` routes through shell evaluator (blocked for protected cwd, allowed for free!) (T2-09)!
    let se_store = ProjectStore::at(dir.path().join("projects-se"));
    se_store
        .save(&record(ID_1, "SeDemo", &se_proj, ProjectProtection::SeOnly))
        .unwrap();
    let se_snap = load_snapshot_with(&se_store, SystemProtection::Absent);
    assert!(check_se_cli_args(
        &se_store,
        &se_snap,
        &args(&["shell", "--cwd", &se_proj.to_string_lossy(), "touch", "x"]),
        None
    )
    .is_err());
    assert!(check_se_cli_args(
        &se_store,
        &se_snap,
        &args(&["shell", "--cwd", &free.to_string_lossy(), "echo", "hi"]),
        None
    )
    .is_ok());

    // Read-only & remote commands remain allowed; admin & control-plane stdin refused!
    assert!(check_project_tool_action(&store, &snap, &Action::List).is_ok());
    assert!(check_se_cli_args(
        &store,
        &snap,
        &args(&["project", "protect-status", "--json"]),
        None
    )
    .is_ok());
    assert!(check_se_cli_args(
        &store,
        &snap,
        &args(&["project", "protect-system", "list"]),
        None
    )
    .is_ok());
    assert!(check_se_cli_args(
        &store,
        &snap,
        &args(&["project", "protect", "Demo", "off"]),
        None
    )
    .is_err());
    assert!(check_se_cli_args(&store, &snap, &args(&["rm", "@prod:/tmp/old.log"]), None).is_ok());
    let cp_stdin = crate::support_dirs::app_data_dir()
        .join("projects")
        .to_string_lossy()
        .into_owned();
    assert!(check_se_cli_args(
        &store,
        &snap,
        &args(&["project", "status", "Demo"]),
        Some(&cp_stdin)
    )
    .is_err());
}
