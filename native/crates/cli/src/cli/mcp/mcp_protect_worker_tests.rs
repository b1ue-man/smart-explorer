//! Real handle-bound worker integration tests for `GuardedBackend`,
//! `LocalBinding::ensure_descend_to`, `KeepBoth`/Rename/Move, `update_copy`,
//! and `replace_tool::journal::undo_guarded` (Tor 2 T2-02, T2-03, T2-17).
use super::exec_session_job::finished_stays_true_after_wait;
use super::shell_protect::{
    check_job_input, check_local_command, check_port_command_locked, update_port_after_command,
    JobScope, PortExecState, PortOrigin,
};
use crate::cli::shell_session::{CommandOutcome, Dialect, OutcomeStatus};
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

    // 4. `ops::move_observed_with_folders_guarded` with `KeepBoth` refuses creating
    //    the reserved copy name inside protected `proj` (T2-03)!
    let source_ok = || Ok(());
    assert!(
        crate::cli::ops::move_observed_with_folders_guarded(
            &src_t,
            &guarded_proj,
            false,
            false,
            &observer,
            FolderConflict::KeepBoth,
            Some(&source_ok),
        )
        .is_err(),
        "KeepBoth move into newly protected destination must fail via GuardedBackend"
    );
    assert!(free.join("src.txt").exists());
    assert!(!proj.join("existing (1).txt").exists());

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

    // Port-bound checks (Tor 2 T2-10):
    // - Missing `verified_cwd` MUST refuse even when `request_cwd` is an absolute free path!
    // - `verified_env` containing `P=<protected>` MUST catch `touch $P/a` even if process env lacks `P`!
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

    let no_cwd_state = PortExecState {
        verified_cwd: None,
        verified_env: Some(BTreeMap::new()),
        env_tainted: false,
    };
    assert!(port_check(&local_private, &no_cwd_state, "echo hi", Some(&free_s)).is_err());

    let mut inherited_port_env = BTreeMap::new();
    inherited_port_env.insert("P".into(), proj_s);
    let env_state = PortExecState {
        verified_cwd: Some(free_s.clone()),
        verified_env: Some(inherited_port_env),
        env_tainted: false,
    };
    assert!(port_check(&local_private, &env_state, "touch $P/leak.txt", None).is_err());

    let clean_state = PortExecState {
        verified_cwd: Some(free_s),
        verified_env: Some(BTreeMap::new()),
        env_tainted: false,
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
