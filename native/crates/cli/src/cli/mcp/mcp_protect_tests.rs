//! Server-side MCP protection tests: `ProjectGuard`, `LocalBinding` parent
//! directory identity, live `MergeAuthority`, MCP `project` vs `se` CLI
//! action parity (clap multi-value, `cp` read/write, `shell` at `SeOnly`),
//! port-bound `verified_cwd`/`verified_env`, `JobSink` timeout finality,
//! and `job_input` scopes (plan M6, Tor 2 T2-01, T2-06, T2-09, T2-10, T2-15).
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use super::agent_route::Binding;
use super::project_action_guard::{
    check_project_tool_action, check_se_cli_args, check_se_cli_args_with,
};
use super::project_guard::{MergeAuthority, ProjectGuard};
use super::project_tool::project_tool_args::Action;
use super::targets::Targets;
use crate::creds::{AuthKind, Protocol, SavedConnection};
use crate::project::agent::{self, View};
use crate::project::{
    current_os_account, load_snapshot_with, path_id, AccessReach, Change, ProjectProtection,
    ProjectRecord, ProjectShared, ProjectStore, ProtectedProjectEntry, Role, SystemProtection,
};

const ID_1: &str = "0123456789abcdef0123456789abc001";
const ID_2: &str = "0123456789abcdef0123456789abc002";

