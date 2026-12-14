//! Real handle-bound worker integration tests for `GuardedBackend`,
//! `LocalBinding::ensure_descend_to`, `KeepBoth`/Rename/Move, `update_copy`,
//! and `replace_tool::journal::undo_guarded` (Tor 2 T2-02, T2-03, T2-17).
use super::exec_session_job::finished_stays_true_after_wait;
use super::shell_protect::{
    check_job_input, check_local_command, check_port_command_locked, update_port_after_command,
    JobScope, PortExecState, PortOrigin,
};
use super::shell_registry::{Opening, ShellRegistry};
use super::shell_tool_shells::{session_shell, LocalHost};
use crate::cli::shell_session::{CommandOutcome, Dialect, OutcomeStatus, TargetSpec};
use crate::elevate::ElevatedSpec;
use crate::project::load_snapshot_with;
use crate::share::ExecCommand;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use super::jobs::JobStatus;
use super::project_guard::ProjectGuard;
use super::replace_tool::journal as replace_journal;
use super::targets::Targets;
use crate::agent_proto::{ContentQuery, ReplaceRequest, ReplaceSelection};
use crate::cli::tree_observer::TreeObserver;
use crate::masks::MaskSet;
use crate::project::{
    path_id, AccessReach, Change, ProjectProtection, ProjectRecord, ProjectStore, Role,
    SystemProtection,
};
use crate::transfer::FolderConflict;
use crate::types::CopyMode;
use crate::vfs::{content_replace_with, ReplaceJournal};

