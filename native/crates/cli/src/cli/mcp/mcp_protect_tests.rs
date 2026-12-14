//! Server-side MCP protection tests: `ProjectGuard`, `LocalBinding` parent
//! directory identity, transfer child checks, `project://` fail-closed,
//! MCP `project` vs `se project ...` parity, port-bound shell session checks,
//! and `job_input` scope checks (plan M6, T1-02..05, R2-B..E).
use std::collections::BTreeMap;
use std::path::Path;

use super::project_action_guard::{check_project_tool_action, check_se_cli_args};
use super::project_guard::{MergeAuthority, ProjectGuard};
use super::project_tool::project_tool_args::Action;
use super::shell_protect::{
    check_job_input, check_local_command, check_port_command_locked, update_port_after_command,
    JobScope, PortExecState, PortOrigin,
};
use super::targets::Targets;
use crate::cli::shell_session::{CommandOutcome, Dialect, OutcomeStatus};
use crate::project::{
    current_os_account, load_snapshot_with, path_id, AccessReach, Change, ProjectProtection,
    ProjectRecord, ProjectStore, ProtectedProjectEntry, Role, SystemProtection,
};
use crate::share::ExecCommand;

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
        .save(&record("p1", "Demo", &proj, ProjectProtection::SeOnly))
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

    // 2. `GhostOnly`: direct write into `Demo`, tree ops (`remove`/`move`/`replace`) on parent `/arbeit`,
    //    AND transfer into existing dir `/arbeit/Demo` (child `Demo/ok.txt`) ALL BLOCKED!
    store
        .save(&record("p1", "Demo", &proj, ProjectProtection::GhostOnly))
        .unwrap();
    let g_ghost = ProjectGuard::in_store_with_system(store.clone(), SystemProtection::Absent, None);
    assert!(g_ghost.check(&r_proj, Change::Entry).is_err());

    let r_parent = targets.resolve(&work.to_string_lossy()).unwrap();
    assert!(g_ghost.check(&r_parent, Change::Tree).is_err());
    // Unchanged free sibling under `/arbeit` stays ALLOWED!
    let r_free = targets
        .resolve(&free.join("ok.txt").to_string_lossy())
        .unwrap();
    assert!(g_ghost.check(&r_free, Change::Entry).is_ok());

    // Transfer check: moving/copying `free/ok.txt` into existing dir `proj` checks `proj/ok.txt` -> BLOCKED!
    let r_proj_dir = targets.resolve(&proj.to_string_lossy()).unwrap();
    assert!(g_ghost.check_transfer(&r_free, &r_proj_dir, false).is_err());
    // Moving `proj/src/a.rs` out (`remove_source: true`) -> BLOCKED!
    assert!(g_ghost.check_transfer(&r_proj, &r_free, true).is_err());

    // 3. `LocalBinding` (`ConfinedDirectory` parent identity):
    //    Unchanged free folder passes re-verify; swapping the parent directory at the SAME path fails!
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
    assert!(
        binding.reverify(&g_ghost.fresh()).is_err(),
        "replacing parent directory at same path must trip LocalBinding identity check"
    );

    // 4. `Unreadable` system registry fails closed even on free paths!
    let g_bad = ProjectGuard::in_store_with_system(
        store.clone(),
        SystemProtection::Unreadable("bad dacl".into()),
        None,
    );
    assert!(g_bad.check(&r_free, Change::Entry).is_err());

    // 5. `MergeAuthority`: valid bound view allowed, mismatched project_id refused!
    let my_acct = current_os_account().unwrap();
    let canon = path_id::plain_path(&path_id::resolve_best_effort(&proj))
        .to_string_lossy()
        .into_owned();
    let sys_bound = SystemProtection::Active(vec![ProtectedProjectEntry {
        root: path_id::plain_path(&proj).to_string_lossy().into_owned(),
        canonical_root: Some(canon),
        mode: ProjectProtection::GhostOnly,
        name: Some("Demo".into()),
        project_id: Some("p1".into()),
        owner_account: Some(my_acct),
    }]);
    let g_bound = ProjectGuard::in_store_with_system(store, sys_bound, None);
    let good_auth = MergeAuthority {
        project_id: "p1".into(),
        project_root: proj.clone(),
        view_id: "v1".into(),
        is_ghost: true,
    };
    assert!(g_bound
        .check_local_for_merge(&proj.join("src/a.rs"), &good_auth)
        .is_ok());
    let wrong_auth = MergeAuthority {
        project_id: "p-wrong".into(),
        project_root: proj.clone(),
        view_id: "v1".into(),
        is_ghost: true,
    };
    assert!(g_bound
        .check_local_for_merge(&proj.join("src/a.rs"), &wrong_auth)
        .is_err());
}