fn record(id: &str, name: &str, root: &Path, protection: ProjectProtection) -> ProjectRecord {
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

    // 3. `LocalBinding` (`ConfinedDirectory` parent identity) detects or prevents directory swap!
    let swappable = work.join("swap_dir");
    let decoy = work.join("swap_dir_old");
    std::fs::create_dir_all(&swappable).unwrap();
    let target_file = swappable.join("item.txt");
    let binding = g_ghost
        .bind_local_path(&target_file, Change::Entry, AccessReach::Entry)
        .unwrap();
    assert!(binding.reverify(&g_ghost.fresh()).is_ok());

    #[cfg(unix)]
    {
        std::fs::rename(&swappable, &decoy).unwrap();
        std::fs::create_dir_all(&swappable).unwrap();
        assert!(binding.reverify(&g_ghost.fresh()).is_err());
    }
    #[cfg(windows)]
    {
        // `ConfinedDirectory` holds an open handle without `FILE_SHARE_DELETE`:
        // Windows refuses directory swap while bound and allows it once released.
        assert!(std::fs::rename(&swappable, &decoy).is_err());
        drop(binding);
        std::fs::rename(&swappable, &decoy).unwrap();
    }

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
    let now_ns = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |d| d.as_nanos() as u64);
    let unique_id = format!("{:016x}{:016x}", std::process::id() as u64, now_ns);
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
    let (vid, orig_id) = (view.id().to_string(), view.original_identity().to_string());
    cleanup.view_id = Some(vid.clone());
    let bound = Arc::new(Binding::new(view).unwrap());

    let my_acct = current_os_account().unwrap();
    let merge_s = path_id::plain_path(&merge_root)
        .to_string_lossy()
        .into_owned();
    let canon = path_id::plain_path(&path_id::resolve_best_effort(&merge_root))
        .to_string_lossy()
        .into_owned();
    let sys_bound = SystemProtection::Active(vec![ProtectedProjectEntry {
        root: merge_s,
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
    let merge_file = merge_root.join("a.txt");
    assert!(g_bound
        .check_local_for_merge(&merge_file, &good_auth, 1)
        .is_ok());

    // Tampered `view_generation`, `view_id`, `is_ghost`, `original_identity`, OR `project_id` MUST be refused with concrete reasons (R2-13)!
    let gen_err = g_bound
        .check_local_for_merge(&merge_file, &good_auth, 2)
        .unwrap_err();
    assert!(gen_err.contains("Sichtwechsel"), "{gen_err}");
    let mut bad_vid = good_auth.clone();
    bad_vid.view_id = "deadbeef".into();
    let mut bad_ghost = good_auth.clone();
    bad_ghost.is_ghost = true;
    let mut bad_orig = good_auth.clone();
    bad_orig.original_identity = "tampered-inode".into();
    let mut bad_pid = good_auth;
    bad_pid.project_id = ID_2.into();
    for (auth, needle) in [
        (bad_vid, "view_id"),
        (bad_ghost, "Ghost-Status"),
        (bad_orig, "Identität"),
        (bad_pid, "Projekt-ID"),
    ] {
        let err = g_bound
            .check_local_for_merge(&merge_file, &auth, 1)
            .unwrap_err();
        assert!(err.contains(needle), "expected `{needle}`, got: {err}");
    }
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
    let cli = |xs: &[&str]| check_se_cli_args(&store, &snap, &args(xs), None);
    let act = |a: Action| check_project_tool_action(&store, &snap, &a);

    // Parity: `leave`, `folders`, `rules`, `remove_member` BLOCKED on `Demo`, ALLOWED on `Frei`!
    let demo = || "Demo".to_string();
    for (action, cmd) in [
        (
            Action::Leave { project: demo() },
            &["project", "leave", "Demo"][..],
        ),
        (
            Action::Folders {
                project: demo(),
                work_folders: vec![".".into()],
            },
            &["project", "folders", "Demo", "."][..],
        ),
        (
            Action::Rules {
                project: demo(),
                rules: vec![],
            },
            &["project", "rules", "Demo", "--clear"][..],
        ),
        (
            Action::RemoveMember {
                project: demo(),
                device: "d2".into(),
            },
            &["project", "remove-member", "Demo", "d2"][..],
        ),
    ] {
        assert!(act(action).is_err() && cli(cmd).is_err());
    }
    assert!(act(Action::Leave {
        project: "Frei".into()
    })
    .is_ok());
    assert!(cli(&["project", "leave", "Frei"]).is_ok());

    // Clap multi-value parsing: `se project create Ok /free/sub --work a b` allowed without misparsing `b`!
    let free_sub = free.join("sub").to_string_lossy().into_owned();
    let proj_s = proj.to_string_lossy().into_owned();
    assert!(cli(&["project", "create", "Ok", &free_sub, "--work", "a", "b"]).is_ok());
    // `create` overlapping protected `Demo` OR passing `--protect` refused!
    assert!(cli(&["project", "create", "Shadow", &proj_s]).is_err());
    assert!(cli(&["project", "create", "Ok", &free_sub, "--protect", "strict"]).is_err());

    // Typed clap + endpoint classification checks (Tor 2 T2-09, R2-9, R4-08):
    // Saved SFTP `@prod` is provably PureRemote (even under Unreadable!); saved
    // `Protocol::Share` `@localshare` runs on LocalBackend and MUST be refused;
    // unknown `@unknown` & `vault://` fail closed!
    let proj_file = proj.join("a.txt").to_string_lossy().into_owned();
    let free_file = free.join("b.txt").to_string_lossy().into_owned();
    let conns = vec![
        SavedConnection {
            protocol: Protocol::Sftp,
            host: "prod.example".into(),
            port: 22,
            user: "ops".into(),
            auth: AuthKind::SshAgent,
            root: "/".into(),
            label: "prod".into(),
            use_agent: false,
        },
        SavedConnection {
            protocol: Protocol::Share,
            host: String::new(),
            port: 0,
            user: String::new(),
            auth: AuthKind::Password,
            root: path_id::plain_path(&proj).to_string_lossy().into_owned(),
            label: "localshare".into(),
            use_agent: false,
        },
    ];
    let empty_profiles = crate::share::ShareProfiles::default();
    let run_cli = |st: &ProjectStore, sn: &crate::project::ProtectionSnapshot, a: &[&str]| {
        check_se_cli_args_with(st, sn, &args(a), None, Some(&conns), Some(&empty_profiles))
    };
    assert!(run_cli(&store, &snap, &["put", &proj_file, "@prod:/tmp/x"]).is_ok());
    let cp_local_err = run_cli(&store, &snap, &["cp", &proj_file, &free_file]).unwrap_err();
    assert!(cp_local_err.contains("Handle-Guard"), "{cp_local_err}");
    assert!(run_cli(&store, &snap, &["cp", &free_file, &proj_file]).is_err());
    assert!(run_cli(&store, &snap, &["mv", &proj_file, &free_file]).is_err());
    assert!(run_cli(&store, &snap, &["rm", "@localshare:a.txt"]).is_err());
    assert!(run_cli(&store, &snap, &["put", &free_file, "@localshare:x.txt"]).is_err());
    assert!(run_cli(&store, &snap, &["exec", "@localshare", "--", "id"]).is_err());
    assert!(run_cli(&store, &snap, &["rm", "@unknown:/tmp/x"]).is_err());
    assert!(run_cli(&store, &snap, &["rm", "vault://local/secret.txt"]).is_err());
    assert!(run_cli(&store, &snap, &["rm", " @prod:/tmp/x"]).is_err());
    assert!(run_cli(&store, &snap, &["rm", "file:///etc/passwd"]).is_err());
    assert!(run_cli(
        &store,
        &snap,
        &[
            "replace",
            "--dry-run",
            &proj.to_string_lossy(),
            "old",
            "new"
        ],
    )
    .is_ok());
    assert!(run_cli(
        &store,
        &snap,
        &["replace", "--yes", &proj.to_string_lossy(), "old", "new"],
    )
    .is_err());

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
    let work_s = work.to_string_lossy().into_owned();
    for c in [
        &["put", &strict_file, "@prod:/tmp/x"][..],
        &["cat", &strict_file][..],
        &["ls", "-R", &work_s][..],
    ] {
        let e = run_cli(&strict_store, &strict_snap, c).unwrap_err();
        assert!(e.contains("strict"), "{e}");
    }
    assert!(run_cli(&strict_store, &strict_snap, &["ls", &work_s]).is_ok());
    // R5-06 / R6-02: literal backslash spelling normalized into `StrictDemo` is refused under Strict.
    let strict_bs = format!("{}\\a.txt", strict_proj.display());
    assert!(run_cli(&strict_store, &strict_snap, &["cat", &strict_bs]).is_err());

    // Under `Unreadable`: provably pure remote commands (including named Share peers via shared
    // `select_target_from`, R5-07 / R6-06!) pass (Plan:45/177), while local/Share/unknown/ambiguous,
    // leading-space `" @prod:/tmp/x"`, and `file://` fail closed (R6-02)!
    let unread_snap =
        load_snapshot_with(&store, SystemProtection::Unreadable("corrupt sys".into()));
    let now_s = crate::share::core_now_secs();
    let mk_peer = |id: &str, name: &str| {
        serde_json::from_value::<crate::share::DirectContact>(serde_json::json!({
            "id": id, "display_name": name, "lookup_id": id, "expected_fingerprint": format!("fp-{id}"),
            "remote_device_id": format!("dev-{id}"), "remote_public_key": null,
            "auto_connect": false, "auto_open": false, "last_seen": now_s,
            "presence": {"kind": "direct", "relation_id": id, "device_id": format!("dev-{id}"),
                "device_name": name, "public_key": "pk", "fingerprint": format!("fp-{id}"),
                "candidates": [], "expires_at": now_s + 300, "nonce": "n", "proof": "p"}
        }))
        .unwrap()
    };
    let profiles = |v| crate::share::ShareProfiles {
        direct_contacts: v,
        ..Default::default()
    };
    let one_peer = profiles(vec![mk_peer("p1", "WorkLaptop")]);
    let two_peers = profiles(vec![mk_peer("p1", "WorkLaptop"), mk_peer("p2", "WorkDesk")]);
    let run_peer = |p: &crate::share::ShareProfiles, a: &[&str]| {
        check_se_cli_args_with(&store, &unread_snap, &args(a), None, Some(&conns), Some(p))
    };
    assert!(run_peer(&two_peers, &["exec", "WorkLaptop", "--", "uname"]).is_ok());
    assert!(run_peer(&two_peers, &["shell", "WorkLaptop"]).is_ok());
    assert!(run_peer(&one_peer, &["exec", "--", "uname"]).is_ok());
    assert!(run_peer(&two_peers, &["exec", "GhostBox", "--", "uname"]).is_err());
    let ambig_err = run_peer(&two_peers, &["exec", "Work", "--", "uname"]).unwrap_err();
    assert!(
        ambig_err.contains("peer selector is ambiguous"),
        "expected ambiguity error for 4-char shared prefix, got: {ambig_err}"
    );
    for ok_cmd in [
        &["cat", "@prod:/tmp/x"][..],
        &["rm", "@prod:/tmp/old.log"][..],
        &["exec", "@prod", "--", "git", "status"][..],
        &["ls", "share://direct/peer-1/Docs"][..],
        &["cp", "@prod:/a", "@prod:/b"][..],
    ] {
        assert!(run_cli(&store, &unread_snap, ok_cmd).is_ok());
    }
    let free_s = free.to_string_lossy().into_owned();
    for err_cmd in [
        &["ls", free_s.as_str()][..],
        &["cat", " @prod:/tmp/x"][..],
        &["cat", "file:///etc/passwd"][..],
        &["rm", "@localshare:a.txt"][..],
        &["rm", "@unknown:/tmp/x"][..],
        &["exec", "--", "echo", "hi"][..],
    ] {
        assert!(run_cli(&store, &unread_snap, err_cmd).is_err());
    }

    // At `SeOnly`, MCP threshold is `GhostOnly` (Plan:42/161/177, R2-9, R3-04):
    let se_store = ProjectStore::at(dir.path().join("projects-se"));
    se_store
        .save(&record(ID_1, "SeDemo", &se_proj, ProjectProtection::SeOnly))
        .unwrap();
    let se_snap = load_snapshot_with(&se_store, SystemProtection::Absent);
    let se_s = se_proj.to_string_lossy().into_owned();
    assert!(run_cli(
        &se_store,
        &se_snap,
        &["exec", "--cwd", &se_s, "--", "echo", "hi"]
    )
    .is_ok());
    assert!(run_cli(&se_store, &se_snap, &["shell", "--cwd", &se_s]).is_ok());
    assert!(run_cli(&se_store, &se_snap, &["shell", "--attach", "s1"]).is_err());
    assert!(
        run_cli(&se_store, &se_snap, &["replace", "--undo", "run-1"])
            .unwrap_err()
            .contains("Handle-Guard")
    );
    let cp_dir = crate::support_dirs::app_data_dir()
        .join("projects")
        .to_string_lossy()
        .into_owned();
    let (git_cp, git_proj) = (
        format!("GIT_DIR={cp_dir}"),
        format!("GIT_DIR={}", proj.display()),
    );
    assert!(run_cli(
        &se_store,
        &se_snap,
        &["exec", "--env", &git_cp, "--", "git", "status"]
    )
    .is_err());
    assert!(run_cli(
        &store,
        &snap,
        &["exec", "--env", &git_proj, "--", "git", "status"]
    )
    .is_err());
    assert!(run_cli(&store, &snap, &["exec", "@prod", "--", "git", "status"]).is_ok());

    // Read-only & verified remote commands remain allowed; admin & control-plane stdin refused!
    assert!(check_project_tool_action(&store, &snap, &Action::List).is_ok());
    for ok_cmd in [
        &["project", "protect-status", "--json"][..],
        &["project", "protect-system", "list"][..],
        &["rm", "@prod:/tmp/old.log"][..],
    ] {
        assert!(run_cli(&store, &snap, ok_cmd).is_ok());
    }
    assert!(run_cli(&store, &snap, &["project", "protect", "Demo", "off"]).is_err());
    let stdin_args = args(&["project", "status", "Demo"]);
    assert!(check_se_cli_args(&store, &snap, &stdin_args, Some(&cp_dir)).is_err());
}