const ID_1: &str = "0123456789abcdef0123456789abc001";
const ID_REPL: &str = "0123456789abcdef0123456789abc009";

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
fn project_protect_task_mcp_guarded_backend_workers_update_move_and_undo() {
    let dir = tempfile::tempdir().unwrap();
    let store = ProjectStore::at(dir.path().join("projects"));
    let work = dir.path().join("arbeit");
    let proj = work.join("Demo");
    let free = work.join("Frei");
    std::fs::create_dir_all(proj.join("sub")).unwrap();
    std::fs::create_dir_all(&free).unwrap();
    std::fs::write(proj.join("existing.txt"), "keep-protected\n").unwrap();
    std::fs::write(free.join("src.txt"), "from-free\n").unwrap();

    store
        .save(&record(ID_1, "Demo", &proj, ProjectProtection::GhostOnly))
        .unwrap();
    let guard = ProjectGuard::in_store_with_system(store.clone(), SystemProtection::Absent, None);
    let targets = Targets::default();

    // 1. `GuardedBackend` allows writes inside `free`, refuses renames into `proj`,
    //    AND fails immediately when the retained parent directory is swapped at the same path (T2-02)!
    let swap_dir = free.join("swappable");
    let swap_backup = free.join("swappable-old");
    std::fs::create_dir_all(&swap_dir).unwrap();
    let r_swap = targets
        .resolve(&swap_dir.join("ok.txt").to_string_lossy())
        .unwrap();
    let bind_swap = guard.bind_local(&r_swap, Change::Entry).unwrap().unwrap();
    let guarded = guard.guard_target(&r_swap, vec![bind_swap], None).unwrap();
    let mut w = guarded.backend.open_write(&guarded.path).unwrap();
    w.write_all(b"first").unwrap();
    drop(w);
    assert_eq!(
        std::fs::read_to_string(swap_dir.join("ok.txt")).unwrap(),
        "first"
    );

    // Cross-target rename into protected `proj` is refused by `GuardedBackend`!
    let proj_dst = path_id::plain_path(&proj.join("escaped.txt"))
        .to_string_lossy()
        .replace('\\', "/");
    assert!(guarded.backend.rename(&guarded.path, &proj_dst).is_err());
    assert!(!proj.join("escaped.txt").exists());

    // Swapping the bound parent directory at the SAME path trips `GuardedBackend` before writing!
    std::fs::rename(&swap_dir, &swap_backup).unwrap();
    std::fs::create_dir_all(&swap_dir).unwrap();
    assert!(guarded.backend.open_write(&guarded.path).is_err());

    // 2. `LocalBinding::ensure_descend_to` creates missing free nested dirs step-by-step
    //    AND refuses if descent enters a protected directory (T2-02)!
    let free_nested = free.join("a").join("b").join("c.txt");
    let mut bind_nested = guard
        .bind_local_path(&free_nested, Change::Entry, AccessReach::Entry)
        .unwrap();
    bind_nested.ensure_parent(&guard).unwrap();
    assert!(free.join("a").join("b").is_dir());

    let mut bind_work = guard
        .bind_local_path(&work.join("tmp.txt"), Change::Entry, AccessReach::Entry)
        .unwrap();
    assert!(bind_work
        .ensure_descend_to(&proj.join("newdir"), &guard)
        .is_err());
    assert!(!proj.join("newdir").exists());

    // 3. `update_copy::run` wrapped in `GuardedBackend` refuses writing into `proj`
    //    even if `proj` becomes protected AFTER initial target resolution (T2-03)!
    let r_free_file = targets
        .resolve(&free.join("src.txt").to_string_lossy())
        .unwrap();
    let r_proj_file = targets
        .resolve(&proj.join("existing.txt").to_string_lossy())
        .unwrap();
    store
        .save(&record(ID_1, "Demo", &proj, ProjectProtection::Off))
        .unwrap();
    let g_dynamic =
        ProjectGuard::in_store_with_system(store.clone(), SystemProtection::Absent, None);
    let b_proj = g_dynamic
        .bind_local(&r_proj_file, Change::Entry)
        .unwrap()
        .unwrap();
    let guarded_proj = g_dynamic
        .guard_target(&r_proj_file, vec![b_proj], None)
        .unwrap();
    let src_t = r_free_file.with_backend(r_free_file.backend.clone());
    store
        .save(&record(ID_1, "Demo", &proj, ProjectProtection::GhostOnly))
        .unwrap();
    let observer = Arc::new(TreeObserver::default());
    assert!(
        crate::cli::update_copy::run(
            &src_t,
            &guarded_proj,
            false,
            CopyMode::Copy,
            &observer,
            None,
        )
        .is_err(),
        "update_copy into newly protected destination must fail via GuardedBackend"
    );
    assert_eq!(
        std::fs::read_to_string(proj.join("existing.txt")).unwrap(),
        "keep-protected\n"
    );

    // 4. `ops::move_observed_with_folders_guarded` with `KeepBoth` on a DIRECTORY
    //    hits `ops_move.rs:155-173` (`meta.is_dir`) and refuses creating the reserved
    //    copy directory inside newly protected `proj` with concrete Projektschutz error (R2-13)!
    let src_dir = free.join("move_dir");
    let dst_existing_dir = proj.join("move_dir");
    std::fs::create_dir_all(&src_dir).unwrap();
    std::fs::write(src_dir.join("inner.txt"), "payload\n").unwrap();
    std::fs::create_dir_all(&dst_existing_dir).unwrap();
    store
        .save(&record(ID_1, "Demo", &proj, ProjectProtection::Off))
        .unwrap();
    let g_dir_dyn =
        ProjectGuard::in_store_with_system(store.clone(), SystemProtection::Absent, None);
    let r_src_dir = targets.resolve(&src_dir.to_string_lossy()).unwrap();
    let r_proj_root = targets.resolve(&proj.to_string_lossy()).unwrap();
    let b_src_dir = g_dir_dyn
        .bind_local(&r_src_dir, Change::Tree)
        .unwrap()
        .unwrap();
    let b_dst_dir = g_dir_dyn
        .bind_local(&r_proj_root, Change::Tree)
        .unwrap()
        .unwrap();
    let combined = vec![b_src_dir, b_dst_dir];
    let guarded_src_dir = g_dir_dyn
        .guard_target(&r_src_dir, combined.clone(), None)
        .unwrap();
    let guarded_dst_dir = g_dir_dyn
        .guard_target(&r_proj_root, combined, None)
        .unwrap();
    store
        .save(&record(ID_1, "Demo", &proj, ProjectProtection::GhostOnly))
        .unwrap();
    let source_ok = || Ok(());
    let move_err = crate::cli::ops::move_observed_with_folders_guarded(
        &guarded_src_dir,
        &guarded_dst_dir,
        true,
        false,
        &observer,
        FolderConflict::KeepBoth,
        Some(&source_ok),
    )
    .unwrap_err();
    assert!(
        move_err.contains("Projektschutz") || move_err.contains("verweigert"),
        "expected Projektschutz refusal on KeepBoth directory move, got: {move_err}"
    );
    assert!(src_dir.join("inner.txt").exists());
    assert!(!proj.join("move_dir (1)").exists());

    // Multi-anchor cross-folder rename between two FREE directories succeeds via retained anchors (R2-2)!
    let free_a = free.join("dir_a");
    let free_b = free.join("dir_b");
    std::fs::create_dir_all(&free_a).unwrap();
    std::fs::create_dir_all(&free_b).unwrap();
    std::fs::write(free_a.join("ok.txt"), "cross\n").unwrap();
    let g_cross = ProjectGuard::in_store_with_system(store.clone(), SystemProtection::Absent, None);
    let r_a = targets
        .resolve(&free_a.join("ok.txt").to_string_lossy())
        .unwrap();
    let r_b = targets
        .resolve(&free_b.join("ok.txt").to_string_lossy())
        .unwrap();
    let ba = g_cross.bind_local(&r_a, Change::Entry).unwrap().unwrap();
    let bb = g_cross.bind_local(&r_b, Change::Entry).unwrap().unwrap();
    let guarded_cross = g_cross.guard_target(&r_a, vec![ba, bb], None).unwrap();
    guarded_cross.backend.rename(&r_a.path, &r_b.path).unwrap();
    assert!(free_b.join("ok.txt").exists());
    // Same handle refuses renaming into unbound protected `proj`!
    let cross_err = guarded_cross
        .backend
        .rename(&r_b.path, &proj.join("escaped.txt").to_string_lossy())
        .unwrap_err()
        .to_string();
    assert!(
        cross_err.contains("Projektschutz") || cross_err.contains("gebundenen"),
        "{cross_err}"
    );

    // 5. `replace_tool::journal::undo_guarded` refuses restoring into a folder that became
    //    protected after the original `content_replace_with` run (T2-03)!
    let repl_dir = work.join("ReplProj");
    std::fs::create_dir_all(&repl_dir).unwrap();
    std::fs::write(repl_dir.join("note.txt"), "old-token\n").unwrap();
    let r_repl = targets.resolve(&repl_dir.to_string_lossy()).unwrap();
    let journal = ReplaceJournal::open_at(dir.path().join("journal"), [7u8; 32]);
    let mut query = ContentQuery::text("old-token");
    query.match_case = true;
    let req = ReplaceRequest {
        query,
        replacement: "new-token".into(),
        selection: ReplaceSelection::All,
        dry_run: false,
        targets: Default::default(),
    };
    let emit = |_| true;
    let cancel = AtomicBool::new(false);
    let summary = content_replace_with(
        &journal,
        r_repl.backend.as_ref(),
        &r_repl.path,
        &req,
        &r_repl.spec,
        &emit,
        &cancel,
    )
    .unwrap();
    let undo_id = summary.undo_id.expect("undo_id");
    assert_eq!(
        std::fs::read_to_string(repl_dir.join("note.txt")).unwrap(),
        "new-token\n"
    );

    store
        .save(&record(
            ID_REPL,
            "ReplProj",
            &repl_dir,
            ProjectProtection::GhostOnly,
        ))
        .unwrap();
    let g_undo = ProjectGuard::in_store_with_system(store, SystemProtection::Absent, None);
    let end = replace_journal::undo_guarded(
        &undo_id,
        &targets,
        &MaskSet::empty(),
        &g_undo,
        Some(&journal),
    );
    assert_eq!(
        end.status,
        JobStatus::Failed,
        "undo into protected dir must fail: {:?}",
        end.result
    );
    assert_eq!(
        std::fs::read_to_string(repl_dir.join("note.txt")).unwrap(),
        "new-token\n"
    );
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
        .save(&record(ID_1, "Demo", &proj, ProjectProtection::GhostOnly))
        .unwrap();
    let snap = load_snapshot_with(&store, SystemProtection::Absent);
    let env = BTreeMap::new();
    let free_s = path_id::plain_path(&free).to_string_lossy().into_owned();
    let proj_s = path_id::plain_path(&proj)
        .to_string_lossy()
        .replace('\\', "/");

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
    assert!(check_local_command(
        &snap,
        &sh(&format!("touch {proj_s}/bad.txt")),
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

    // Port-bound checks via real `ShellRegistry::get_or_open_with` + `PortExecState::for_opened` (R2-10, R2-13)!
    let local_private = PortOrigin::for_opened("local", 1, false);
    let local_elevated = PortOrigin::for_opened("local elevated", 2, false);
    let local_attachable = PortOrigin::for_opened("local", 3, true);
    let remote = PortOrigin::for_opened("ssh:prod", 4, false);

    // Real local shell opened through `ShellRegistry::get_or_open_with` captures marker-verified CWD!
    let (shell_cmd, real_dialect) = session_shell(&LocalHost::detect(), None).unwrap();
    let registry = ShellRegistry::default();
    let port = registry
        .get_or_open_with(
            "pp-port-test",
            Some(Opening::Spec(TargetSpec::Local {
                label: "this device".into(),
                start: ElevatedSpec {
                    command: shell_cmd,
                    cwd: None,
                    env: BTreeMap::new(),
                },
                dialect: real_dialect,
                elevated: false,
            })),
            false,
            Some(free_s.clone()),
            &Targets::default(),
        )
        .unwrap();
    {
        let mut st = port.exec_lock.lock().unwrap();
        assert!(st.verified_cwd.is_some(), "real open must verify cwd");
        assert!(
            st.verified_env.is_some(),
            "real local open must seed verified_env"
        );
        assert!(!st.env_tainted);
        assert!(port_check(&port.origin, &st, "echo ok", None).is_ok());
        // Export `P=<protected>` in command 1 -> recorded in `verified_env` -> blocks command 2!
        let mut exported = BTreeMap::new();
        exported.insert("P".into(), proj_s.clone());
        let ok_out = CommandOutcome {
            status: OutcomeStatus::Completed,
            exit_code: Some(0),
            cwd: st.verified_cwd.clone(),
            session_ended: false,
            message: None,
        };
        update_port_after_command(&mut st, &ok_out, false, &exported);
        let leak_err = port_check(&port.origin, &st, "touch $P/leak.txt", None).unwrap_err();
        assert!(leak_err.contains("Projektschutz"), "{leak_err}");
    }
    let _ = registry.close("pp-port-test");

    // `for_opened` with `initial_cwd: None` or `elevated` NEVER marks env/cwd verified!
    let no_cwd_state = PortExecState::for_opened(&local_private, None, &BTreeMap::new());
    assert!(no_cwd_state.verified_cwd.is_none() && no_cwd_state.verified_env.is_none());
    let no_cwd_err =
        port_check(&local_private, &no_cwd_state, "echo hi", Some(&free_s)).unwrap_err();
    assert!(no_cwd_err.contains("Projektschutz"), "{no_cwd_err}");

    let elev_state =
        PortExecState::for_opened(&local_elevated, Some(free_s.clone()), &BTreeMap::new());
    assert!(elev_state.verified_env.is_none() && elev_state.env_tainted);
    assert!(port_check(&local_elevated, &elev_state, "echo hi", None).is_err());

    let mut git_open_env = BTreeMap::new();
    git_open_env.insert("GIT_DIR".into(), proj_s);
    let git_env_state =
        PortExecState::for_opened(&local_private, Some(free_s.clone()), &git_open_env);
    let git_err = port_check(&local_private, &git_env_state, "git status", None).unwrap_err();
    assert!(git_err.contains("Projektschutz"), "{git_err}");

    let clean_state = PortExecState::for_opened(&local_private, Some(free_s), &BTreeMap::new());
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
    update_port_after_command(&mut state, &failed_outcome, false, &BTreeMap::new());
    assert!(state.env_tainted);
    assert!(port_check(&local_private, &state, "echo hi", None).is_err());

    // `JobSink` permanent completion flag stays `true` after `wait()` (Tor 2 T2-10)!
    assert!(finished_stays_true_after_wait());

    // `job_input` scope checks:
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