#[test]
fn project_protect_task_mcp_project_and_se_cli_action_parity() {
    let dir = tempfile::tempdir().unwrap();
    let store = ProjectStore::at(dir.path().join("projects"));
    let work = dir.path().join("arbeit");
    let proj = work.join("Demo");
    let free = work.join("Frei");
    std::fs::create_dir_all(&proj).unwrap();
    std::fs::create_dir_all(&free).unwrap();

    store
        .save(&record("p1", "Demo", &proj, ProjectProtection::GhostOnly))
        .unwrap();
    store
        .save(&record("p2", "Frei", &free, ProjectProtection::Off))
        .unwrap();
    let snap = load_snapshot_with(&store, SystemProtection::Absent);
    let args = |xs: &[&str]| xs.iter().map(|s| s.to_string()).collect::<Vec<_>>();

    // Parity: `leave` BLOCKED on protected `Demo`, ALLOWED on unprotected `Frei` (both MCP & `se`)!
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

    // Parity: `folders`/`rules`/`remove_member` BLOCKED on `GhostOnly` `Demo`, ALLOWED on `Frei`!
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

    // Parity: `create` overlapping protected `Demo` or parent `/arbeit` BLOCKED, free subdir ALLOWED!
    assert!(check_project_tool_action(
        &store,
        &snap,
        &Action::Create {
            name: "Shadow".into(),
            folder: proj.to_string_lossy().into(),
            work_folders: vec![".".into()]
        }
    )
    .is_err());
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
        &args(&[
            "project",
            "create",
            "Ok",
            &free.join("sub").to_string_lossy(),
            "--protect",
            "strict"
        ]),
        None
    )
    .is_err());

    // Parity: `list`, `status`, `protect-status`, `protect-system list` ALLOWED!
    assert!(check_project_tool_action(&store, &snap, &Action::List).is_ok());
    assert!(check_se_cli_args(&store, &snap, &args(&["project", "list"]), None).is_ok());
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

    // `se project protect`, `se project protect-system add`, `se shell`, `se rm <proj>` REFUSED via MCP `se`;
    // remote targets (`@srv:/tmp/a`) UNTOUCHED!
    assert!(check_se_cli_args(
        &store,
        &snap,
        &args(&["project", "protect", "Demo", "off"]),
        None
    )
    .is_err());
    assert!(check_se_cli_args(
        &store,
        &snap,
        &args(&["project", "protect-system", "add", "/tmp/x", "strict"]),
        None
    )
    .is_err());
    assert!(check_se_cli_args(&store, &snap, &args(&["shell", "echo hi"]), None).is_err());
    assert!(check_se_cli_args(
        &store,
        &snap,
        &args(&["rm", &proj.join("a").to_string_lossy()]),
        None
    )
    .is_err());
    assert!(check_se_cli_args(&store, &snap, &args(&["rm", "@prod:/tmp/old.log"]), None).is_ok());

    // Stdin referencing a control plane is refused!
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

#[test]
fn project_protect_task_mcp_shell_port_binding_and_job_input() {
    let dir = tempfile::tempdir().unwrap();
    let store = ProjectStore::at(dir.path().join("projects"));
    let work = dir.path().join("arbeit");
    let proj = work.join("Demo");
    let free = work.join("Frei");
    std::fs::create_dir_all(&proj).unwrap();
    std::fs::create_dir_all(&free).unwrap();

    store
        .save(&record("p1", "Demo", &proj, ProjectProtection::GhostOnly))
        .unwrap();
    let snap = load_snapshot_with(&store, SystemProtection::Absent);
    let env = BTreeMap::new();
    let free_s = path_id::plain_path(&free).to_string_lossy().into_owned();

    let sh = |cmd: &str| ExecCommand::Shell {
        command: cmd.into(),
    };
    let port_check = |origin: &PortOrigin, st: &PortExecState, cmd: &str, req_cwd: Option<&str>| {
        check_port_command_locked(
            &snap,
            origin,
            st,
            Dialect::Posix,
            &sh(cmd),
            req_cwd,
            &env,
            None,
        )
    };
    let bad_cmd = format!(
        "touch {}/bad.txt",
        proj.to_string_lossy().replace('\\', "/")
    );
    assert!(check_local_command(
        &snap,
        &sh(&bad_cmd),
        None,
        Some(&free_s),
        &env,
        None,
        None,
        None
    )
    .is_err());
    assert!(check_local_command(
        &snap,
        &sh("echo ok > good.txt"),
        None,
        Some(&free_s),
        &env,
        None,
        None,
        None
    )
    .is_ok());

    // 2. Port-bound session checks (plan R2-D):
    let clean_state = PortExecState {
        verified_cwd: Some(free_s),
        env_tainted: false,
    };
    let local_private = PortOrigin::LocalOwned {
        generation: 1,
        attachable: false,
    };
    let local_attachable = PortOrigin::LocalOwned {
        generation: 2,
        attachable: true,
    };
    let remote = PortOrigin::RemoteOwned {
        target_key: "ssh:prod".into(),
    };

    assert!(port_check(&remote, &clean_state, "rm -rf /tmp/x", None).is_ok());
    assert!(port_check(&PortOrigin::AttachedExternal, &clean_state, "echo hi", None).is_err());
    assert!(port_check(&local_attachable, &clean_state, "echo hi", None).is_err());
    assert!(port_check(&local_private, &clean_state, "touch x", Some("../Demo")).is_err());

    let mut state = clean_state;
    let failed_outcome = CommandOutcome {
        status: OutcomeStatus::Failed,
        exit_code: Some(1),
        cwd: None,
        session_ended: false,
        message: Some("err".into()),
    };
    update_port_after_command(&mut state, &failed_outcome, false);
    assert!(state.env_tainted);
    assert!(port_check(&local_private, &state, "echo hi", None).is_err());

    // 3. `job_input` scope checks (plan R2-D):
    assert!(check_job_input(&snap, JobScope::LocalUnverified, 5, "", true).is_ok());
    assert!(check_job_input(&snap, JobScope::Remote, 5, "ls\n", false).is_ok());
    assert!(check_job_input(
        &snap,
        JobScope::GhostSandbox { view_generation: 5 },
        5,
        "ok\n",
        false
    )
    .is_ok());
    assert!(check_job_input(
        &snap,
        JobScope::GhostSandbox { view_generation: 4 },
        5,
        "stale\n",
        false
    )
    .is_err());
    assert!(check_job_input(&snap, JobScope::LocalPlain, 5, "bad\n", false).is_err());
    assert!(check_job_input(
        &snap,
        JobScope::SnapshotView { view_generation: 5 },
        5,
        "bad\n",
        false
    )
    .is_err());
    assert!(check_job_input(&snap, JobScope::LocalUnverified, 5, "bad\n", false).is_err());
}
