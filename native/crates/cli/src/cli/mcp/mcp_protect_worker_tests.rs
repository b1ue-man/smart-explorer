//! Real handle-bound worker integration tests for `GuardedBackend`,
//! `LocalBinding::ensure_descend_to`, nested subdir swap detection across
//! stage -> publish, `KeepBoth`/Rename/Move, `update_copy`, and
//! `replace_tool::journal::undo_guarded` (Tor 2 T2-02, T2-03, R3-01, R3-02).
#[path = "mcp_protect_port_tests.rs"]
mod port_tests;
#[path = "mcp_protect_worker_extra.rs"]
mod worker_extra;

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

    // Swapping the bound parent directory at the SAME path fails on Unix (identity mismatch)
    // and is refused by the Windows kernel while `guarded` retains its handle!
    #[cfg(unix)]
    {
        std::fs::rename(&swap_dir, &swap_backup).unwrap();
        std::fs::create_dir_all(&swap_dir).unwrap();
        assert!(guarded.backend.open_write(&guarded.path).is_err());
    }
    #[cfg(windows)]
    {
        assert!(std::fs::rename(&swap_dir, &swap_backup).is_err());
        drop(guarded);
        std::fs::rename(&swap_dir, &swap_backup).unwrap();
    }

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
    let upd_err = crate::cli::update_copy::run(
        &src_t,
        &guarded_proj,
        false,
        CopyMode::Copy,
        &observer,
        None,
    )
    .expect_err("update_copy into newly protected destination must fail via GuardedBackend");
    assert!(
        upd_err.contains("Projektschutz") || upd_err.contains("verweigert"),
        "expected Projektschutz refusal from update_copy, got: {upd_err}"
    );
    assert_eq!(
        std::fs::read_to_string(proj.join("existing.txt")).unwrap(),
        "keep-protected\n"
    );
    assert!(!proj.join("existing (1).txt").exists());
    // Allowed `update_copy` into a free folder succeeds via `GuardedBackend` (while Move fails closed).
    let r_free_out = targets
        .resolve(&free.join("updated.txt").to_string_lossy())
        .unwrap();
    let b_free_out = g_dynamic
        .bind_local(&r_free_out, Change::Entry)
        .unwrap()
        .unwrap();
    let g_free_out = g_dynamic
        .guard_target(&r_free_out, vec![b_free_out], None)
        .unwrap();
    crate::cli::update_copy::run(&src_t, &g_free_out, false, CopyMode::Copy, &observer, None)
        .unwrap();
    assert_eq!(
        std::fs::read_to_string(free.join("updated.txt")).unwrap(),
        "from-free\n"
    );
    assert!(crate::cli::update_copy::run(
        &src_t,
        &g_free_out,
        false,
        CopyMode::Move,
        &observer,
        None
    )
    .is_err());

    // 4. `ops::move_observed_with_folders_guarded` with `KeepBoth` on a DIRECTORY
    //    hits `ops_move.rs:155-215` (`meta.is_dir`) and refuses creating the reserved
    //    copy directory inside newly protected `proj/sub` with concrete Projektschutz error (R2-13)!
    let src_dir = free.join("move_dir");
    let proj_sub = proj.join("sub");
    let dst_existing_dir = proj_sub.join("move_dir");
    std::fs::create_dir_all(&src_dir).unwrap();
    std::fs::write(src_dir.join("inner.txt"), "payload\n").unwrap();
    std::fs::create_dir_all(&dst_existing_dir).unwrap();
    store
        .save(&record(ID_1, "Demo", &proj, ProjectProtection::Off))
        .unwrap();
    let g_dir_dyn =
        ProjectGuard::in_store_with_system(store.clone(), SystemProtection::Absent, None);
    let r_src_dir = targets.resolve(&src_dir.to_string_lossy()).unwrap();
    let r_proj_sub = targets.resolve(&proj_sub.to_string_lossy()).unwrap();
    let b_src_dir = g_dir_dyn
        .bind_local(&r_src_dir, Change::Tree)
        .unwrap()
        .unwrap();
    let b_dst_dir = g_dir_dyn
        .bind_local(&r_proj_sub, Change::Entry)
        .unwrap()
        .unwrap();
    let combined = vec![b_src_dir, b_dst_dir];
    let guarded_src_dir = g_dir_dyn
        .guard_target(&r_src_dir, combined.clone(), None)
        .unwrap();
    let guarded_dst_dir = g_dir_dyn.guard_target(&r_proj_sub, combined, None).unwrap();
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
    assert!(!proj_sub.join("move_dir (1)").exists());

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
    let r_proj_esc = targets
        .resolve(&proj.join("escaped.txt").to_string_lossy())
        .unwrap();
    let cross_err = guarded_cross
        .backend
        .rename(&r_b.path, &r_proj_esc.path)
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

    // 6. Nested subdir swap with UNCHANGED root anchor (`open_write_new` + `server_copy_to_stage`
    //    fast-path + `copy_file` non-truncation + pin release after promote; R3-02, R4-01, R4-02, R4-12, R4-13):
    let vfs_path = |p: &Path| targets.resolve(&p.to_string_lossy()).unwrap().path.clone();
    let nested_root = free.join("nested_root");
    let nested_sub = nested_root.join("sub");
    let nested_sub_old = nested_root.join("sub_old");
    std::fs::create_dir_all(&nested_sub).unwrap();
    std::fs::write(nested_sub.join("a.txt"), "orig\n").unwrap();
    let r_nested_root = targets.resolve(&nested_root.to_string_lossy()).unwrap();
    let bind_nested_root = g_undo
        .bind_local(&r_nested_root, Change::Tree)
        .unwrap()
        .unwrap();
    let guarded_nested = g_undo
        .guard_target(&r_nested_root, vec![bind_nested_root], None)
        .unwrap();

    // 6a. `copy_file` with failing source MUST NOT truncate existing destination (R4-02)!
    let missing_p = vfs_path(&nested_sub.join("does-not-exist.txt"));
    let final_p = vfs_path(&nested_sub.join("a.txt"));
    assert!(guarded_nested
        .backend
        .copy_file(&missing_p, &final_p)
        .is_err());
    assert_eq!(
        std::fs::read_to_string(nested_sub.join("a.txt")).unwrap(),
        "orig\n"
    );

    // 6b. `open_write_new` -> clean `promote_staged` releases pin (`R4-13`), so recreating
    //     `sub_clean` later does NOT trip a stale pin!
    let clean_sub = nested_root.join("sub_clean");
    let clean_sub_old = nested_root.join("sub_clean_old");
    std::fs::create_dir_all(&clean_sub).unwrap();
    let cs_stage = vfs_path(&clean_sub.join("ok.se-tmp"));
    let cs_final = vfs_path(&clean_sub.join("ok.txt"));
    let mut cw = guarded_nested.backend.open_write_new(&cs_stage).unwrap();
    cw.write_all(b"clean\n").unwrap();
    drop(cw);
    guarded_nested
        .backend
        .promote_staged(&cs_stage, &cs_final)
        .unwrap();
    std::fs::rename(&clean_sub, &clean_sub_old).unwrap();
    std::fs::create_dir_all(&clean_sub).unwrap();
    let cs_next = vfs_path(&clean_sub.join("after.txt"));
    let mut cw2 = guarded_nested.backend.open_write(&cs_next).unwrap();
    cw2.write_all(b"after\n").unwrap();
    drop(cw2);

    // 6c. `open_write_new` pins `sub`: Unix catches subdir swap on `promote_staged`,
    //     Windows blocks subdir rename until `promote_staged` releases the pin (R3-02, R4-12)!
    let stage_p = vfs_path(&nested_sub.join("a.txt.se-tmp"));
    let mut stage_w = guarded_nested.backend.open_write_new(&stage_p).unwrap();
    stage_w.write_all(b"updated\n").unwrap();
    drop(stage_w);
    assert_pinned_stage_guards_swap(
        guarded_nested.backend.as_ref(),
        &nested_sub,
        &nested_sub_old,
        &stage_p,
        &final_p,
        "a.txt.se-tmp",
        "a.txt",
        "updated\n",
        "nested subdir swap between stage and publish must be refused",
    );

    // 6d. `server_copy_to_stage` fast-path pins concrete stage parent (`R4-01`):
    //     cross-parent returns `Ok(None)`, same-parent copies AND catches subdir swap!
    let fast_sub = nested_root.join("fast_sub");
    let fast_sub_old = nested_root.join("fast_sub_old");
    std::fs::create_dir_all(&fast_sub).unwrap();
    std::fs::write(fast_sub.join("src.txt"), "fast-data").unwrap();
    let cross_stage = vfs_path(&fast_sub.join("cross.se-tmp"));
    assert_eq!(
        guarded_nested
            .backend
            .server_copy_to_stage(&vfs_path(&free.join("src.txt")), &cross_stage, 10, &cancel)
            .unwrap(),
        None
    );
    assert!(!fast_sub.join("cross.se-tmp").exists());
    let fast_src = vfs_path(&fast_sub.join("src.txt"));
    let fast_stage = vfs_path(&fast_sub.join("fast.se-tmp"));
    let fast_final = vfs_path(&fast_sub.join("dst.txt"));
    assert_eq!(
        guarded_nested
            .backend
            .server_copy_to_stage(&fast_src, &fast_stage, 9, &cancel)
            .unwrap(),
        Some(9)
    );
    assert_pinned_stage_guards_swap(
        guarded_nested.backend.as_ref(),
        &fast_sub,
        &fast_sub_old,
        &fast_stage,
        &fast_final,
        "fast.se-tmp",
        "dst.txt",
        "fast-data",
        "server_copy_to_stage subdir swap must be refused",
    );

    // 6e. `mkdir_all` descends from deepest existing ancestor and fails on symlinked mid-dir (`R4-03`)!
    let fresh_deep = nested_root.join("fresh_mk").join("deep");
    guarded_nested
        .backend
        .mkdir_all(&vfs_path(&fresh_deep))
        .unwrap();
    assert!(fresh_deep.is_dir());
    #[cfg(unix)]
    {
        let link_mid = nested_root.join("sym_mid");
        std::os::unix::fs::symlink(&proj, &link_mid).unwrap();
        assert!(guarded_nested
            .backend
            .mkdir_all(&vfs_path(&link_mid.join("escape")))
            .is_err());
        assert!(!proj.join("escape").exists());
    }

    // 7. Contract checks for R5-01, R5-02, R5-03, and R5-09:
    worker_extra::run_guarded_contract_checks(&targets, &g_undo, &free);
}

#[allow(clippy::too_many_arguments)]
fn assert_pinned_stage_guards_swap(
    backend: &dyn crate::vfs::Backend,
    sub: &Path,
    old: &Path,
    stage: &str,
    dst: &str,
    stage_name: &str,
    dst_name: &str,
    expected_after_win: &str,
    msg: &str,
) {
    #[cfg(unix)]
    {
        let _ = expected_after_win;
        std::fs::rename(sub, old).unwrap();
        std::fs::create_dir_all(sub).unwrap();
        std::fs::write(sub.join(stage_name), "decoy").unwrap();
        let err = backend.promote_staged(stage, dst).unwrap_err().to_string();
        assert!(
            err.contains("Unterordner") && err.contains("ausgetauscht"),
            "{msg}, got: {err}"
        );
        assert!(!sub.join(dst_name).exists());
    }
    #[cfg(windows)]
    {
        let _ = stage_name;
        assert!(std::fs::rename(sub, old).is_err(), "{msg}");
        backend.promote_staged(stage, dst).unwrap();
        assert_eq!(
            std::fs::read_to_string(sub.join(dst_name)).unwrap(),
            expected_after_win
        );
        std::fs::rename(sub, old).unwrap();
    }
}
